use j2e_core::ast::PartDef;

use crate::model::{PinElecType, ResolvedPart, ResolvedPin};

fn passive_pin(num: &str, name: &str, elec_type: PinElecType) -> ResolvedPin {
    ResolvedPin {
        number: num.to_string(),
        name: name.to_string(),
        alt_names: Vec::new(),
        elec_type,
        unit: 1,
        unit_title: None,
        swap_group: None,
        preferred_side: None,
    }
}

fn smd_res_footprint(pkg: Option<&str>) -> String {
    match pkg.unwrap_or("0402").to_ascii_uppercase().as_str() {
        "0201" => "Resistor_SMD:R_0201_0603Metric",
        "0402" => "Resistor_SMD:R_0402_1005Metric",
        "0603" => "Resistor_SMD:R_0603_1608Metric",
        "0805" => "Resistor_SMD:R_0805_2012Metric",
        "1206" => "Resistor_SMD:R_1206_3216Metric",
        _ => "Resistor_SMD:R_0402_1005Metric",
    }
    .to_string()
}

fn smd_cap_footprint(pkg: Option<&str>) -> String {
    match pkg.unwrap_or("0402").to_ascii_uppercase().as_str() {
        "0201" => "Capacitor_SMD:C_0201_0603Metric",
        "0402" => "Capacitor_SMD:C_0402_1005Metric",
        "0603" => "Capacitor_SMD:C_0603_1608Metric",
        "0805" => "Capacitor_SMD:C_0805_2012Metric",
        "1206" => "Capacitor_SMD:C_1206_3216Metric",
        _ => "Capacitor_SMD:C_0402_1005Metric",
    }
    .to_string()
}

fn smd_ind_footprint(pkg: Option<&str>) -> String {
    match pkg.unwrap_or("0603").to_ascii_uppercase().as_str() {
        "0402" => "Inductor_SMD:L_0402_1005Metric",
        "0603" => "Inductor_SMD:L_0603_1608Metric",
        "0805" => "Inductor_SMD:L_0805_2012Metric",
        "1206" => "Inductor_SMD:L_1206_3216Metric",
        _ => "Inductor_SMD:L_0603_1608Metric",
    }
    .to_string()
}

fn smd_diode_footprint(pkg: Option<&str>) -> String {
    match pkg.unwrap_or("SOD-123").to_ascii_uppercase().as_str() {
        "0402" => "Diode_SMD:D_0402_1005Metric",
        "0603" => "Diode_SMD:D_0603_1608Metric",
        "0805" => "Diode_SMD:D_0805_2012Metric",
        "SOD-123" | "SOD123" => "Diode_SMD:D_SOD-123",
        "SOD-323" | "SOD323" => "Diode_SMD:D_SOD-323",
        "SMA" => "Diode_SMD:D_SMA",
        "SMB" => "Diode_SMD:D_SMB",
        _ => "Diode_SMD:D_SOD-123",
    }
    .to_string()
}

fn infer_kind(refdes: &str, part: &PartDef) -> String {
    if let Some(t) = part.part_type.as_deref() {
        return t.to_ascii_lowercase();
    }
    let prefix: String = refdes.chars().take_while(|c| c.is_ascii_alphabetic()).collect();
    match prefix.as_str() {
        "R" => "res",
        "C" => "cap",
        "L" => "ind",
        "D" => "diode",
        "Q" => "mosfet",
        "J" | "P" => "conn",
        _ => "",
    }
    .to_string()
}

