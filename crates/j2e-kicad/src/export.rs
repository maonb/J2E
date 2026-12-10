use std::collections::hash_map::DefaultHasher;
use std::collections::{HashMap, HashSet};
use std::hash::{Hash, Hasher};
use std::path::{Path, PathBuf};

use indexmap::IndexMap;
use j2e_core::ast::{PartDef, PinElecType};
use j2e_core::netlist::{Netlist, PinRef};
use j2e_parts::ResolvedPart;
use j2e_sch_layout::scene::SchematicScene;

use crate::sexpr::{parse_sexpr, KicadError, SExpr};

const GRID_COARSE_MM: f64 = 2.54;
const GRID_FINE_MM: f64 = 1.27;

/// Options controlling authentic KiCad schematic export and companion project generation.
#[derive(Debug, Clone, Default)]
pub struct KiCadExportOptions {
    pub resolved_parts: HashMap<String, ResolvedPart>,
    pub scene: Option<SchematicScene>,
}

/// Paths produced by `sync_kicad_companion_project`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CompanionSyncResult {
    pub kicad_dir: PathBuf,
    pub sch_path: PathBuf,
    pub pro_path: PathBuf,
}

#[derive(Debug, Clone)]
struct ExportPinGeom {
    name: String,
    number: String,
    alt_names: Vec<String>,
    lx: f64,
    ly: f64,
    /// Angle in KiCad symbol space: 0=left, 180=right, 90=bottom, 270=top.
    angle_deg: i32,
    unit: u32,
}

fn atom(s: impl Into<String>) -> SExpr {
    SExpr::Atom(s.into())
}

fn quoted(s: impl Into<String>) -> SExpr {
    SExpr::Quoted(s.into())
}

fn list(items: Vec<SExpr>) -> SExpr {
    SExpr::List(items)
}

/// Deterministic pseudo-UUID (v4 formatted) derived from a seed string for clean Git diffs.
fn deterministic_uuid(seed: &str) -> String {
    let mut h1 = DefaultHasher::new();
    seed.hash(&mut h1);
    let a = h1.finish();

    let mut h2 = DefaultHasher::new();
    (seed, 0x9E37_79B9_7F4A_7C15u64).hash(&mut h2);
    let b = h2.finish();

    format!(
        "{:08x}-{:04x}-4{:03x}-{:04x}-{:012x}",
        (a >> 32) as u32,
        ((a >> 16) & 0xffff) as u16,
        (a & 0x0fff) as u16,
        ((b >> 48) as u16 & 0x3fff) | 0x8000,
        b & 0xffff_ffff_ffff
    )
}

fn snap_grid(v: f64, step: f64) -> f64 {
    (v / step).round() * step
}

fn fmt_mm(v: f64) -> String {
    let rounded = (v * 100.0).round() / 100.0;
    if (rounded - rounded.round()).abs() < 1e-9 {
        format!("{:.0}", rounded)
    } else {
        format!("{:.2}", rounded)
    }
}

fn kicad_elec_str(t: PinElecType) -> &'static str {
    match t {
        PinElecType::Input => "input",
        PinElecType::Output => "output",
        PinElecType::Bidirectional => "bidirectional",
        PinElecType::TriState => "tri_state",
        PinElecType::Passive => "passive",
        PinElecType::Free => "free",
        PinElecType::Unspecified => "unspecified",
        PinElecType::PowerIn => "power_in",
        PinElecType::PowerOut => "power_out",
        PinElecType::OpenCollector => "open_collector",
        PinElecType::OpenEmitter => "open_emitter",
        PinElecType::NoConnect => "no_connect",
    }
}

fn resolve_fallback_pins(refdes: &str, part: &PartDef, netlist: &Netlist) -> Vec<String> {
    let mut pins: Vec<String> = part.pins.clone();
    for nc in &part.no_connect {
        if !pins.contains(nc) {
            pins.push(nc.clone());
        }
    }
    for net in netlist.nets.values() {
        for p in &net.pins {
            if p.part == refdes && !pins.contains(&p.pin) {
                pins.push(p.pin.clone());
            }
        }
    }
    if pins.is_empty() {
        pins.push("1".to_string());
        pins.push("2".to_string());
    }
    pins
}

