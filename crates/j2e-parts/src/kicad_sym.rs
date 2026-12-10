use std::collections::HashSet;
use std::path::PathBuf;

use crate::error::PartsError;
use crate::model::{PinElecType, ResolvedPart, ResolvedPin};
use crate::sexpr::{parse_sexpr, SExpr};

/// Discover system KiCad symbol library directories (KiCad 8/9).
pub fn discover_kicad_symbol_dirs() -> Vec<PathBuf> {
    let mut dirs = Vec::new();
    for env_key in ["KICAD9_SYMBOL_DIR", "KICAD8_SYMBOL_DIR", "KICAD_SYMBOL_DIR"] {
        if let Ok(val) = std::env::var(env_key) {
            let p = PathBuf::from(val);
            if p.is_dir() && !dirs.contains(&p) {
                dirs.push(p);
            }
        }
    }
    for sys_dir in ["/usr/share/kicad/symbols", "/usr/local/share/kicad/symbols"] {
        let p = PathBuf::from(sys_dir);
        if p.is_dir() && !dirs.contains(&p) {
            dirs.push(p);
        }
    }
    dirs
}

/// Load a symbol from `<lib_name>.kicad_sym` inside `search_dirs`.
pub fn load_kicad_symbol(
    lib_name: &str,
    sym_name: &str,
    search_dirs: &[PathBuf],
) -> Result<ResolvedPart, PartsError> {
    let file_name = format!("{lib_name}.kicad_sym");
    for dir in search_dirs {
        let path = dir.join(&file_name);
        if path.is_file() {
            let content = std::fs::read_to_string(&path)?;
            return parse_kicad_sym_str(lib_name, sym_name, &content);
        }
    }
    Err(PartsError::NotFound(format!("kicad:{lib_name}:{sym_name}")))
}

/// Parse a `.kicad_sym` library string and resolve `sym_name` (including `(extends ...)`).
pub fn parse_kicad_sym_str(
    lib_name: &str,
    sym_name: &str,
    content: &str,
) -> Result<ResolvedPart, PartsError> {
    let root = parse_sexpr(content)?;
    if root.tag() != Some("kicad_symbol_lib") {
        return Err(PartsError::SExprParse {
            pos: root.start,
            message: "expected root `(kicad_symbol_lib ...)`".to_string(),
        });
    }

    let mut visited = HashSet::new();
    resolve_symbol_recursive(&root, lib_name, sym_name, content, &mut visited)
}

fn resolve_symbol_recursive(
    root: &SExpr,
    lib_name: &str,
    sym_name: &str,
    content: &str,
    visited: &mut HashSet<String>,
) -> Result<ResolvedPart, PartsError> {
    if !visited.insert(sym_name.to_string()) {
        return Err(PartsError::SExprParse {
            pos: 0,
            message: format!("cyclic `(extends ...)` detected for symbol '{sym_name}'"),
        });
    }

    let sym_node = find_top_symbol(root, sym_name)
        .ok_or_else(|| PartsError::NotFound(format!("kicad:{lib_name}:{sym_name}")))?;

    let raw_sexpr = sym_node.slice_raw(content).to_string();

    let mut part = if let Some(parent_name) = extract_extends(sym_node) {
        let mut base = resolve_symbol_recursive(root, lib_name, parent_name, content, visited)?;
        base.canonical_uri = format!("kicad:{lib_name}:{sym_name}");
        base.kicad_lib_id = format!("{lib_name}:{sym_name}");
        base.raw_kicad_symbol_sexpr = Some(raw_sexpr);
        base
    } else {
        ResolvedPart {
            canonical_uri: format!("kicad:{lib_name}:{sym_name}"),
            kicad_lib_id: format!("{lib_name}:{sym_name}"),
            mpn: None,
            lcsc: None,
            datasheet: None,
            default_footprint: None,
            unit_count: 1,
            pins: Vec::new(),
            raw_kicad_symbol_sexpr: Some(raw_sexpr),
            footprint_geom: None,
        }
    };

    // Extract symbol-level properties (`Footprint`, `Datasheet`, `MPN`, `LCSC`, etc.).
    for prop in sym_node.children_by_tag("property") {
        let Some(items) = prop.as_list() else {
            continue;
        };
        if items.len() < 3 {
            continue;
        }
        let key = items[1].as_str().unwrap_or("");
        let val = items[2].as_str().unwrap_or("").trim();
        if val.is_empty() || val == "~" {
            continue;
        }
        match key {
            "Footprint" => part.default_footprint = Some(val.to_string()),
            "Datasheet" => part.datasheet = Some(val.to_string()),
            "MPN" | "mpn" => part.mpn = Some(val.to_string()),
            "LCSC" | "lcsc" => part.lcsc = Some(val.to_string()),
            _ => {}
        }
    }

    // Collect pins directly on the symbol node (if any) and on sub-unit children `(symbol "Name_U_S" ...)`.
    let mut local_pins = Vec::new();
    collect_pins_from_node(sym_node, 1, &mut local_pins);

    let mut max_unit: u32 = part.unit_count.max(1);
    for sub in sym_node.children_by_tag("symbol") {
        let sub_name = sub
            .as_list()
            .and_then(|items| items.get(1))
            .and_then(SExpr::as_str)
            .unwrap_or("");
        let (unit, style) = parse_subunit_suffix(sub_name);
        // Skip De Morgan alternate style (> 1) to avoid duplicate pin entries.
        if style > 1 {
            continue;
        }
        let effective_unit = unit.max(1);
        max_unit = max_unit.max(effective_unit);
        collect_pins_from_node(sub, effective_unit, &mut local_pins);
    }

    if !local_pins.is_empty() {
        part.pins = local_pins;
    }
    part.unit_count = max_unit;

    Ok(part)
}

