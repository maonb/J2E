use std::collections::HashMap;

use j2e_core::netlist::{Netlist, PinRef};

use crate::scene::{
    Junction, NetLabel, PinSide, PlacedSymbol, Point, RailSymbol, SchematicScene, WirePolyline,
};

const RAIL_STUB: f64 = 16.0;

#[derive(Debug, Clone, Copy)]
struct PinGeom {
    tip: Point,
    side: PinSide,
}

fn push_unique(pts: &mut Vec<Point>, p: Point) {
    if let Some(last) = pts.last() {
        if (last.x - p.x).abs() < 0.01 && (last.y - p.y).abs() < 0.01 {
            return;
        }
    }
    pts.push(p);
}

/// Deterministically nudge a vertical channel X coordinate to avoid overlapping symbol bodies.
fn nudge_vertical_channel(candidate_x: f64, y1: f64, y2: f64, symbols: &[PlacedSymbol]) -> f64 {
    const MARGIN: f64 = 12.0;
    let seg_top = y1.min(y2);
    let seg_bot = y1.max(y2);

    if (seg_bot - seg_top).abs() < 1.0 {
        return candidate_x;
    }

    let mut intervals: Vec<(f64, f64)> = Vec::new();
    for sym in symbols {
        if seg_bot > sym.bounds.y - MARGIN && seg_top < sym.bounds.bottom() + MARGIN {
            intervals.push((sym.bounds.x - MARGIN, sym.bounds.right() + MARGIN));
        }
    }

    if intervals.is_empty() {
        return candidate_x;
    }

    intervals.sort_by(|a, b| {
        a.0.partial_cmp(&b.0)
            .unwrap_or(std::cmp::Ordering::Equal)
            .then_with(|| a.1.partial_cmp(&b.1).unwrap_or(std::cmp::Ordering::Equal))
    });

    let mut merged: Vec<(f64, f64)> = Vec::new();
    for (l, r) in intervals {
        if let Some(last) = merged.last_mut() {
            if l <= last.1 + 0.5 {
                last.1 = last.1.max(r);
                continue;
            }
        }
        merged.push((l, r));
    }

    for (l, r) in &merged {
        if candidate_x > *l && candidate_x < *r {
            if (candidate_x - l) <= (r - candidate_x) {
                return *l;
            } else {
                return *r;
            }
        }
    }

    candidate_x
}