fn part_lib_id(refdes: &str, part: &PartDef, resolved: Option<&ResolvedPart>) -> String {
    if let Some(rp) = resolved {
        return rp.kicad_lib_id.clone();
    }
    if let Some(lib) = &part.lib {
        if let Some(stripped) = lib.strip_prefix("kicad:") {
            return stripped.to_string();
        }
    }
    format!("J2E:{refdes}")
}

fn parse_subsymbol_unit_style(sym_name: &str) -> (u32, u32) {
    let mut parts = sym_name.rsplitn(3, '_');
    let style = parts.next().and_then(|s| s.parse::<u32>().ok()).unwrap_or(1);
    let unit = parts.next().and_then(|s| s.parse::<u32>().ok()).unwrap_or(1);
    (unit, style)
}

fn extract_pins_from_sexpr(
    node: &SExpr,
    unit: u32,
    resolved: Option<&ResolvedPart>,
    out: &mut Vec<ExportPinGeom>,
) {
    for child in node.as_list().into_iter().flat_map(|l| l.iter().skip(1)) {
        match child.tag() {
            Some("pin") => {
                let Some(at) = child.find_child("at").and_then(SExpr::as_list) else {
                    continue;
                };
                let lx = at.get(1).and_then(SExpr::as_f64).unwrap_or(0.0);
                let ly = at.get(2).and_then(SExpr::as_f64).unwrap_or(0.0);
                let angle_deg = at.get(3).and_then(SExpr::as_f64).unwrap_or(0.0).round() as i32;
                let raw_name = child
                    .find_child("name")
                    .and_then(|n| n.as_list()?.get(1)?.as_str())
                    .unwrap_or("~")
                    .trim();
                let number = child
                    .find_child("number")
                    .and_then(|n| n.as_list()?.get(1)?.as_str())
                    .unwrap_or("")
                    .trim()
                    .to_string();
                let name = if raw_name.is_empty() || raw_name == "~" {
                    number.clone()
                } else {
                    raw_name.to_string()
                };
                let alt_names = resolved
                    .and_then(|rp| rp.find_pin(&number).or_else(|| rp.find_pin(&name)))
                    .map(|rp_pin| rp_pin.alt_names.clone())
                    .unwrap_or_default();
                if !number.is_empty() || !name.is_empty() {
                    out.push(ExportPinGeom {
                        name,
                        number: if number.is_empty() {
                            raw_name.to_string()
                        } else {
                            number
                        },
                        alt_names,
                        lx: snap_grid(lx, GRID_FINE_MM),
                        ly: snap_grid(ly, GRID_FINE_MM),
                        angle_deg,
                        unit: unit.max(1),
                    });
                }
            }
            Some("symbol") => {
                let sub_name = child
                    .as_list()
                    .and_then(|l| l.get(1)?.as_str())
                    .unwrap_or("");
                let (sub_unit, style) = parse_subsymbol_unit_style(sub_name);
                if style > 1 {
                    continue;
                }
                let eff = if sub_unit == 0 { unit.max(1) } else { sub_unit };
                extract_pins_from_sexpr(child, eff, resolved, out);
            }
            _ => {}
        }
    }
}

fn try_embed_raw_kicad_symbol(
    lib_id: &str,
    resolved: &ResolvedPart,
) -> Option<(SExpr, Vec<ExportPinGeom>, u32)> {
    let raw = resolved.raw_kicad_symbol_sexpr.as_deref()?;
    let mut expr = parse_sexpr(raw).ok()?;
    if expr.tag() != Some("symbol") || expr.find_child("extends").is_some() {
        return None;
    }
    if let SExpr::List(ref mut items) = expr {
        if items.len() >= 2 {
            items[1] = quoted(lib_id);
        }
    }
    let mut pins = Vec::new();
    extract_pins_from_sexpr(&expr, 1, Some(resolved), &mut pins);
    if pins.is_empty() {
        return None;
    }
    let unit_count = pins.iter().map(|p| p.unit).max().unwrap_or(1).max(resolved.unit_count);
    Some((expr, pins, unit_count))
}

#[derive(Debug, Clone)]
struct SynthesizedPin {
    name: String,
    number: String,
    alt_names: Vec<String>,
    elec_type: PinElecType,
    unit: u32,
    preferred_side: Option<String>,
}

