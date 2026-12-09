use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};

use indexmap::IndexMap;
use j2e_core::ast::PartDef;
use j2e_core::netlist::{Netlist, PinRef};

use crate::sexpr::{KicadError, SExpr};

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

fn fmt_mm(v: f64) -> String {
    // Format cleanly on 0.01mm precision without trailing noise
    let rounded = (v * 100.0).round() / 100.0;
    if (rounded - rounded.round()).abs() < 1e-9 {
        format!("{:.0}", rounded)
    } else {
        format!("{:.2}", rounded)
    }
}

fn resolve_part_pins(refdes: &str, part: &PartDef, netlist: &Netlist) -> Vec<String> {
    let mut pins: Vec<String> = part.pins.clone();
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

fn part_lib_id(refdes: &str, part: &PartDef) -> String {
    if let Some(lib) = &part.lib {
        if let Some(stripped) = lib.strip_prefix("kicad:") {
            return stripped.to_string();
        }
    }
    format!("J2E:{refdes}")
}

/// Build a KiCad `lib_symbols` entry for a component with pins neatly arranged on left/right sides.
/// Returns the SExpr and a map of `pin_label -> (local_x, local_y, side_is_left)`.
fn build_lib_symbol(
    lib_id: &str,
    pins: &[String],
) -> (SExpr, IndexMap<String, (f64, f64, bool)>) {
    let half = pins.len().div_ceil(2);
    let pitch = 2.54;
    let body_half_w = 5.08;
    let pin_len = 2.54;
    let body_half_h = ((half.max(1) as f64) * pitch) / 2.0 + 1.27;

    let mut pin_positions: IndexMap<String, (f64, f64, bool)> = IndexMap::new();
    let mut pin_nodes: Vec<SExpr> = Vec::new();

    for (idx, pin_name) in pins.iter().enumerate() {
        let is_left = idx < half;
        let row = if is_left { idx } else { idx - half };
        let count_on_side = if is_left { half } else { pins.len() - half };
        let y_top = ((count_on_side.saturating_sub(1)) as f64 * pitch) / 2.0;
        let ly = y_top - (row as f64 * pitch);
        let lx = if is_left {
            -(body_half_w + pin_len)
        } else {
            body_half_w + pin_len
        };
        let angle = if is_left { "0" } else { "180" };
        pin_positions.insert(pin_name.clone(), (lx, ly, is_left));

        pin_nodes.push(list(vec![
            atom("pin"),
            atom("passive"),
            atom("line"),
            list(vec![atom("at"), atom(fmt_mm(lx)), atom(fmt_mm(ly)), atom(angle)]),
            list(vec![atom("length"), atom(fmt_mm(pin_len))]),
            list(vec![
                atom("name"),
                quoted(pin_name),
                list(vec![atom("effects"), list(vec![atom("font"), list(vec![atom("size"), atom("1.27"), atom("1.27")])])]),
            ]),
            list(vec![
                atom("number"),
                quoted((idx + 1).to_string()),
                list(vec![atom("effects"), list(vec![atom("font"), list(vec![atom("size"), atom("1.27"), atom("1.27")])])]),
            ]),
        ]));
    }

    let short_name = lib_id.split(':').next_back().unwrap_or(lib_id);
    let body_sub = list(vec![
        atom("symbol"),
        quoted(format!("{short_name}_0_1")),
        list(vec![
            atom("rectangle"),
            list(vec![atom("start"), atom(fmt_mm(-body_half_w)), atom(fmt_mm(body_half_h))]),
            list(vec![atom("end"), atom(fmt_mm(body_half_w)), atom(fmt_mm(-body_half_h))]),
            list(vec![atom("stroke"), list(vec![atom("width"), atom("0.254")]), list(vec![atom("type"), atom("default")])]),
            list(vec![atom("fill"), list(vec![atom("type"), atom("background")])]),
        ]),
    ]);

    let mut pins_sub_items = vec![atom("symbol"), quoted(format!("{short_name}_1_1"))];
    pins_sub_items.extend(pin_nodes);

    let sym = list(vec![
        atom("symbol"),
        quoted(lib_id),
        list(vec![atom("in_bom"), atom("yes")]),
        list(vec![atom("on_board"), atom("yes")]),
        body_sub,
        list(pins_sub_items),
    ]);

    (sym, pin_positions)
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

/// Export a compiled J2E `Netlist` into a valid KiCad 8/9 `.kicad_sch` S-expression string.
pub fn export_kicad_sch_str(netlist: &Netlist) -> Result<String, KicadError> {
    let mut lib_symbol_nodes: Vec<SExpr> = Vec::new();
    let mut seen_libs: IndexMap<String, IndexMap<String, (f64, f64, bool)>> = IndexMap::new();

    // 1. Register power rail library symbols.
    for rail_name in netlist.rails.keys() {
        lib_symbol_nodes.push(build_power_lib_symbol(rail_name));
    }

    // 2. Register component library symbols.
    let mut part_lib_ids: IndexMap<String, String> = IndexMap::new();
    for (refdes, part) in &netlist.parts {
        let pins = resolve_part_pins(refdes, part, netlist);
        let base_lib = part_lib_id(refdes, part);
        // Ensure unique lib_id per distinct pinout if needed
        let lib_id = if seen_libs.contains_key(&base_lib) {
            format!("{base_lib}_{refdes}")
        } else {
            base_lib
        };
        let (sym_node, pin_map) = build_lib_symbol(&lib_id, &pins);
        lib_symbol_nodes.push(sym_node);
        seen_libs.insert(lib_id.clone(), pin_map);
        part_lib_ids.insert(refdes.clone(), lib_id);
    }

    // Build reverse lookup: PinRef -> (net_name, is_rail)
    let mut pin_to_net: IndexMap<PinRef, (String, bool)> = IndexMap::new();
    for (net_name, net) in &netlist.nets {
        for p in &net.pins {
            pin_to_net.insert(p.clone(), (net_name.clone(), net.is_rail));
        }
    }

    // 3. Auto-place symbols in a clean grid (50.8mm x 45.72mm cells) and attach wire stubs + labels/power symbols.
    let mut placed_nodes: Vec<SExpr> = Vec::new();
    let cols = 4usize;
    let cell_w = 50.8;
    let cell_h = 45.72;
    let origin_x = 50.8;
    let origin_y = 45.72;
    let mut pwr_idx = 0usize;

    for (idx, (refdes, part)) in netlist.parts.iter().enumerate() {
        let col = idx % cols;
        let row = idx / cols;
        let sx = origin_x + (col as f64) * cell_w;
        let sy = origin_y + (row as f64) * cell_h;
        let lib_id = &part_lib_ids[refdes];
        let val = part.val.as_deref().unwrap_or(refdes.as_str());
        let fp = part.pkg.as_deref().unwrap_or("");

        let sym_uid = part
            .uid
            .clone()
            .unwrap_or_else(|| deterministic_uuid(&format!("sym:{refdes}")));

        placed_nodes.push(list(vec![
            atom("symbol"),
            list(vec![atom("lib_id"), quoted(lib_id)]),
            list(vec![atom("at"), atom(fmt_mm(sx)), atom(fmt_mm(sy)), atom("0")]),
            list(vec![atom("unit"), atom("1")]),
            list(vec![atom("in_bom"), atom("yes")]),
            list(vec![atom("on_board"), atom("yes")]),
            list(vec![atom("uuid"), quoted(sym_uid)]),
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
        ]));

        // Attach wire stubs & net labels or power symbols to every connected pin.
        if let Some(pin_map) = seen_libs.get(lib_id) {
            for (pin_name, &(lx, ly, is_left)) in pin_map {
                let pin_ref = PinRef {
                    part: refdes.clone(),
                    pin: pin_name.clone(),
                };
                let Some((net_name, is_rail)) = pin_to_net.get(&pin_ref) else {
                    continue;
                };
                // World pin coordinate (rot=0, Y-up -> Y-down)
                let px = sx + lx;
                let py = sy - ly;
                let stub_dx = if is_left { -5.08 } else { 5.08 };
                let ex = px + stub_dx;
                let ey = py;

                placed_nodes.push(list(vec![
                    atom("wire"),
                    list(vec![
                        atom("pts"),
                        list(vec![atom("xy"), atom(fmt_mm(px)), atom(fmt_mm(py))]),
                        list(vec![atom("xy"), atom(fmt_mm(ex)), atom(fmt_mm(ey))]),
                    ]),
                    list(vec![atom("stroke"), list(vec![atom("width"), atom("0")]), list(vec![atom("type"), atom("default")])]),
                    list(vec![atom("uuid"), quoted(deterministic_uuid(&format!("wire:{refdes}.{pin_name}")))]),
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
                    let lbl_rot = if is_left { "180" } else { "0" };
                    placed_nodes.push(list(vec![
                        atom("label"),
                        quoted(net_name),
                        list(vec![atom("at"), atom(fmt_mm(ex)), atom(fmt_mm(ey)), atom(lbl_rot)]),
                        list(vec![atom("effects"), list(vec![atom("font"), list(vec![atom("size"), atom("1.27"), atom("1.27")])])]),
                        list(vec![atom("uuid"), quoted(deterministic_uuid(&format!("lbl:{refdes}.{pin_name}:{net_name}")))]),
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
        list(vec![atom("uuid"), quoted(deterministic_uuid(&format!("root:{}", netlist.project)))]),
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
