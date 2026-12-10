use std::collections::{HashMap, HashSet, VecDeque};

use indexmap::IndexMap;
use j2e_core::netlist::{Netlist, PinRef};

use crate::scene::{PinSide, PlacedSymbol, SymbolKind};
use crate::symbol::{build_symbol_templates, infer_symbol_kind, SymbolTemplate, PIN_LEN};

const MARGIN_X: f64 = 80.0;
const MARGIN_Y: f64 = 88.0;
const CHANNEL_X: f64 = 152.0;
const CHANNEL_Y: f64 = 64.0;

/// Compute non-overlapping, signal-flow-ordered symbol placements for a `Netlist`.
pub fn place_symbols(
    netlist: &Netlist,
    pin_rail_map: &HashMap<PinRef, (String, bool)>,
) -> Vec<PlacedSymbol> {
    place_symbols_with_options(netlist, pin_rail_map, &crate::LayoutOptions::default())
}

/// Compute non-overlapping, signal-flow-ordered symbol placements for a `Netlist`
/// with configurable layout options.
pub fn place_symbols_with_options(
    netlist: &Netlist,
    pin_rail_map: &HashMap<PinRef, (String, bool)>,
    options: &crate::LayoutOptions,
) -> Vec<PlacedSymbol> {
    if netlist.parts.is_empty() {
        return Vec::new();
    }

    // 1. Infer symbol kinds for ranking.
    let mut kinds: IndexMap<String, SymbolKind> = IndexMap::new();
    for (refdes, part) in &netlist.parts {
        kinds.insert(refdes.clone(), infer_symbol_kind(refdes, part));
    }

    // 2. Build signal-net adjacency graph between parts (ignoring global power/GND rails).
    let mut adj: IndexMap<String, Vec<String>> = IndexMap::new();
    for refdes in netlist.parts.keys() {
        adj.insert(refdes.clone(), Vec::new());
    }
    for net in netlist.nets.values() {
        if net.is_rail {
            continue;
        }
        let mut net_parts: Vec<String> = Vec::new();
        for p in &net.pins {
            if netlist.parts.contains_key(&p.part) && !net_parts.contains(&p.part) {
                net_parts.push(p.part.clone());
            }
        }
        for i in 0..net_parts.len() {
            for j in (i + 1)..net_parts.len() {
                let a = &net_parts[i];
                let b = &net_parts[j];
                if let Some(list_a) = adj.get_mut(a) {
                    if !list_a.contains(b) {
                        list_a.push(b.clone());
                    }
                }
                if let Some(list_b) = adj.get_mut(b) {
                    if !list_b.contains(a) {
                        list_b.push(a.clone());
                    }
                }
            }
        }
    }

    // 3. Assign column ranks (left -> right signal flow).
    let mut rank: HashMap<String, usize> = HashMap::new();
    let mut queue: VecDeque<String> = VecDeque::new();

    // Seed rank 0 with Connectors first; if none, seed with primary IC or first input part.
    for (refdes, kind) in &kinds {
        if *kind == SymbolKind::Connector {
            rank.insert(refdes.clone(), 0);
            queue.push_back(refdes.clone());
        }
    }
    if queue.is_empty() {
        // Pick first IC or first part connected to a non-ground rail as seed.
        let seed = kinds
            .iter()
            .find(|(_, k)| **k == SymbolKind::IcBox)
            .or_else(|| kinds.iter().next())
            .map(|(k, _)| k.clone());
        if let Some(s) = seed {
            rank.insert(s.clone(), 0);
            queue.push_back(s);
        }
    }

    while let Some(curr) = queue.pop_front() {
        let curr_rank = rank[&curr];
        if let Some(neighbors) = adj.get(&curr) {
            for nb in neighbors {
                if !rank.contains_key(nb) {
                    rank.insert(nb.clone(), curr_rank + 1);
                    queue.push_back(nb.clone());
                }
            }
        }
    }

    // Place any disconnected/decoupling-only parts (e.g., caps connected only to rails)
    // near their constraint target if specified, otherwise in rank 0 or 1.
    let mut decouple_target: HashMap<String, String> = HashMap::new();
    for c in &netlist.constraints {
        if c.kind == "decouple" {
            if let Some(to) = c.params.get("to") {
                if let Some((target_part, _)) = to.split_once('.') {
                    decouple_target.insert(c.target.clone(), target_part.to_string());
                }
            }
        }
    }

    for refdes in kinds.keys() {
        if !rank.contains_key(refdes) {
            let assigned = decouple_target
                .get(refdes)
                .and_then(|t| rank.get(t).copied())
                .unwrap_or(0);
            rank.insert(refdes.clone(), assigned);
        }
    }

    // 3b. Compute neighbor-aware pin side hints (pins connecting to earlier columns go Left,
    //     pins connecting to later columns go Right) so buses never cross over IC bodies!
    let mut all_pin_hints: HashMap<String, HashMap<String, PinSide>> = HashMap::new();
    for net in netlist.nets.values() {
        if net.is_rail {
            continue;
        }
        for pin in &net.pins {
            let Some(&my_rank) = rank.get(&pin.part) else {
                continue;
            };
            let mut left_votes = 0usize;
            let mut right_votes = 0usize;
            for other in &net.pins {
                if other.part == pin.part {
                    continue;
                }
                if let Some(&other_rank) = rank.get(&other.part) {
                    if other_rank < my_rank {
                        left_votes += 1;
                    } else if other_rank > my_rank {
                        right_votes += 1;
                    }
                }
            }
            if left_votes > 0 && right_votes == 0 {
                all_pin_hints
                    .entry(pin.part.clone())
                    .or_default()
                    .insert(pin.pin.clone(), PinSide::Left);
            } else if right_votes > 0 && left_votes == 0 {
                all_pin_hints
                    .entry(pin.part.clone())
                    .or_default()
                    .insert(pin.pin.clone(), PinSide::Right);
            }
        }
    }

    // 3c. Build sized symbol templates using the computed neighbor pin hints.
    let empty_hints: HashMap<String, PinSide> = HashMap::new();
    let mut templates: IndexMap<String, SymbolTemplate> = IndexMap::new();
    for (refdes, part) in &netlist.parts {
        let hints = all_pin_hints.get(refdes).unwrap_or(&empty_hints);
        let resolved = options.resolved_parts.get(refdes);
        let tmpls = build_symbol_templates(refdes, part, netlist, pin_rail_map, hints, resolved, options);
        for tmpl in tmpls {
            let key = tmpl.override_key().to_string();
            templates.insert(key, tmpl);
        }
    }

    // 4. Group parts by column rank.
    let max_rank = rank.values().copied().max().unwrap_or(0);
    let mut columns: Vec<Vec<String>> = vec![Vec::new(); max_rank + 1];
    for key in templates.keys() {
        let tmpl = &templates[key];
        let r = rank[&tmpl.refdes];
        columns[r].push(key.clone());
    }

    // Sort within each column: ICs/Connectors first, then horizontal passives, then vertical passives,
    // refined by barycenter of previous column's row indices.
    let mut row_index: HashMap<String, f64> = HashMap::new();
    for (col_idx, col) in columns.iter_mut().enumerate() {
        if col_idx == 0 {
            col.sort_by(|a, b| {
                let kind_rank_a = match templates[a].kind {
                    SymbolKind::Connector => 0,
                    SymbolKind::IcBox => 1,
                    _ => 2,
                };
                let kind_rank_b = match templates[b].kind {
                    SymbolKind::Connector => 0,
                    SymbolKind::IcBox => 1,
                    _ => 2,
                };
                (kind_rank_a, &templates[a].refdes, a.as_str())
                    .cmp(&(kind_rank_b, &templates[b].refdes, b.as_str()))
            });
        } else {
            let mut bary: HashMap<String, f64> = HashMap::new();
            for key in col.iter() {
                let tmpl = &templates[key];
                let logical_refdes = &tmpl.refdes;
                let mut sum = 0.0;
                let mut count = 0usize;
                if let Some(nbs) = adj.get(logical_refdes) {
                    for nb in nbs {
                        if let Some(&prev_row) = row_index.get(nb) {
                            sum += prev_row;
                            count += 1;
                        }
                    }
                }
                let score = if count > 0 {
                    sum / (count as f64)
                } else {
                    100.0
                };
                bary.insert(key.clone(), score);
            }
            col.sort_by(|a, b| {
                bary[a]
                    .partial_cmp(&bary[b])
                    .unwrap_or(std::cmp::Ordering::Equal)
                    .then_with(|| templates[a].refdes.cmp(&templates[b].refdes))
                    .then_with(|| a.cmp(b))
            });
        }
        // Populate row_index keyed by logical refdes using the first row index of its units.
        for (i, key) in col.iter().enumerate() {
            let logical_refdes = &templates[key].refdes;
            if !row_index.contains_key(logical_refdes) {
                row_index.insert(logical_refdes.clone(), i as f64);
            }
        }
    }

    // 5. Assign exact coordinates column-by-column with zero overlap.
    //    For large sheets (> 20 parts), compute dynamic `max_col_height` for a balanced ~1.5:1 landscape aspect ratio.
    let max_col_height: f64 = if templates.len() > 20 {
        let total_area: f64 = templates
            .values()
            .map(|t| (t.total_width() + CHANNEL_X) * (t.total_height() + CHANNEL_Y))
            .sum();
        (total_area / 1.55).sqrt().max(1150.0)
    } else {
        f64::INFINITY
    };
    let mut placed: Vec<PlacedSymbol> = Vec::with_capacity(templates.len());
    let mut cursor_x = MARGIN_X;
    let mut seen: HashSet<String> = HashSet::new();

    for col in &columns {
        if col.is_empty() {
            continue;
        }
        // Split column into sub-columns if taller than `max_col_height`.
        let mut sub_cols: Vec<Vec<&String>> = Vec::new();
        let mut curr_sub: Vec<&String> = Vec::new();
        let mut curr_h = 0.0;
        for key in col {
            let h = templates[key].total_height() + CHANNEL_Y;
            if !curr_sub.is_empty() && curr_h + h > max_col_height {
                sub_cols.push(curr_sub);
                curr_sub = Vec::new();
                curr_h = 0.0;
            }
            curr_sub.push(key);
            curr_h += h;
        }
        if !curr_sub.is_empty() {
            sub_cols.push(curr_sub);
        }

        for sub in sub_cols {
            let col_width = sub
                .iter()
                .map(|k| templates[*k].total_width())
                .fold(0.0_f64, f64::max);

            let mut cursor_y = MARGIN_Y;
            for key in sub {
                if !seen.insert(key.clone()) {
                    continue;
                }
                let tmpl = &templates[key];
                let left_stub = if tmpl.local_pins.iter().any(|p| p.side == PinSide::Left) {
                    PIN_LEN
                } else {
                    0.0
                };
                let bx = cursor_x + left_stub + (col_width - tmpl.total_width()) / 2.0;
                let by = cursor_y + tmpl.clearance_top();
                placed.push(tmpl.instantiate(bx, by));
                cursor_y += tmpl.total_height() + CHANNEL_Y;
            }

            cursor_x += col_width + CHANNEL_X;
        }
    }

    placed
}