/// Build a 1.27mm/2.54mm grid-aligned KiCad `lib_symbols` entry (single or multi-unit).
fn build_synthesized_lib_symbol(
    lib_id: &str,
    pins: &[SynthesizedPin],
) -> (SExpr, Vec<ExportPinGeom>, u32) {
    let unit_count = pins.iter().map(|p| p.unit).max().unwrap_or(1).max(1);
    let short_name = lib_id.split(':').next_back().unwrap_or(lib_id);
    let pitch = GRID_COARSE_MM;
    let pin_len = GRID_COARSE_MM;

    let mut all_geoms = Vec::new();
    let mut sub_symbols = Vec::new();

    for unit in 1..=unit_count {
        let unit_pins: Vec<&SynthesizedPin> =
            pins.iter().filter(|p| p.unit.max(1) == unit).collect();
        if unit_pins.is_empty() {
            continue;
        }

        let mut left_pins = Vec::new();
        let mut right_pins = Vec::new();
        let has_side_hints = unit_pins.iter().any(|p| p.preferred_side.is_some());

        if has_side_hints {
            for p in &unit_pins {
                match p.preferred_side.as_deref() {
                    Some("left") | Some("top") => left_pins.push(*p),
                    _ => right_pins.push(*p),
                }
            }
            if left_pins.is_empty() && right_pins.len() >= 2 {
                let half = right_pins.len().div_ceil(2);
                let drained: Vec<_> = right_pins.drain(..half).collect();
                left_pins = drained;
            } else if right_pins.is_empty() && left_pins.len() >= 2 {
                let half = left_pins.len() / 2;
                right_pins = left_pins.drain(half..).collect();
            }
        } else {
            let half = unit_pins.len().div_ceil(2);
            left_pins = unit_pins[..half].to_vec();
            right_pins = unit_pins[half..].to_vec();
        }

        let max_rows = left_pins.len().max(right_pins.len()).max(1);
        let max_name_chars = unit_pins.iter().map(|p| p.name.len().min(14)).max().unwrap_or(2);
        let body_half_w = snap_grid(((max_name_chars as f64) * 1.27 + 2.54).max(5.08), GRID_FINE_MM);
        let body_half_h = snap_grid(((max_rows as f64) * pitch) / 2.0 + GRID_FINE_MM, GRID_FINE_MM);

        let mut unit_nodes: Vec<SExpr> = vec![
            atom("symbol"),
            quoted(format!("{short_name}_{unit}_1")),
            list(vec![
                atom("rectangle"),
                list(vec![atom("start"), atom(fmt_mm(-body_half_w)), atom(fmt_mm(body_half_h))]),
                list(vec![atom("end"), atom(fmt_mm(body_half_w)), atom(fmt_mm(-body_half_h))]),
                list(vec![atom("stroke"), list(vec![atom("width"), atom("0.254")]), list(vec![atom("type"), atom("default")])]),
                list(vec![atom("fill"), list(vec![atom("type"), atom("background")])]),
            ]),
        ];

        for (side_is_left, side_pins) in [(true, &left_pins), (false, &right_pins)] {
            let count_on_side = side_pins.len();
            let y_top = ((count_on_side.saturating_sub(1)) as f64 * pitch) / 2.0;
            for (row, sp) in side_pins.iter().enumerate() {
                let ly = snap_grid(y_top - (row as f64 * pitch), GRID_FINE_MM);
                let lx = snap_grid(
                    if side_is_left {
                        -(body_half_w + pin_len)
                    } else {
                        body_half_w + pin_len
                    },
                    GRID_FINE_MM,
                );
                let angle_deg = if side_is_left { 0 } else { 180 };
                all_geoms.push(ExportPinGeom {
                    name: sp.name.clone(),
                    number: sp.number.clone(),
                    alt_names: sp.alt_names.clone(),
                    lx,
                    ly,
                    angle_deg,
                    unit,
                });

                unit_nodes.push(list(vec![
                    atom("pin"),
                    atom(kicad_elec_str(sp.elec_type)),
                    atom("line"),
                    list(vec![
                        atom("at"),
                        atom(fmt_mm(lx)),
                        atom(fmt_mm(ly)),
                        atom(angle_deg.to_string()),
                    ]),
                    list(vec![atom("length"), atom(fmt_mm(pin_len))]),
                    list(vec![
                        atom("name"),
                        quoted(&sp.name),
                        list(vec![atom("effects"), list(vec![atom("font"), list(vec![atom("size"), atom("1.27"), atom("1.27")])])]),
                    ]),
                    list(vec![
                        atom("number"),
                        quoted(&sp.number),
                        list(vec![atom("effects"), list(vec![atom("font"), list(vec![atom("size"), atom("1.27"), atom("1.27")])])]),
                    ]),
                ]));
            }
        }

        sub_symbols.push(list(unit_nodes));
    }

    let mut sym_items = vec![
        atom("symbol"),
        quoted(lib_id),
        list(vec![atom("in_bom"), atom("yes")]),
        list(vec![atom("on_board"), atom("yes")]),
    ];
    sym_items.extend(sub_symbols);
    (list(sym_items), all_geoms, unit_count)
}

