use std::collections::HashMap;

use indexmap::{IndexMap, IndexSet};
use j2e_core::ast::{MaoDocument, PartDef, RailDef};

use crate::sexpr::{parse_sexpr, KicadError, SExpr};

#[derive(Debug, Clone)]
struct LibPin {
    number: String,
    name: String,
    local_x: f64,
    local_y: f64,
    unit: u32,
}

#[derive(Debug, Clone)]
struct LibSymbol {
    is_power: bool,
    extends: Option<String>,
    pins: Vec<LibPin>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
struct GridPt {
    x: i64,
    y: i64,
}

impl GridPt {
    fn from_mm(x: f64, y: f64) -> Self {
        Self {
            x: (x * 100.0).round() as i64,
            y: (y * 100.0).round() as i64,
        }
    }
}

struct UnionFind {
    parent: Vec<usize>,
}

impl UnionFind {
    fn new() -> Self {
        Self { parent: Vec::new() }
    }

    fn make_set(&mut self) -> usize {
        let id = self.parent.len();
        self.parent.push(id);
        id
    }

    fn find(&mut self, x: usize) -> usize {
        if self.parent[x] != x {
            let r = self.find(self.parent[x]);
            self.parent[x] = r;
        }
        self.parent[x]
    }

    fn union(&mut self, a: usize, b: usize) {
        let ra = self.find(a);
        let rb = self.find(b);
        if ra != rb {
            self.parent[rb] = ra;
        }
    }
}

#[derive(Debug, Clone)]
enum PointTag {
    Pin { part: String, pin: String },
    Rail(String),
    Label(String),
}

fn transform_pin(
    sx: f64,
    sy: f64,
    rot_deg: f64,
    mirror_x: bool,
    mirror_y: bool,
    lx: f64,
    ly: f64,
) -> GridPt {
    // KiCad schematic transform: rotate CCW in symbol Y-up space first, then apply mirror, then Y-down translate.
    let rad = rot_deg.to_radians();
    let cos_r = rad.cos();
    let sin_r = rad.sin();
    let mut rx = lx * cos_r - ly * sin_r;
    let mut ry = lx * sin_r + ly * cos_r;
    if mirror_y {
        rx = -rx;
    }
    if mirror_x {
        ry = -ry;
    }
    GridPt::from_mm(sx + rx, sy - ry)
}

fn point_on_segment(p: GridPt, a: GridPt, b: GridPt) -> bool {
    let min_x = a.x.min(b.x) - 2;
    let max_x = a.x.max(b.x) + 2;
    let min_y = a.y.min(b.y) - 2;
    let max_y = a.y.max(b.y) + 2;
    if p.x < min_x || p.x > max_x || p.y < min_y || p.y > max_y {
        return false;
    }
    // Cross product check (tolerance for 0.01mm grid)
    let dx1 = p.x - a.x;
    let dy1 = p.y - a.y;
    let dx2 = b.x - a.x;
    let dy2 = b.y - a.y;
    let cross = (dx1 * dy2 - dy1 * dx2).abs();
    let len_sq = dx2 * dx2 + dy2 * dy2;
    if len_sq == 0 {
        return dx1.abs() <= 2 && dy1.abs() <= 2;
    }
    // Distance squared <= 4 (0.02mm)^2
    (cross as i128) * (cross as i128) <= 4 * (len_sq as i128)
}

fn extract_at(node: &SExpr) -> Option<(f64, f64, f64)> {
    let at = node.find_child("at")?;
    let items = at.as_list()?;
    let x = items.get(1)?.as_f64()?;
    let y = items.get(2)?.as_f64()?;
    let rot = items.get(3).and_then(|n| n.as_f64()).unwrap_or(0.0);
    Some((x, y, rot))
}

fn extract_property(node: &SExpr, prop_name: &str) -> Option<String> {
    for prop in node.children_by_tag("property") {
        let items = prop.as_list()?;
        if items.get(1).and_then(|n| n.as_str()) == Some(prop_name) {
            return items.get(2).and_then(|n| n.as_str()).map(|s| s.to_string());
        }
    }
    None
}

fn parse_subsymbol_unit(sym_name: &str) -> u32 {
    // KiCad sub-symbol names look like `Name_U_V` where U is unit index (0 = shared across all units).
    let parts: Vec<&str> = sym_name.rsplitn(3, '_').collect();
    if parts.len() == 3 {
        if let Ok(u) = parts[1].parse::<u32>() {
            return u;
        }
    }
    0
}

fn collect_lib_pins(sym_node: &SExpr, current_unit: u32, out: &mut Vec<LibPin>) {
    for child in sym_node.as_list().into_iter().flat_map(|l| l.iter().skip(1)) {
        match child.tag() {
            Some("pin") => {
                if let Some((lx, ly, _)) = extract_at(child) {
                    let name = child
                        .find_child("name")
                        .and_then(|n| n.as_list()?.get(1)?.as_str())
                        .unwrap_or("~")
                        .to_string();
                    let number = child
                        .find_child("number")
                        .and_then(|n| n.as_list()?.get(1)?.as_str())
                        .unwrap_or("")
                        .to_string();
                    if !number.is_empty() {
                        out.push(LibPin {
                            number,
                            name,
                            local_x: lx,
                            local_y: ly,
                            unit: current_unit,
                        });
                    }
                }
            }
            Some("symbol") => {
                let sub_unit = child
                    .as_list()
                    .and_then(|l| l.get(1)?.as_str())
                    .map(parse_subsymbol_unit)
                    .unwrap_or(current_unit);
                collect_lib_pins(child, sub_unit, out);
            }
            _ => {}
        }
    }
}

fn infer_part_type(refdes: &str, lib_id: &str) -> String {
    let lower_lib = lib_id.to_lowercase();
    if lower_lib.contains("mountinghole")
        || lower_lib.contains("fiducial")
        || lower_lib.contains("mechanical")
    {
        return "mechanical".to_string();
    }
    if lower_lib.contains("led") {
        return "led".to_string();
    }
    if lower_lib.contains("conn") || refdes.starts_with('J') || refdes.starts_with('P') {
        return "conn".to_string();
    }
    let prefix: String = refdes.chars().take_while(|c| c.is_ascii_alphabetic()).collect();
    match prefix.as_str() {
        "R" => "res".to_string(),
        "C" => "cap".to_string(),
        "L" | "FB" => "ind".to_string(),
        "D" => "diode".to_string(),
        "Q" => "mosfet".to_string(),
        "U" | "IC" => "ic".to_string(),
        "Y" | "X" => "xtal".to_string(),
        "SW" => "switch".to_string(),
        "H" | "MH" | "FID" => "mechanical".to_string(),
        "TP" => "testpoint".to_string(),
        _ => "part".to_string(),
    }
}

fn is_erc_flag_symbol(lib_id: &str, refdes: &str, value: &str) -> bool {
    let up_val = value.to_uppercase();
    let up_lib = lib_id.to_uppercase();
    up_val == "PWR_FLAG"
        || up_lib.ends_with(":PWR_FLAG")
        || refdes.starts_with("#FLG")
}

fn is_reference_rail(name: &str) -> bool {
    let upper = name.to_uppercase();
    matches!(
        upper.as_str(),
        "GND" | "DGND" | "AGND" | "PGND" | "GNDPWR" | "VSS" | "EARTH"
    )
}

fn resolve_pin_label(pin: &LibPin, unique_names: &HashMap<String, usize>) -> String {
    let clean = pin.name.trim();
    if !clean.is_empty()
        && clean != "~"
        && unique_names.get(clean).copied().unwrap_or(0) == 1
        && clean
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '-' | '+' | '~' | '/'))
    {
        clean.to_string()
    } else {
        pin.number.clone()
    }
}