/// Resolve a discrete/passive component from `type` + `pkg` when `lib:` is omitted.
pub fn resolve_smart_default(refdes: &str, part: &PartDef) -> Option<ResolvedPart> {
    let kind = infer_kind(refdes, part);
    let pkg = part.pkg.as_deref();

    match kind.as_str() {
        "res" | "resistor" => Some(ResolvedPart {
            canonical_uri: "kicad:Device:R".to_string(),
            kicad_lib_id: "Device:R".to_string(),
            mpn: None,
            lcsc: None,
            datasheet: None,
            default_footprint: Some(smd_res_footprint(pkg)),
            unit_count: 1,
            pins: vec![
                passive_pin("1", "1", PinElecType::Passive),
                passive_pin("2", "2", PinElecType::Passive),
            ],
            raw_kicad_symbol_sexpr: None,
            footprint_geom: None,
        }),
        "cap" | "capacitor" => Some(ResolvedPart {
            canonical_uri: "kicad:Device:C".to_string(),
            kicad_lib_id: "Device:C".to_string(),
            mpn: None,
            lcsc: None,
            datasheet: None,
            default_footprint: Some(smd_cap_footprint(pkg)),
            unit_count: 1,
            pins: vec![
                passive_pin("1", "1", PinElecType::Passive),
                passive_pin("2", "2", PinElecType::Passive),
            ],
            raw_kicad_symbol_sexpr: None,
            footprint_geom: None,
        }),
        "ind" | "inductor" => Some(ResolvedPart {
            canonical_uri: "kicad:Device:L".to_string(),
            kicad_lib_id: "Device:L".to_string(),
            mpn: None,
            lcsc: None,
            datasheet: None,
            default_footprint: Some(smd_ind_footprint(pkg)),
            unit_count: 1,
            pins: vec![
                passive_pin("1", "1", PinElecType::Passive),
                passive_pin("2", "2", PinElecType::Passive),
            ],
            raw_kicad_symbol_sexpr: None,
            footprint_geom: None,
        }),
        "diode" | "diode_schottky" | "schottky" => Some(ResolvedPart {
            canonical_uri: "kicad:Device:D".to_string(),
            kicad_lib_id: "Device:D".to_string(),
            mpn: None,
            lcsc: None,
            datasheet: None,
            default_footprint: Some(smd_diode_footprint(pkg)),
            unit_count: 1,
            pins: vec![
                ResolvedPin {
                    number: "1".to_string(),
                    name: "K".to_string(),
                    alt_names: vec!["C".to_string()],
                    elec_type: PinElecType::Passive,
                    unit: 1,
                    unit_title: None,
                    swap_group: None,
                    preferred_side: None,
                },
                ResolvedPin {
                    number: "2".to_string(),
                    name: "A".to_string(),
                    alt_names: Vec::new(),
                    elec_type: PinElecType::Passive,
                    unit: 1,
                    unit_title: None,
                    swap_group: None,
                    preferred_side: None,
                },
            ],
            raw_kicad_symbol_sexpr: None,
            footprint_geom: None,
        }),
        "led" => Some(ResolvedPart {
            canonical_uri: "kicad:Device:LED".to_string(),
            kicad_lib_id: "Device:LED".to_string(),
            mpn: None,
            lcsc: None,
            datasheet: None,
            default_footprint: Some(
                match pkg.unwrap_or("0603").to_ascii_uppercase().as_str() {
                    "0402" => "LED_SMD:LED_0402_1005Metric",
                    "0603" => "LED_SMD:LED_0603_1608Metric",
                    "0805" => "LED_SMD:LED_0805_2012Metric",
                    _ => "LED_SMD:LED_0603_1608Metric",
                }
                .to_string(),
            ),
            unit_count: 1,
            pins: vec![
                ResolvedPin {
                    number: "1".to_string(),
                    name: "K".to_string(),
                    alt_names: vec!["C".to_string()],
                    elec_type: PinElecType::Passive,
                    unit: 1,
                    unit_title: None,
                    swap_group: None,
                    preferred_side: None,
                },
                ResolvedPin {
                    number: "2".to_string(),
                    name: "A".to_string(),
                    alt_names: Vec::new(),
                    elec_type: PinElecType::Passive,
                    unit: 1,
                    unit_title: None,
                    swap_group: None,
                    preferred_side: None,
                },
            ],
            raw_kicad_symbol_sexpr: None,
            footprint_geom: None,
        }),
        "mosfet" | "nfet" | "pfet" => {
            let kicad_sym = if kind == "pfet" {
                "Device:Q_PMOS_GSD"
            } else {
                "Device:Q_NMOS_GSD"
            };
            Some(ResolvedPart {
                canonical_uri: format!("kicad:{kicad_sym}"),
                kicad_lib_id: kicad_sym.to_string(),
                mpn: None,
                lcsc: None,
                datasheet: None,
                default_footprint: Some(
                    match pkg.unwrap_or("SOT-23").to_ascii_uppercase().as_str() {
                        "SOT-23" | "SOT23" => "Package_TO_SOT_SMD:SOT-23",
                        "SOT-223" => "Package_TO_SOT_SMD:SOT-223-3_TabPin2",
                        "SO-8" | "SOIC-8" => "Package_SO:SOIC-8_3.9x4.9mm_P1.27mm",
                        _ => "Package_TO_SOT_SMD:SOT-23",
                    }
                    .to_string(),
                ),
                unit_count: 1,
                pins: vec![
                    ResolvedPin {
                        number: "1".to_string(),
                        name: "G".to_string(),
                        alt_names: Vec::new(),
                        elec_type: PinElecType::Input,
                        unit: 1,
                        unit_title: None,
                        swap_group: None,
                        preferred_side: Some("left".to_string()),
                    },
                    passive_pin("2", "S", PinElecType::Passive),
                    passive_pin("3", "D", PinElecType::Passive),
                ],
                raw_kicad_symbol_sexpr: None,
                footprint_geom: None,
            })
        }
        "conn" | "connector" => {
            let pin_count = part.pins.len().max(2);
            let kicad_sym = format!("Connector_Generic:Conn_01x{pin_count:02}");
            let pins = if part.pins.is_empty() {
                vec![
                    passive_pin("1", "1", PinElecType::Passive),
                    passive_pin("2", "2", PinElecType::Passive),
                ]
            } else {
                part.pins
                    .iter()
                    .enumerate()
                    .map(|(i, p)| passive_pin(&(i + 1).to_string(), p, PinElecType::Passive))
                    .collect()
            };
            Some(ResolvedPart {
                canonical_uri: format!("kicad:{kicad_sym}"),
                kicad_lib_id: kicad_sym,
                mpn: None,
                lcsc: None,
                datasheet: None,
                default_footprint: pkg.map(ToString::to_string),
                unit_count: 1,
                pins,
                raw_kicad_symbol_sexpr: None,
                footprint_geom: None,
            })
        }
        _ => None,
    }
}