/// Build a KiCad `lib_symbols` entry for a power rail symbol (`power:<RAIL>`).
fn build_power_lib_symbol(rail_name: &str) -> SExpr {
    let lib_id = format!("power:{rail_name}");
    list(vec![
        atom("symbol"),
        quoted(&lib_id),
        list(vec![atom("power")]),
        list(vec![atom("in_bom"), atom("yes")]),
        list(vec![atom("on_board"), atom("yes")]),
        list(vec![
            atom("symbol"),
            quoted(format!("{rail_name}_1_1")),
            list(vec![
                atom("pin"),
                atom("power_in"),
                atom("line"),
                list(vec![atom("at"), atom("0"), atom("0"), atom("90")]),
                list(vec![atom("length"), atom("0")]),
                list(vec![atom("name"), quoted(rail_name)]),
                list(vec![atom("number"), quoted("1")]),
            ]),
        ]),
    ])
}

fn pin_matches_query(pg: &ExportPinGeom, query: &str) -> bool {
    pg.name == query || pg.number == query || pg.alt_names.iter().any(|a| a == query)
}

fn stub_offset_for_angle(angle_deg: i32) -> (f64, f64, &'static str) {
    match angle_deg.rem_euclid(360) {
        0 => (-5.08, 0.0, "180"),  // pin exits left
        180 => (5.08, 0.0, "0"),    // pin exits right
        90 => (0.0, 5.08, "270"),   // pin exits bottom (Y-down +5.08)
        270 => (0.0, -5.08, "90"),  // pin exits top (Y-down -5.08)
        _ => (5.08, 0.0, "0"),
    }
}

fn compute_unit_placement(
    refdes: &str,
    unit: u32,
    fallback_slot: usize,
    options: &KiCadExportOptions,
    occupied: &mut Vec<(f64, f64)>,
) -> (f64, f64) {
    let (mut sx, mut sy) = if let Some(scene) = &options.scene {
        let unit_suffix = char::from_u32(b'A' as u32 + unit.saturating_sub(1)).unwrap_or('A');
        let target_unit_id = format!("{refdes}{unit_suffix}");
        let matched = scene
            .symbols
            .iter()
            .find(|s| s.unit_id.as_deref() == Some(target_unit_id.as_str()))
            .or_else(|| {
                scene
                    .symbols
                    .iter()
                    .filter(|s| s.refdes == refdes)
                    .nth(unit.saturating_sub(1) as usize)
            })
            .or_else(|| scene.symbols.iter().find(|s| s.refdes == refdes));

        if let Some(sym) = matched {
            let c = sym.bounds.center();
            (
                snap_grid(50.8 + c.x * 0.35, GRID_COARSE_MM),
                snap_grid(50.8 + c.y * 0.35, GRID_COARSE_MM),
            )
        } else {
            let col = fallback_slot % 4;
            let row = fallback_slot / 4;
            (50.8 + (col as f64) * 50.8, 45.72 + (row as f64) * 45.72)
        }
    } else {
        let col = fallback_slot % 4;
        let row = fallback_slot / 4;
        (50.8 + (col as f64) * 50.8, 45.72 + (row as f64) * 45.72)
    };

    // Prevent overlapping placements if layout compression maps two parts too close.
    while occupied
        .iter()
        .any(|&(ox, oy)| (ox - sx).abs() < 35.56 && (oy - sy).abs() < 35.56)
    {
        sy = snap_grid(sy + 45.72, GRID_COARSE_MM);
    }
    occupied.push((sx, sy));
    sx = snap_grid(sx, GRID_COARSE_MM);
    sy = snap_grid(sy, GRID_COARSE_MM);
    (sx, sy)
}