struct PointTable {
    uf: UnionFind,
    pt_to_id: HashMap<GridPt, usize>,
    id_to_pt: Vec<GridPt>,
}

impl PointTable {
    fn new() -> Self {
        Self {
            uf: UnionFind::new(),
            pt_to_id: HashMap::new(),
            id_to_pt: Vec::new(),
        }
    }

    fn intern(&mut self, pt: GridPt) -> usize {
        if let Some(&id) = self.pt_to_id.get(&pt) {
            id
        } else {
            let id = self.uf.make_set();
            self.pt_to_id.insert(pt, id);
            self.id_to_pt.push(pt);
            id
        }
    }

    fn union(&mut self, a: usize, b: usize) {
        self.uf.union(a, b);
    }

    fn find(&mut self, x: usize) -> usize {
        self.uf.find(x)
    }
}

/// Import a KiCad `.kicad_sch` S-expression string into a `MaoDocument`.
pub fn import_kicad_sch_str(input: &str, project_name: Option<&str>) -> Result<MaoDocument, KicadError> {
    let root = parse_sexpr(input)?;
    if root.tag() != Some("kicad_sch") {
        return Err(KicadError::InvalidSchematic(
            "root S-expression must be `(kicad_sch ...)`".to_string(),
        ));
    }

    // 1. Parse `lib_symbols` (including `(extends ...)` inheritance).
    let mut lib_symbols: HashMap<String, LibSymbol> = HashMap::new();
    if let Some(lib_section) = root.find_child("lib_symbols") {
        for sym in lib_section.children_by_tag("symbol") {
            let Some(lib_id) = sym.as_list().and_then(|l| l.get(1)?.as_str()) else {
                continue;
            };
            let is_power = sym.find_child("power").is_some() || lib_id.starts_with("power:");
            let extends = sym
                .find_child("extends")
                .and_then(|e| e.as_list()?.get(1)?.as_str())
                .map(|s| s.to_string());
            let mut pins = Vec::new();
            collect_lib_pins(sym, 0, &mut pins);
            lib_symbols.insert(
                lib_id.to_string(),
                LibSymbol {
                    is_power,
                    extends,
                    pins,
                },
            );
        }
    }
    // Resolve `(extends "Parent")` pin inheritance
    let lib_keys: Vec<String> = lib_symbols.keys().cloned().collect();
    for key in lib_keys {
        if let Some(parent_short) = lib_symbols[&key].extends.clone() {
            let lib_prefix = key.split(':').next().unwrap_or("");
            let parent_full = if parent_short.contains(':') {
                parent_short
            } else {
                format!("{lib_prefix}:{parent_short}")
            };
            if let Some(parent_pins) = lib_symbols.get(&parent_full).map(|p| p.pins.clone()) {
                if let Some(entry) = lib_symbols.get_mut(&key) {
                    if entry.pins.is_empty() {
                        entry.pins = parent_pins;
                    }
                }
            }
        }
    }

    // 2. Prepare point union-find for spatial connectivity.
    let mut table = PointTable::new();
    let mut pt_tags: HashMap<usize, Vec<PointTag>> = HashMap::new();

    let mut rails: IndexMap<String, RailDef> = IndexMap::new();
    let mut parts: IndexMap<String, PartDef> = IndexMap::new();

    // 3. Parse placed `(symbol ...)`.
    for sym in root.children_by_tag("symbol") {
        let Some(lib_id) = sym
            .find_child("lib_id")
            .and_then(|n| n.as_list()?.get(1)?.as_str())
        else {
            continue;
        };
        let Some((sx, sy, rot)) = extract_at(sym) else {
            continue;
        };
        let mirror = sym
            .find_child("mirror")
            .and_then(|n| n.as_list()?.get(1)?.as_str());
        let mirror_x = mirror == Some("x");
        let mirror_y = mirror == Some("y");

        let refdes = extract_property(sym, "Reference").unwrap_or_default();
        let value = extract_property(sym, "Value").unwrap_or_default();
        let footprint = extract_property(sym, "Footprint").unwrap_or_default();
        let placed_unit: u32 = sym
            .find_child("unit")
            .and_then(|u| u.as_list()?.get(1)?.as_str()?.parse::<u32>().ok())
            .unwrap_or(1);

        // CRITICAL: Never treat KiCad `power:PWR_FLAG` / `#FLG` ERC markers as electrical rails!
        if is_erc_flag_symbol(lib_id, &refdes, &value) {
            continue;
        }

        let lib_def = lib_symbols.get(lib_id);
        let is_power = lib_def.map(|l| l.is_power).unwrap_or(false)
            || lib_id.starts_with("power:")
            || refdes.starts_with("#PWR");

        if is_power {
            let rail_name = if !value.is_empty() {
                value.clone()
            } else {
                lib_id.split(':').next_back().unwrap_or("PWR").to_string()
            };
            rails.entry(rail_name.clone()).or_insert_with(|| RailDef {
                voltage: None,
                tolerance: None,
                max_current: None,
                reference: is_reference_rail(&rail_name),
            });

            if let Some(ld) = lib_def {
                for pin in &ld.pins {
                    let pt = transform_pin(sx, sy, rot, mirror_x, mirror_y, pin.local_x, pin.local_y);
                    let id = table.intern(pt);
                    pt_tags.entry(id).or_default().push(PointTag::Rail(rail_name.clone()));
                }
            } else {
                let pt = GridPt::from_mm(sx, sy);
                let id = table.intern(pt);
                pt_tags.entry(id).or_default().push(PointTag::Rail(rail_name));
            }
            continue;
        }

        if refdes.is_empty() || refdes.starts_with('#') {
            continue;
        }

        let mut pin_labels = Vec::new();
        if let Some(ld) = lib_def {
            let mut name_counts: HashMap<String, usize> = HashMap::new();
            for p in &ld.pins {
                *name_counts.entry(p.name.trim().to_string()).or_insert(0) += 1;
            }
            for pin in &ld.pins {
                if pin.unit != 0 && pin.unit != placed_unit {
                    continue;
                }
                let label = resolve_pin_label(pin, &name_counts);
                pin_labels.push(label.clone());
                let pt = transform_pin(sx, sy, rot, mirror_x, mirror_y, pin.local_x, pin.local_y);
                let id = table.intern(pt);
                pt_tags.entry(id).or_default().push(PointTag::Pin {
                    part: refdes.clone(),
                    pin: label,
                });
            }
        }

        let sym_uuid = sym
            .find_child("uuid")
            .and_then(|u| u.as_list()?.get(1)?.as_str())
            .map(|s| s.to_string());

        // Merge multi-unit placements of the same refdes into a single PartDef.
        parts
            .entry(refdes.clone())
            .and_modify(|existing| {
                if existing.uid.is_none() {
                    existing.uid = sym_uuid.clone();
                }
                for pl in &pin_labels {
                    if !existing.pins.contains(pl) {
                        existing.pins.push(pl.clone());
                    }
                }
            })
            .or_insert_with(|| PartDef {
                uid: sym_uuid,
                part_type: Some(infer_part_type(&refdes, lib_id)),
                lib: Some(format!("kicad:{lib_id}")),
                val: if value.is_empty() { None } else { Some(value) },
                pkg: if footprint.is_empty() {
                    None
                } else {
                    Some(footprint)
                },
                role: None,
                pins: pin_labels,
                no_connect: Vec::new(),
                attrs: IndexMap::new(),
            });
    }

    // 4. Parse wires, labels, global_labels, junctions.
    let mut wires: Vec<(GridPt, GridPt, usize, usize)> = Vec::new();
    for wire in root.children_by_tag("wire") {
        if let Some(pts) = wire.find_child("pts") {
            let xy_nodes: Vec<GridPt> = pts
                .children_by_tag("xy")
                .filter_map(|xy| {
                    let l = xy.as_list()?;
                    Some(GridPt::from_mm(l.get(1)?.as_f64()?, l.get(2)?.as_f64()?))
                })
                .collect();
            for win in xy_nodes.windows(2) {
                let a = win[0];
                let b = win[1];
                let id_a = table.intern(a);
                let id_b = table.intern(b);
                table.union(id_a, id_b);
                wires.push((a, b, id_a, id_b));
            }
        }
    }

    for tag_name in ["label", "global_label", "hierarchical_label"] {
        for lbl in root.children_by_tag(tag_name) {
            let Some(text) = lbl.as_list().and_then(|l| l.get(1)?.as_str()) else {
                continue;
            };
            if let Some((lx, ly, _)) = extract_at(lbl) {
                let pt = GridPt::from_mm(lx, ly);
                let id = table.intern(pt);
                pt_tags
                    .entry(id)
                    .or_default()
                    .push(PointTag::Label(text.to_string()));
            }
        }
    }

    for junc in root.children_by_tag("junction") {
        if let Some((jx, jy, _)) = extract_at(junc) {
            table.intern(GridPt::from_mm(jx, jy));
        }
    }

    // 5. Connect any point (pin, label, junction, wire endpoint) lying on a wire segment.
    let num_pts = table.id_to_pt.len();
    for id in 0..num_pts {
        let p = table.id_to_pt[id];
        for &(a, b, id_a, _) in &wires {
            if point_on_segment(p, a, b) {
                table.union(id, id_a);
            }
        }
    }

    // 6. Merge identical label names across the schematic.
    let mut label_first_id: HashMap<String, usize> = HashMap::new();
    for (&id, tags) in &pt_tags {
        for tag in tags {
            if let PointTag::Label(name) = tag {
                if let Some(&first_id) = label_first_id.get(name) {
                    table.union(first_id, id);
                } else {
                    label_first_id.insert(name.clone(), id);
                }
            }
        }
    }

    // 7. Merge identical rail names across power symbols.
    let mut rail_first_id: HashMap<String, usize> = HashMap::new();
    for (&id, tags) in &pt_tags {
        for tag in tags {
            if let PointTag::Rail(name) = tag {
                if let Some(&first_id) = rail_first_id.get(name) {
                    table.union(first_id, id);
                } else {
                    rail_first_id.insert(name.clone(), id);
                }
            }
        }
    }

    // 8. Group connected components into `.mao` wiring statements.
    struct NetGroup {
        rails: IndexSet<String>,
        labels: IndexSet<String>,
        pins: IndexSet<(String, String)>,
    }

    let mut groups: IndexMap<usize, NetGroup> = IndexMap::new();
    for id in 0..num_pts {
        let root_id = table.find(id);
        if let Some(tags) = pt_tags.get(&id) {
            let group = groups.entry(root_id).or_insert_with(|| NetGroup {
                rails: IndexSet::new(),
                labels: IndexSet::new(),
                pins: IndexSet::new(),
            });
            for tag in tags {
                match tag {
                    PointTag::Pin { part, pin } => {
                        group.pins.insert((part.clone(), pin.clone()));
                    }
                    PointTag::Rail(r) => {
                        group.rails.insert(r.clone());
                    }
                    PointTag::Label(l) => {
                        group.labels.insert(l.clone());
                    }
                }
            }
        }
    }

    let mut nets: Vec<String> = Vec::new();
    for (_, group) in groups {
        if group.pins.is_empty() {
            continue;
        }
        // Group pins by part to emit compact `U1.{GND1, GND2}` syntax when multiple pins on same part share a net.
        let mut by_part: IndexMap<String, Vec<String>> = IndexMap::new();
        for (part, pin) in &group.pins {
            by_part.entry(part.clone()).or_default().push(pin.clone());
        }
        let endpoints: Vec<String> = by_part
            .into_iter()
            .map(|(part, pins)| {
                if pins.len() == 1 {
                    format!("{part}.{}", pins[0])
                } else {
                    format!("{part}.{{{}}}", pins.join(", "))
                }
            })
            .collect();

        if let Some(rail) = group.rails.first() {
            for ep in endpoints {
                nets.push(format!("rail({rail}) --> {ep}"));
            }
        } else if endpoints.len() >= 2 {
            let op = match group.labels.first() {
                Some(lbl) => format!("--[{lbl}]-->"),
                None => "-->".to_string(),
            };
            nets.push(endpoints.join(&format!(" {op} ")));
        }
    }

    let title = project_name
        .map(|s| s.to_string())
        .or_else(|| {
            root.find_child("title_block")
                .and_then(|tb| tb.find_child("title"))
                .and_then(|t| t.as_list()?.get(1)?.as_str().map(|s| s.to_string()))
                .filter(|s| !s.is_empty())
        })
        .unwrap_or_else(|| "Imported_KiCad_Schematic".to_string());

    let sheet_uid = root
        .find_child("uuid")
        .and_then(|u| u.as_list()?.get(1)?.as_str())
        .map(|s| s.to_string());

    Ok(MaoDocument {
        mao: "0.1".to_string(),
        project: title,
        sheet_uid,
        description: Some("Imported from KiCad schematic (.kicad_sch)".to_string()),
        rails,
        parts,
        nets,
        constraints: Vec::new(),
    })
}

/// Serialize a `MaoDocument` into clean YAML + Mermaid-like wiring text.
pub fn serialize_mao(doc: &MaoDocument) -> Result<String, KicadError> {
    Ok(serde_yaml::to_string(doc)?)
}