/// Route orthogonal wires, rail symbols, junctions, and net labels for a placed schematic.
pub fn route_schematic(
    netlist: &Netlist,
    symbols: Vec<PlacedSymbol>,
) -> SchematicScene {
    // Build pin lookup table: PinRef -> PinGeom
    let mut pin_geom: HashMap<PinRef, PinGeom> = HashMap::new();
    for sym in &symbols {
        for pin in &sym.pins {
            pin_geom.insert(
                PinRef {
                    part: sym.refdes.clone(),
                    pin: pin.name.clone(),
                },
                PinGeom {
                    tip: pin.tip_pt,
                    side: pin.side,
                },
            );
        }
    }

    let mut wires: Vec<WirePolyline> = Vec::new();
    let mut junctions: Vec<Junction> = Vec::new();
    let mut rail_symbols: Vec<RailSymbol> = Vec::new();
    let mut labels: Vec<NetLabel> = Vec::new();

    let mut track_counter: usize = 0;

    for (net_name, net) in &netlist.nets {
        let is_high_speed = net.attrs.contains_key("diff")
            || net.attrs.contains_key("Z0")
            || net.attrs.contains_key("match")
            || net.attrs.contains_key("high_dvdt");

        // 1. Power / Ground rails: attach crisp upward power flags or downward GND symbols at each pin.
        if net.is_rail {
            let is_ground = netlist
                .rails
                .get(net_name)
                .map(|r| r.reference)
                .unwrap_or(false);

            for pin_ref in &net.pins {
                let Some(pg) = pin_geom.get(pin_ref) else {
                    continue;
                };
                let (stub_end, pts) = match (pg.side, is_ground) {
                    (PinSide::Top, false) => {
                        let end = Point::new(pg.tip.x, pg.tip.y - RAIL_STUB);
                        (end, vec![pg.tip, end])
                    }
                    (PinSide::Bottom, true) => {
                        let end = Point::new(pg.tip.x, pg.tip.y + RAIL_STUB);
                        (end, vec![pg.tip, end])
                    }
                    (PinSide::Left, gnd) => {
                        let elbow = Point::new(pg.tip.x - 10.0, pg.tip.y);
                        let dy = if gnd { RAIL_STUB } else { -RAIL_STUB };
                        let end = Point::new(elbow.x, elbow.y + dy);
                        (end, vec![pg.tip, elbow, end])
                    }
                    (PinSide::Right, gnd) => {
                        let elbow = Point::new(pg.tip.x + 10.0, pg.tip.y);
                        let dy = if gnd { RAIL_STUB } else { -RAIL_STUB };
                        let end = Point::new(elbow.x, elbow.y + dy);
                        (end, vec![pg.tip, elbow, end])
                    }
                    (_, gnd) => {
                        let dy = if gnd { RAIL_STUB } else { -RAIL_STUB };
                        let end = Point::new(pg.tip.x, pg.tip.y + dy);
                        (end, vec![pg.tip, end])
                    }
                };

                wires.push(WirePolyline {
                    net: net_name.clone(),
                    points: pts,
                    is_high_speed: false,
                    is_power: true,
                });
                rail_symbols.push(RailSymbol {
                    rail_name: net_name.clone(),
                    is_ground,
                    pos: stub_end,
                    pin_tip: pg.tip,
                });
            }
            continue;
        }

        // 2. Signal nets: collect valid pin geometries.
        let mut net_pins: Vec<PinGeom> = net
            .pins
            .iter()
            .filter_map(|p| pin_geom.get(p).copied())
            .collect();

        if net_pins.len() < 2 {
            continue;
        }

        // Sort pins left-to-right, then top-to-bottom for deterministic routing.
        net_pins.sort_by(|a, b| {
            a.tip
                .x
                .partial_cmp(&b.tip.x)
                .unwrap_or(std::cmp::Ordering::Equal)
                .then_with(|| {
                    a.tip
                        .y
                        .partial_cmp(&b.tip.y)
                        .unwrap_or(std::cmp::Ordering::Equal)
                })
        });

        // Compute horizontal/vertical span; for high-fanout nets (>= 4 pins) or long cross-sheet jumps,
        // promote to clean Net Flags at every pin to eliminate spaghetti wires across large schematics.
        let min_x = net_pins.iter().map(|p| p.tip.x).fold(f64::INFINITY, f64::min);
        let max_x = net_pins
            .iter()
            .map(|p| p.tip.x)
            .fold(f64::NEG_INFINITY, f64::max);
        let min_y_span = net_pins.iter().map(|p| p.tip.y).fold(f64::INFINITY, f64::min);
        let max_y_span = net_pins
            .iter()
            .map(|p| p.tip.y)
            .fold(f64::NEG_INFINITY, f64::max);

        let use_net_flags =
            net_pins.len() >= 4 || (max_x - min_x) > 480.0 || (max_y_span - min_y_span) > 520.0;

        if use_net_flags {
            for pg in &net_pins {
                let (dx, dy, align_right) = match pg.side {
                    PinSide::Left => (-18.0, 0.0, true),
                    PinSide::Right => (18.0, 0.0, false),
                    PinSide::Top => (0.0, -14.0, false),
                    PinSide::Bottom => (0.0, 14.0, false),
                };
                let end = Point::new(pg.tip.x + dx, pg.tip.y + dy);
                wires.push(WirePolyline {
                    net: net_name.clone(),
                    points: vec![pg.tip, end],
                    is_high_speed,
                    is_power: false,
                });
                labels.push(NetLabel {
                    net: net_name.clone(),
                    pos: end,
                    is_flag: true,
                    align_right,
                });
            }
            continue;
        }

        // Stepped channel X so parallel nets (like 8-bit buses or diff pairs) stay cleanly separated.
        let offset = ((track_counter % 8) as f64 - 3.5) * 14.0;
        track_counter += 1;

        if net_pins.len() == 2 {
            let a = net_pins[0];
            let b = net_pins[1];
            let mut pts = Vec::new();
            push_unique(&mut pts, a.tip);

            if (a.tip.y - b.tip.y).abs() < 1.0 {
                // Direct horizontal wire
                push_unique(&mut pts, b.tip);
            } else if (a.tip.x - b.tip.x).abs() < 1.0 {
                // Direct vertical wire
                push_unique(&mut pts, b.tip);
            } else {
                // Orthogonal Z-route through midpoint channel
                let lo = a.tip.x.min(b.tip.x);
                let hi = a.tip.x.max(b.tip.x);
                let raw_mid_x = if hi - lo > 24.0 {
                    ((a.tip.x + b.tip.x) / 2.0 + offset).clamp(lo + 12.0, hi - 12.0)
                } else {
                    (lo + hi) / 2.0
                };
                let mid_x = nudge_vertical_channel(raw_mid_x, a.tip.y, b.tip.y, &symbols);
                push_unique(&mut pts, Point::new(mid_x, a.tip.y));
                push_unique(&mut pts, Point::new(mid_x, b.tip.y));
                push_unique(&mut pts, b.tip);
            }

            // Place label on the first horizontal segment if named
            if !net_name.starts_with("NET_") {
                let lx = (a.tip.x + b.tip.x) / 2.0;
                let ly = a.tip.y - 5.0;
                labels.push(NetLabel {
                    net: net_name.clone(),
                    pos: Point::new(lx, ly),
                    is_flag: false,
                    align_right: false,
                });
            }

            wires.push(WirePolyline {
                net: net_name.clone(),
                points: pts,
                is_high_speed,
                is_power: false,
            });
        } else {
            // Multi-pin net (3+ pins): vertical trunk at channel X + horizontal branches to every pin.
            let avg_x: f64 =
                net_pins.iter().map(|p| p.tip.x).sum::<f64>() / (net_pins.len() as f64);
            let min_y = net_pins.iter().map(|p| p.tip.y).fold(f64::INFINITY, f64::min);
            let max_y = net_pins
                .iter()
                .map(|p| p.tip.y)
                .fold(f64::NEG_INFINITY, f64::max);
            let trunk_x = nudge_vertical_channel(avg_x + offset, min_y, max_y, &symbols);

            // Vertical trunk
            if (max_y - min_y).abs() >= 1.0 {
                wires.push(WirePolyline {
                    net: net_name.clone(),
                    points: vec![Point::new(trunk_x, min_y), Point::new(trunk_x, max_y)],
                    is_high_speed,
                    is_power: false,
                });
            }

            // Horizontal tap from each pin to trunk
            for pg in &net_pins {
                let tap = Point::new(trunk_x, pg.tip.y);
                if (pg.tip.x - trunk_x).abs() >= 0.5 {
                    wires.push(WirePolyline {
                        net: net_name.clone(),
                        points: vec![pg.tip, tap],
                        is_high_speed,
                        is_power: false,
                    });
                }
                // Interior T-junction dots along the vertical trunk
                if pg.tip.y > min_y + 1.0 && pg.tip.y < max_y - 1.0 {
                    junctions.push(Junction {
                        net: net_name.clone(),
                        pos: tap,
                    });
                }
            }

            if !net_name.starts_with("NET_") {
                let first_pin = net_pins[0];
                let lx = (first_pin.tip.x + trunk_x) / 2.0;
                let ly = first_pin.tip.y - 6.0;
                labels.push(NetLabel {
                    net: net_name.clone(),
                    pos: Point::new(lx, ly),
                    is_flag: false,
                    align_right: false,
                });
            }
        }
    }

    // Compute overall canvas bounding dimensions with generous padding.
    let mut max_w: f64 = 480.0;
    let mut max_h: f64 = 320.0;
    for sym in &symbols {
        max_w = max_w.max(sym.bounds.right() + 90.0);
        max_h = max_h.max(sym.bounds.bottom() + 90.0);
    }
    for rs in &rail_symbols {
        max_w = max_w.max(rs.pos.x + 80.0);
        max_h = max_h.max(rs.pos.y + 60.0);
    }

    SchematicScene {
        project: netlist.project.clone(),
        width: max_w.ceil(),
        height: max_h.ceil(),
        symbols,
        wires,
        junctions,
        rail_symbols,
        labels,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use indexmap::{IndexMap, IndexSet};
    use j2e_core::netlist::{Netlist, PinRef, ResolvedNet};
    use crate::scene::{Orientation, PinSide, PlacedPin, PlacedSymbol, Point, Rect, SymbolKind};

    #[test]
    fn z_route_nudges_mid_x_clear_of_blocking_symbol() {
        // Build a minimal netlist with one 2-pin net SIG
        let mut nets: IndexMap<String, ResolvedNet> = IndexMap::new();
        nets.insert(
            "SIG".to_string(),
            ResolvedNet {
                name: "SIG".to_string(),
                is_rail: false,
                pins: vec![
                    PinRef {
                        part: "R1".to_string(),
                        pin: "2".to_string(),
                    },
                    PinRef {
                        part: "R2".to_string(),
                        pin: "1".to_string(),
                    },
                ],
                attrs: IndexMap::new(),
            },
        );

        let netlist = Netlist {
            mao_version: "1.0".to_string(),
            project: "test".to_string(),
            description: None,
            rails: IndexMap::new(),
            parts: IndexMap::new(),
            nets,
            constraints: Vec::new(),
            referenced_rails: IndexSet::new(),
            compile_issues: Vec::new(),
        };

        // R1 with pin 2 at (40.0, 60.0)
        let r1 = PlacedSymbol {
            refdes: "R1".to_string(),
            unit_id: Some("R1".to_string()),
            unit_title: None,
            value: Some("100".to_string()),
            role: Some("resistor".to_string()),
            kind: SymbolKind::Resistor,
            orientation: Orientation::Horizontal,
            bounds: Rect {
                x: 20.0,
                y: 40.0,
                width: 40.0,
                height: 40.0,
            },
            pins: vec![
                PlacedPin {
                    name: "1".to_string(),
                    number: Some("1".to_string()),
                    connected: true,
                    is_no_connect: false,
                    side: PinSide::Left,
                    body_pt: Point::new(20.0, 60.0),
                    tip_pt: Point::new(10.0, 60.0),
                },
                PlacedPin {
                    name: "2".to_string(),
                    number: Some("2".to_string()),
                    connected: true,
                    is_no_connect: false,
                    side: PinSide::Right,
                    body_pt: Point::new(60.0, 60.0),
                    tip_pt: Point::new(40.0, 60.0),
                },
            ],
        };

        // R2 with pin 1 at (240.0, 160.0)
        let r2 = PlacedSymbol {
            refdes: "R2".to_string(),
            unit_id: Some("R2".to_string()),
            unit_title: None,
            value: Some("200".to_string()),
            role: Some("resistor".to_string()),
            kind: SymbolKind::Resistor,
            orientation: Orientation::Horizontal,
            bounds: Rect {
                x: 220.0,
                y: 140.0,
                width: 40.0,
                height: 40.0,
            },
            pins: vec![
                PlacedPin {
                    name: "1".to_string(),
                    number: Some("1".to_string()),
                    connected: true,
                    is_no_connect: false,
                    side: PinSide::Left,
                    body_pt: Point::new(220.0, 160.0),
                    tip_pt: Point::new(240.0, 160.0),
                },
                PlacedPin {
                    name: "2".to_string(),
                    number: Some("2".to_string()),
                    connected: true,
                    is_no_connect: false,
                    side: PinSide::Right,
                    body_pt: Point::new(260.0, 160.0),
                    tip_pt: Point::new(270.0, 160.0),
                },
            ],
        };

        // Blocking symbol U1 with bounds x:100..170, y:40..180
        let u1 = PlacedSymbol {
            refdes: "U1".to_string(),
            unit_id: Some("U1".to_string()),
            unit_title: None,
            value: Some("74HC04".to_string()),
            role: Some("ic".to_string()),
            kind: SymbolKind::IcBox,
            orientation: Orientation::Horizontal,
            bounds: Rect {
                x: 100.0,
                y: 40.0,
                width: 70.0,
                height: 140.0,
            },
            pins: vec![],
        };

        let symbols = vec![r1, r2, u1];

        let scene = route_schematic(&netlist, symbols);

        // Find the wire for net SIG
        let wire = scene
            .wires
            .iter()
            .find(|w| w.net == "SIG")
            .expect("SIG wire should exist");

        // The wire should have 4 points: [start, (mid_x, y1), (mid_x, y2), end]
        assert_eq!(wire.points.len(), 4, "Z-route should have 4 points");

        let start = wire.points[0];
        let mid1 = wire.points[1];
        let mid2 = wire.points[2];
        let end = wire.points[3];

        // Verify start and end match pin tips
        assert!((start.x - 40.0).abs() < 0.01 && (start.y - 60.0).abs() < 0.01);
        assert!((end.x - 240.0).abs() < 0.01 && (end.y - 160.0).abs() < 0.01);

        // Verify mid points share the same x
        let mid_x = mid1.x;
        assert!((mid1.x - mid2.x).abs() < 0.01, "mid points should share x");
        assert!((mid1.y - 60.0).abs() < 0.01, "mid1 y should be 60.0");
        assert!((mid2.y - 160.0).abs() < 0.01, "mid2 y should be 160.0");

        // Every segment must be orthogonal
        for i in 0..wire.points.len() - 1 {
            let p1 = wire.points[i];
            let p2 = wire.points[i + 1];
            let dx = (p1.x - p2.x).abs();
            let dy = (p1.y - p2.y).abs();
            assert!(
                dx < 0.01 || dy < 0.01,
                "Segment {}-{} is not orthogonal: dx={}, dy={}",
                i,
                i + 1,
                dx,
                dy
            );
        }

        // mid_x must clear U1's bounds (x:100..170) by at least 12.0 px
        // Forbidden interval: [100.0 - 12.0, 170.0 + 12.0] = [88.0, 182.0]
        assert!(
            mid_x <= 100.0 - 12.0 + 1e-6 || mid_x >= 170.0 + 12.0 - 1e-6,
            "mid_x {} should clear U1 bounds [88.0, 182.0]",
            mid_x
        );
    }

    #[test]
    fn multi_unit_bank_wire_does_not_cross_sibling_unit_body() {
        // Build a minimal netlist with one 2-pin net connecting U1.PA0 to R1.1
        let mut nets: IndexMap<String, ResolvedNet> = IndexMap::new();
        nets.insert(
            "SIG".to_string(),
            ResolvedNet {
                name: "SIG".to_string(),
                is_rail: false,
                pins: vec![
                    PinRef {
                        part: "U1".to_string(),
                        pin: "PA0".to_string(),
                    },
                    PinRef {
                        part: "R1".to_string(),
                        pin: "1".to_string(),
                    },
                ],
                attrs: IndexMap::new(),
            },
        );

        let netlist = Netlist {
            mao_version: "1.0".to_string(),
            project: "test".to_string(),
            description: None,
            rails: IndexMap::new(),
            parts: IndexMap::new(),
            nets,
            constraints: Vec::new(),
            referenced_rails: IndexSet::new(),
            compile_issues: Vec::new(),
        };

        // U1A: bounds x:20..90, y:40..120, pin PA0 at tip (108.0, 60.0)
        let u1a = PlacedSymbol {
            refdes: "U1".to_string(),
            unit_id: Some("U1A".to_string()),
            unit_title: None,
            value: Some("STM32".to_string()),
            role: Some("mcu".to_string()),
            kind: SymbolKind::IcBox,
            orientation: Orientation::Horizontal,
            bounds: Rect {
                x: 20.0,
                y: 40.0,
                width: 70.0,
                height: 80.0,
            },
            pins: vec![PlacedPin {
                name: "PA0".to_string(),
                number: Some("1".to_string()),
                connected: true,
                is_no_connect: false,
                side: PinSide::Right,
                body_pt: Point::new(90.0, 60.0),
                tip_pt: Point::new(108.0, 60.0),
            }],
        };

        // U1B: bounds x:140..220, y:50..190 (blocking symbol)
        let u1b = PlacedSymbol {
            refdes: "U1".to_string(),
            unit_id: Some("U1B".to_string()),
            unit_title: None,
            value: Some("STM32".to_string()),
            role: Some("mcu".to_string()),
            kind: SymbolKind::IcBox,
            orientation: Orientation::Horizontal,
            bounds: Rect {
                x: 140.0,
                y: 50.0,
                width: 80.0,
                height: 140.0,
            },
            pins: vec![],
        };

        // R1: bounds x:260..300, y:140..180, pin 1 at tip (242.0, 160.0)
        let r1 = PlacedSymbol {
            refdes: "R1".to_string(),
            unit_id: Some("R1".to_string()),
            unit_title: None,
            value: Some("100".to_string()),
            role: Some("resistor".to_string()),
            kind: SymbolKind::Resistor,
            orientation: Orientation::Horizontal,
            bounds: Rect {
                x: 260.0,
                y: 140.0,
                width: 40.0,
                height: 40.0,
            },
            pins: vec![
                PlacedPin {
                    name: "1".to_string(),
                    number: Some("1".to_string()),
                    connected: true,
                    is_no_connect: false,
                    side: PinSide::Left,
                    body_pt: Point::new(260.0, 160.0),
                    tip_pt: Point::new(242.0, 160.0),
                },
                PlacedPin {
                    name: "2".to_string(),
                    number: Some("2".to_string()),
                    connected: true,
                    is_no_connect: false,
                    side: PinSide::Right,
                    body_pt: Point::new(300.0, 160.0),
                    tip_pt: Point::new(310.0, 160.0),
                },
            ],
        };

        let symbols = vec![u1a, u1b, r1];

        let scene = route_schematic(&netlist, symbols);

        // Find the wire for net SIG
        let wire = scene
            .wires
            .iter()
            .find(|w| w.net == "SIG")
            .expect("SIG wire should exist");

        // The wire should have 4 points for a Z-route
        assert_eq!(wire.points.len(), 4, "Z-route should have 4 points");

        let start = wire.points[0];
        let mid1 = wire.points[1];
        let mid2 = wire.points[2];
        let end = wire.points[3];

        // Verify start and end match pin tips
        assert!((start.x - 108.0).abs() < 0.01 && (start.y - 60.0).abs() < 0.01);
        assert!((end.x - 242.0).abs() < 0.01 && (end.y - 160.0).abs() < 0.01);

        // Verify mid points share the same x
        let trunk_x = mid1.x;
        assert!((mid1.x - mid2.x).abs() < 0.01, "mid points should share x");
        assert!((mid1.y - 60.0).abs() < 0.01, "mid1 y should be 60.0");
        assert!((mid2.y - 160.0).abs() < 0.01, "mid2 y should be 160.0");

        // Every segment must be orthogonal
        for i in 0..wire.points.len() - 1 {
            let p1 = wire.points[i];
            let p2 = wire.points[i + 1];
            let dx = (p1.x - p2.x).abs();
            let dy = (p1.y - p2.y).abs();
            assert!(
                dx < 0.01 || dy < 0.01,
                "Segment {}-{} is not orthogonal: dx={}, dy={}",
                i,
                i + 1,
                dx,
                dy
            );
        }

        // The vertical segment X (trunk_x) must clear U1B's bounds (x:140..220) by at least 12.0 px
        // Forbidden interval: [140.0 - 12.0, 220.0 + 12.0] = [128.0, 232.0]
        assert!(
            trunk_x <= 140.0 - 12.0 + 1e-6 || trunk_x >= 220.0 + 12.0 - 1e-6,
            "trunk_x {} should clear U1B bounds [128.0, 232.0]",
            trunk_x
        );
    }
}