/// Export a compiled J2E `Netlist` into a valid KiCad 8/9 `.kicad_sch` S-expression string.
pub fn export_kicad_sch_str(netlist: &Netlist) -> Result<String, KicadError> {
    export_kicad_sch_str_with_options(netlist, &KiCadExportOptions::default())
}

/// Export a compiled J2E `Netlist` with resolved authentic symbols, real pin numbers,
/// `no_connect` markers, multi-unit `(instances ...)`, and layout-derived placement.
pub fn export_kicad_sch_str_with_options(
    netlist: &Netlist,
    options: &KiCadExportOptions,
) -> Result<String, KicadError> {
    let root_uuid = deterministic_uuid(&format!("root:{}", netlist.project));
    let mut lib_symbol_nodes: Vec<SExpr> = Vec::new();
    let mut seen_libs: IndexMap<String, (Vec<ExportPinGeom>, u32)> = IndexMap::new();

    // 1. Register power rail library symbols.
    for rail_name in netlist.rails.keys() {
        lib_symbol_nodes.push(build_power_lib_symbol(rail_name));
    }

    // 2. Register component library symbols (prefer authentic raw KiCad symbols when available).
    let mut part_lib_ids: IndexMap<String, String> = IndexMap::new();
    for (refdes, part) in &netlist.parts {
        let resolved = options.resolved_parts.get(refdes);
        let base_lib = part_lib_id(refdes, part, resolved);

        let (sym_node, pin_geoms, unit_count) = if let Some(rp) = resolved {
            if let Some(embedded) = try_embed_raw_kicad_symbol(&base_lib, rp) {
                embedded
            } else if !rp.pins.is_empty() {
                let synth: Vec<SynthesizedPin> = rp
                    .pins
                    .iter()
                    .map(|p| SynthesizedPin {
                        name: p.name.clone(),
                        number: p.number.clone(),
                        alt_names: p.alt_names.clone(),
                        elec_type: p.elec_type,
                        unit: p.unit.max(1),
                        preferred_side: p.preferred_side.clone(),
                    })
                    .collect();
                build_synthesized_lib_symbol(&base_lib, &synth)
            } else {
                let raw_pins = resolve_fallback_pins(refdes, part, netlist);
                let synth: Vec<SynthesizedPin> = raw_pins
                    .into_iter()
                    .enumerate()
                    .map(|(i, p)| SynthesizedPin {
                        name: p.clone(),
                        number: (i + 1).to_string(),
                        alt_names: Vec::new(),
                        elec_type: PinElecType::Passive,
                        unit: 1,
                        preferred_side: None,
                    })
                    .collect();
                build_synthesized_lib_symbol(&base_lib, &synth)
            }
        } else {
            let raw_pins = resolve_fallback_pins(refdes, part, netlist);
            let synth: Vec<SynthesizedPin> = raw_pins
                .into_iter()
                .enumerate()
                .map(|(i, p)| SynthesizedPin {
                    name: p.clone(),
                    number: (i + 1).to_string(),
                    alt_names: Vec::new(),
                    elec_type: PinElecType::Passive,
                    unit: 1,
                    preferred_side: None,
                })
                .collect();
            build_synthesized_lib_symbol(&base_lib, &synth)
        };

        // Reuse existing library symbol if pinout matches; otherwise disambiguate cleanly.
        let final_lib_id = if let Some((existing_pins, _)) = seen_libs.get(&base_lib) {
            let same_pins = existing_pins.len() == pin_geoms.len()
                && existing_pins
                    .iter()
                    .zip(&pin_geoms)
                    .all(|(a, b)| a.name == b.name && a.number == b.number && a.unit == b.unit);
            if same_pins {
                part_lib_ids.insert(refdes.clone(), base_lib.clone());
                continue;
            }
            format!("{base_lib}_{refdes}")
        } else {
            base_lib
        };

        let mut final_node = sym_node;
        if let SExpr::List(ref mut items) = final_node {
            if items.len() >= 2 {
                items[1] = quoted(&final_lib_id);
            }
        }
        lib_symbol_nodes.push(final_node);
        seen_libs.insert(final_lib_id.clone(), (pin_geoms, unit_count));
        part_lib_ids.insert(refdes.clone(), final_lib_id);
    }

    // Build reverse lookup: PinRef -> (net_name, is_rail)
    let mut pin_to_net: IndexMap<PinRef, (String, bool)> = IndexMap::new();
    for (net_name, net) in &netlist.nets {
        for p in &net.pins {
            pin_to_net.insert(p.clone(), (net_name.clone(), net.is_rail));
        }
    }

    // 3. Place symbol units on 2.54mm grid and attach wire stubs, rails, labels, and no_connects.
    let mut placed_nodes: Vec<SExpr> = Vec::new();
    let mut occupied: Vec<(f64, f64)> = Vec::new();
    let mut pwr_idx = 0usize;
    let mut slot_idx = 0usize;

    for (refdes, part) in &netlist.parts {
        let lib_id = &part_lib_ids[refdes];
        let (pin_geoms, unit_count) = &seen_libs[lib_id];
        let resolved = options.resolved_parts.get(refdes);
        let val = part.val.as_deref().unwrap_or(refdes.as_str());
        let fp = resolved
            .and_then(|rp| rp.default_footprint.as_deref())
            .or(part.pkg.as_deref())
            .unwrap_or("");

        let mut handled_nets_on_pins: HashSet<(String, String)> = HashSet::new();

        for unit in 1..=*unit_count {
            let (sx, sy) = compute_unit_placement(refdes, unit, slot_idx, options, &mut occupied);
            slot_idx += 1;

            let sym_uid = if unit == 1 {
                part.uid
                    .clone()
                    .unwrap_or_else(|| deterministic_uuid(&format!("sym:{refdes}")))
            } else {
                deterministic_uuid(&format!("sym:{refdes}:unit:{unit}"))
            };

            let mut props = vec![
                atom("symbol"),
                list(vec![atom("lib_id"), quoted(lib_id)]),
                list(vec![atom("at"), atom(fmt_mm(sx)), atom(fmt_mm(sy)), atom("0")]),
                list(vec![atom("unit"), atom(unit.to_string())]),
                list(vec![atom("in_bom"), atom("yes")]),
                list(vec![atom("on_board"), atom("yes")]),
                list(vec![atom("uuid"), quoted(&sym_uid)]),
                list(vec![
                    atom("property"),
                    quoted("Reference"),
                    quoted(refdes),
                    list(vec![atom("at"), atom(fmt_mm(sx)), atom(fmt_mm(sy - 10.16)), atom("0")]),
                ]),
                list(vec![
                    atom("property"),
                    quoted("Value"),
                    quoted(val),
                    list(vec![atom("at"), atom(fmt_mm(sx)), atom(fmt_mm(sy + 10.16)), atom("0")]),
                ]),
                list(vec![
                    atom("property"),
                    quoted("Footprint"),
                    quoted(fp),
                    list(vec![atom("at"), atom(fmt_mm(sx)), atom(fmt_mm(sy)), atom("0")]),
                ]),
            ];
            if let Some(ds) = resolved.and_then(|r| r.datasheet.as_deref()) {
                props.push(list(vec![
                    atom("property"),
                    quoted("Datasheet"),
                    quoted(ds),
                    list(vec![atom("at"), atom(fmt_mm(sx)), atom(fmt_mm(sy)), atom("0")]),
                ]));
            }
            if let Some(mpn) = resolved.and_then(|r| r.mpn.as_deref()) {
                props.push(list(vec![
                    atom("property"),
                    quoted("MPN"),
                    quoted(mpn),
                    list(vec![atom("at"), atom(fmt_mm(sx)), atom(fmt_mm(sy)), atom("0")]),
                ]));
            }
            if let Some(lcsc) = resolved.and_then(|r| r.lcsc.as_deref()) {
                props.push(list(vec![
                    atom("property"),
                    quoted("LCSC"),
                    quoted(lcsc),
                    list(vec![atom("at"), atom(fmt_mm(sx)), atom(fmt_mm(sy)), atom("0")]),
                ]));
            }
            props.push(list(vec![
                atom("instances"),
                list(vec![
                    atom("project"),
                    quoted(&netlist.project),
                    list(vec![
                        atom("path"),
                        quoted(format!("/{root_uuid}")),
                        list(vec![atom("reference"), quoted(refdes)]),
                        list(vec![atom("unit"), atom(unit.to_string())]),
                    ]),
                ]),
            ]));
            placed_nodes.push(list(props));

            for pg in pin_geoms.iter().filter(|p| p.unit == unit) {
                let px = snap_grid(sx + pg.lx, GRID_FINE_MM);
                let py = snap_grid(sy - pg.ly, GRID_FINE_MM);

                // Match netlist connection by primary name, physical number, or alt alias.
                let net_hit = [&pg.name, &pg.number]
                    .into_iter()
                    .chain(pg.alt_names.iter())
                    .find_map(|candidate| {
                        let pr = PinRef {
                            part: refdes.clone(),
                            pin: candidate.clone(),
                        };
                        pin_to_net.get(&pr).map(|info| (candidate.clone(), info))
                    });

                if let Some((matched_key, (net_name, is_rail))) = net_hit {
                    if !handled_nets_on_pins.insert((pg.number.clone(), matched_key)) {
                        continue;
                    }
                    let (stub_dx, stub_dy, lbl_rot) = stub_offset_for_angle(pg.angle_deg);
                    let ex = snap_grid(px + stub_dx, GRID_FINE_MM);
                    let ey = snap_grid(py + stub_dy, GRID_FINE_MM);

                    placed_nodes.push(list(vec![
                        atom("wire"),
                        list(vec![
                            atom("pts"),
                            list(vec![atom("xy"), atom(fmt_mm(px)), atom(fmt_mm(py))]),
                            list(vec![atom("xy"), atom(fmt_mm(ex)), atom(fmt_mm(ey))]),
                        ]),
                        list(vec![atom("stroke"), list(vec![atom("width"), atom("0")]), list(vec![atom("type"), atom("default")])]),
                        list(vec![atom("uuid"), quoted(deterministic_uuid(&format!("wire:{refdes}.{}:{unit}", pg.number)))]),
                    ]));

                    if *is_rail {
                        pwr_idx += 1;
                        let pwr_ref = format!("#PWR{pwr_idx:03}");
                        placed_nodes.push(list(vec![
                            atom("symbol"),
                            list(vec![atom("lib_id"), quoted(format!("power:{net_name}"))]),
                            list(vec![atom("at"), atom(fmt_mm(ex)), atom(fmt_mm(ey)), atom("0")]),
                            list(vec![atom("unit"), atom("1")]),
                            list(vec![atom("in_bom"), atom("yes")]),
                            list(vec![atom("on_board"), atom("yes")]),
                            list(vec![atom("uuid"), quoted(deterministic_uuid(&format!("pwr:{pwr_ref}")))]),
                            list(vec![
                                atom("property"),
                                quoted("Reference"),
                                quoted(&pwr_ref),
                                list(vec![atom("at"), atom(fmt_mm(ex)), atom(fmt_mm(ey - 2.54)), atom("0")]),
                            ]),
                            list(vec![
                                atom("property"),
                                quoted("Value"),
                                quoted(net_name),
                                list(vec![atom("at"), atom(fmt_mm(ex)), atom(fmt_mm(ey + 2.54)), atom("0")]),
                            ]),
                        ]));
                    } else {
                        placed_nodes.push(list(vec![
                            atom("label"),
                            quoted(net_name),
                            list(vec![atom("at"), atom(fmt_mm(ex)), atom(fmt_mm(ey)), atom(lbl_rot)]),
                            list(vec![atom("effects"), list(vec![atom("font"), list(vec![atom("size"), atom("1.27"), atom("1.27")])])]),
                            list(vec![atom("uuid"), quoted(deterministic_uuid(&format!("lbl:{refdes}.{}:{net_name}", pg.number)))]),
                        ]));
                    }
                } else if part.no_connect.iter().any(|nc| pin_matches_query(pg, nc)) {
                    placed_nodes.push(list(vec![
                        atom("no_connect"),
                        list(vec![atom("at"), atom(fmt_mm(px)), atom(fmt_mm(py))]),
                        list(vec![atom("uuid"), quoted(deterministic_uuid(&format!("nc:{refdes}.{}:{unit}", pg.number)))]),
                    ]));
                }
            }
        }
    }

    let mut lib_symbols_list = vec![atom("lib_symbols")];
    lib_symbols_list.extend(lib_symbol_nodes);

    let mut root_items = vec![
        atom("kicad_sch"),
        list(vec![atom("version"), atom("20231120")]),
        list(vec![atom("generator"), quoted("j2e-kicad")]),
        list(vec![atom("generator_version"), quoted("0.1")]),
        list(vec![atom("uuid"), quoted(&root_uuid)]),
        list(vec![atom("paper"), quoted("A4")]),
        list(vec![
            atom("title_block"),
            list(vec![atom("title"), quoted(&netlist.project)]),
        ]),
        list(lib_symbols_list),
    ];
    root_items.extend(placed_nodes);

    let root = list(root_items);
    Ok(format!("{}\n", root.to_kicad_string()))
}