fn find_top_symbol<'a>(root: &'a SExpr, sym_name: &str) -> Option<&'a SExpr> {
    root.children_by_tag("symbol").find(|node| {
        node.as_list()
            .and_then(|items| items.get(1))
            .and_then(SExpr::as_str)
            .is_some_and(|n| n == sym_name || n.rsplit_once(':').is_some_and(|(_, s)| s == sym_name))
    })
}

fn extract_extends(sym_node: &SExpr) -> Option<&str> {
    sym_node
        .children_by_tag("extends")
        .next()
        .and_then(SExpr::as_list)
        .and_then(|items| items.get(1))
        .and_then(SExpr::as_str)
}

/// Parse KiCad sub-symbol suffix `<Name>_<unit>_<style>` -> `(unit, style)`.
fn parse_subunit_suffix(sub_name: &str) -> (u32, u32) {
    let mut parts = sub_name.rsplitn(3, '_');
    let style = parts.next().and_then(|s| s.parse::<u32>().ok()).unwrap_or(1);
    let unit = parts.next().and_then(|s| s.parse::<u32>().ok()).unwrap_or(1);
    (unit, style)
}

fn collect_pins_from_node(node: &SExpr, unit: u32, out: &mut Vec<ResolvedPin>) {
    for pin_node in node.children_by_tag("pin") {
        let Some(items) = pin_node.as_list() else {
            continue;
        };
        let elec_str = items.get(1).and_then(SExpr::as_str).unwrap_or("unspecified");
        let elec_type = parse_kicad_elec_type(elec_str);

        let raw_name = pin_node
            .children_by_tag("name")
            .next()
            .and_then(SExpr::as_list)
            .and_then(|i| i.get(1))
            .and_then(SExpr::as_str)
            .unwrap_or("")
            .trim();
        let number = pin_node
            .children_by_tag("number")
            .next()
            .and_then(SExpr::as_list)
            .and_then(|i| i.get(1))
            .and_then(SExpr::as_str)
            .unwrap_or("")
            .trim()
            .to_string();

        let name = if raw_name.is_empty() || raw_name == "~" {
            number.clone()
        } else {
            raw_name.to_string()
        };

        let preferred_side = pin_node
            .children_by_tag("at")
            .next()
            .and_then(SExpr::as_list)
            .and_then(|i| i.get(3))
            .and_then(SExpr::as_str)
            .and_then(|ang| match ang {
                // KiCad pin angle points from tip toward body: 0=pin exits left, 180=right, 90=bottom, 270=top
                "0" => Some("left".to_string()),
                "180" => Some("right".to_string()),
                "90" => Some("bottom".to_string()),
                "270" => Some("top".to_string()),
                _ => None,
            });

        if !number.is_empty() || !name.is_empty() {
            out.push(ResolvedPin {
                number: if number.is_empty() { name.clone() } else { number },
                name,
                alt_names: Vec::new(),
                elec_type,
                unit,
                unit_title: None,
                swap_group: None,
                preferred_side,
            });
        }
    }
}

fn parse_kicad_elec_type(s: &str) -> PinElecType {
    match s {
        "input" => PinElecType::Input,
        "output" => PinElecType::Output,
        "bidirectional" => PinElecType::Bidirectional,
        "tri_state" => PinElecType::TriState,
        "passive" => PinElecType::Passive,
        "free" => PinElecType::Free,
        "unspecified" => PinElecType::Unspecified,
        "power_in" => PinElecType::PowerIn,
        "power_out" => PinElecType::PowerOut,
        "open_collector" => PinElecType::OpenCollector,
        "open_emitter" => PinElecType::OpenEmitter,
        "no_connect" => PinElecType::NoConnect,
        _ => PinElecType::Unspecified,
    }
}
