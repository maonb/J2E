use std::collections::{HashMap, HashSet};

use indexmap::IndexMap;
use serde::{Deserialize, Serialize};

use crate::ast::{PinElecType, PinInfo};
use crate::netlist::Netlist;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Severity {
    Error,
    Warning,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ErcDiagnostic {
    pub code: String,
    pub severity: Severity,
    pub message: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub target: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ErcReport {
    pub project: String,
    pub passed: bool,
    pub error_count: usize,
    pub warning_count: usize,
    pub diagnostics: Vec<ErcDiagnostic>,
}

/// Run Electrical Rule Checks (ERC001–ERC008) on a compiled `Netlist`.
pub fn run_erc(netlist: &Netlist) -> ErcReport {
    run_erc_with_catalog(netlist, &IndexMap::new())
}

/// Run Electrical Rule Checks (ERC001–ERC010) using resolved library pin metadata.
pub fn run_erc_with_catalog(
    netlist: &Netlist,
    catalog: &IndexMap<String, Vec<PinInfo>>,
) -> ErcReport {
    let mut diagnostics = Vec::new();

    // Surface compile-time structural issues (e.g., ERC004 bus width mismatch).
    for issue in &netlist.compile_issues {
        diagnostics.push(ErcDiagnostic {
            code: issue.code.clone(),
            severity: Severity::Error,
            message: issue.message.clone(),
            target: issue
                .statement_index
                .map(|idx| format!("nets[{idx}]")),
        });
    }

    // ERC002: Referenced rail not declared in `rails:`.
    for rail in &netlist.referenced_rails {
        if !netlist.rails.contains_key(rail) {
            diagnostics.push(ErcDiagnostic {
                code: "ERC002".to_string(),
                severity: Severity::Error,
                message: format!("Rail '{rail}' is referenced in nets but not declared in `rails:`"),
                target: Some(rail.clone()),
            });
        }
    }

    // ERC007: No reference rail (e.g., GND with `reference: true`) declared.
    if !netlist.rails.values().any(|r| r.reference) {
        diagnostics.push(ErcDiagnostic {
            code: "ERC007".to_string(),
            severity: Severity::Warning,
            message: "No reference rail (`reference: true`, e.g. GND) declared in `rails:`"
                .to_string(),
            target: None,
        });
    }

    let mut connected_parts: HashSet<String> = HashSet::new();
    let mut connected_pins_by_part: HashMap<String, Vec<String>> = HashMap::new();
    let mut diff_groups: HashSet<String> = HashSet::new();

    for (net_name, net) in &netlist.nets {
        if let Some(diff_name) = net.attrs.get("diff") {
            diff_groups.insert(diff_name.clone());
        }

        // ERC005: Floating / single-pin net (non-rail nets with < 2 pins, or rail with 0 pins).
        if (!net.is_rail && net.pins.len() < 2) || (net.is_rail && net.pins.is_empty()) {
            diagnostics.push(ErcDiagnostic {
                code: "ERC005".to_string(),
                severity: Severity::Warning,
                message: format!(
                    "Floating net '{net_name}' has only {} connected pin(s)",
                    net.pins.len()
                ),
                target: Some(net_name.clone()),
            });
        }

        let mut driving_pins: Vec<String> = Vec::new();

        for pin_ref in &net.pins {
            connected_parts.insert(pin_ref.part.clone());
            connected_pins_by_part
                .entry(pin_ref.part.clone())
                .or_default()
                .push(pin_ref.pin.clone());

            // ERC001: Undeclared component reference.
            match netlist.parts.get(&pin_ref.part) {
                None => {
                    diagnostics.push(ErcDiagnostic {
                        code: "ERC001".to_string(),
                        severity: Severity::Error,
                        message: format!(
                            "Component '{}' (pin '{}') in net '{}' is not declared in `parts:`",
                            pin_ref.part, pin_ref.pin, net_name
                        ),
                        target: Some(pin_ref.to_string()),
                    });
                }
                Some(part_def) => {
                    // ERC003: Validate pin against explicit `pins:` or resolved library catalog.
                    if !part_def.pins.is_empty() {
                        if !part_def.pins.contains(&pin_ref.pin) {
                            diagnostics.push(ErcDiagnostic {
                                code: "ERC003".to_string(),
                                severity: Severity::Error,
                                message: format!(
                                    "Pin '{}' does not exist on component '{}' (declared pins: {:?})",
                                    pin_ref.pin, pin_ref.part, part_def.pins
                                ),
                                target: Some(pin_ref.to_string()),
                            });
                        }
                    } else if let Some(lib_pins) = catalog.get(&pin_ref.part) {
                        if !lib_pins.is_empty() && !lib_pins.iter().any(|p| p.matches(&pin_ref.pin))
                        {
                            diagnostics.push(ErcDiagnostic {
                                code: "ERC003".to_string(),
                                severity: Severity::Error,
                                message: format!(
                                    "Pin '{}' does not exist on resolved component '{}'",
                                    pin_ref.pin, pin_ref.part
                                ),
                                target: Some(pin_ref.to_string()),
                            });
                        }
                    }

                    // Collect driving pins for ERC009.
                    if let Some(lib_pins) = catalog.get(&pin_ref.part) {
                        if let Some(pin_info) = lib_pins.iter().find(|p| p.matches(&pin_ref.pin)) {
                            if matches!(
                                pin_info.elec_type,
                                PinElecType::Output | PinElecType::PowerOut
                            ) {
                                driving_pins.push(pin_ref.to_string());
                            }
                        }
                    }
                }
            }
        }

        // ERC009: Pin Electrical Conflict (2+ Output / PowerOut pins shorted on the same net).
        if driving_pins.len() >= 2 {
            diagnostics.push(ErcDiagnostic {
                code: "ERC009".to_string(),
                severity: Severity::Error,
                message: format!(
                    "Electrical conflict on net '{net_name}': multiple driving pins connected ({})",
                    driving_pins.join(", ")
                ),
                target: Some(net_name.clone()),
            });
        }
    }

    // ERC003 (no_connect) & ERC010 (Unpowered PowerIn pin).
    for (part_name, part_def) in &netlist.parts {
        let lib_pins = catalog.get(part_name);
        for nc in &part_def.no_connect {
            let valid = if !part_def.pins.is_empty() {
                part_def.pins.contains(nc)
            } else if let Some(lp) = lib_pins {
                lp.is_empty() || lp.iter().any(|p| p.matches(nc))
            } else {
                true
            };
            if !valid {
                diagnostics.push(ErcDiagnostic {
                    code: "ERC003".to_string(),
                    severity: Severity::Error,
                    message: format!(
                        "Pin '{nc}' in `no_connect` does not exist on component '{part_name}'"
                    ),
                    target: Some(format!("{part_name}.{nc}")),
                });
            }
        }

        if let Some(lib_pins) = lib_pins {
            let connected = connected_pins_by_part
                .get(part_name)
                .map(Vec::as_slice)
                .unwrap_or(&[]);
            for pin_info in lib_pins {
                if pin_info.elec_type != PinElecType::PowerIn {
                    continue;
                }
                let is_connected = connected.iter().any(|p| pin_info.matches(p));
                let is_nc = part_def.no_connect.iter().any(|nc| pin_info.matches(nc));
                if !is_connected && !is_nc {
                    diagnostics.push(ErcDiagnostic {
                        code: "ERC010".to_string(),
                        severity: Severity::Warning,
                        message: format!(
                            "Power input pin '{}.{}' (#{} ) is neither connected nor marked no_connect",
                            part_name, pin_info.name, pin_info.number
                        )
                        .replace(" )", ")"),
                        target: Some(format!("{part_name}.{}", pin_info.name)),
                    });
                }
            }
        }
    }

    // ERC006: Unused part declared in `parts:` (skip mechanical items like mounting holes / fiducials).
    for (part_name, part_def) in &netlist.parts {
        let is_mechanical = part_def
            .part_type
            .as_deref()
            .map(|t| t.eq_ignore_ascii_case("mechanical"))
            .unwrap_or(false);
        if !is_mechanical && !connected_parts.contains(part_name) {
            diagnostics.push(ErcDiagnostic {
                code: "ERC006".to_string(),
                severity: Severity::Warning,
                message: format!("Component '{part_name}' is declared in `parts:` but has no connections"),
                target: Some(part_name.clone()),
            });
        }
    }

    // ERC008: Constraint references an unknown part, net, rail, or diff group.
    for constraint in &netlist.constraints {
        let t = &constraint.target;
        let exists = netlist.parts.contains_key(t)
            || netlist.nets.contains_key(t)
            || netlist.rails.contains_key(t)
            || diff_groups.contains(t);
        if !exists {
            diagnostics.push(ErcDiagnostic {
                code: "ERC008".to_string(),
                severity: Severity::Error,
                message: format!(
                    "Constraint '{}' targets unknown entity '{}'",
                    constraint.kind, t
                ),
                target: Some(t.clone()),
            });
        }
    }

    let error_count = diagnostics
        .iter()
        .filter(|d| d.severity == Severity::Error)
        .count();
    let warning_count = diagnostics
        .iter()
        .filter(|d| d.severity == Severity::Warning)
        .count();

    ErcReport {
        project: netlist.project.clone(),
        passed: error_count == 0,
        error_count,
        warning_count,
        diagnostics,
    }
}