/// Synchronize a full companion KiCad 8/9 project (`kicad/<stem>.kicad_pro`, `sym-lib-table`,
/// `fp-lib-table`, and `<stem>.kicad_sch`) alongside a `.mao` project file.
pub fn sync_kicad_companion_project(
    mao_path: &Path,
    netlist: &Netlist,
    options: &KiCadExportOptions,
    kicad_dir_override: Option<&Path>,
) -> Result<CompanionSyncResult, KicadError> {
    let mao_dir = mao_path.parent().unwrap_or_else(|| Path::new("."));
    let kicad_dir = kicad_dir_override
        .map(PathBuf::from)
        .unwrap_or_else(|| mao_dir.join("kicad"));
    std::fs::create_dir_all(&kicad_dir)?;

    let stem = mao_path
        .file_stem()
        .and_then(|s| s.to_str())
        .filter(|s| !s.is_empty())
        .unwrap_or(netlist.project.as_str());

    let sch_path = kicad_dir.join(format!("{stem}.kicad_sch"));
    let pro_path = kicad_dir.join(format!("{stem}.kicad_pro"));
    let sym_tbl_path = kicad_dir.join("sym-lib-table");
    let fp_tbl_path = kicad_dir.join("fp-lib-table");

    let sch_content = export_kicad_sch_str_with_options(netlist, options)?;
    std::fs::write(&sch_path, sch_content)?;

    if !pro_path.exists() {
        let pro_json = format!(
            "{{\n  \"board\": {{\n    \"3dviewports\": []\n  }},\n  \"meta\": {{\n    \"filename\": \"{stem}.kicad_pro\",\n    \"version\": 1\n  }},\n  \"net_settings\": {{\n    \"classes\": []\n  }},\n  \"schematic\": {{\n    \"legacy_lib_dir\": \"\"\n  }}\n}}\n"
        );
        std::fs::write(&pro_path, pro_json)?;
    }

    if !sym_tbl_path.exists() {
        let sym_tbl = "(sym_lib_table\n  (version 7)\n  (lib (name \"j2e_project\")(type \"KiCad\")(uri \"${KIPRJMOD}/../libs/j2e_project.kicad_sym\")(options \"\")(descr \"J2E project symbols\"))\n)\n";
        std::fs::write(&sym_tbl_path, sym_tbl)?;
    }

    if !fp_tbl_path.exists() {
        let fp_tbl = "(fp_lib_table\n  (version 7)\n  (lib (name \"j2e_project\")(type \"KiCad\")(uri \"${KIPRJMOD}/../libs/j2e_project.pretty\")(options \"\")(descr \"J2E project footprints\"))\n)\n";
        std::fs::write(&fp_tbl_path, fp_tbl)?;
    }

    Ok(CompanionSyncResult {
        kicad_dir,
        sch_path,
        pro_path,
    })
}
