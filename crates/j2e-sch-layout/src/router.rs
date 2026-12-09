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
                let mid_x = if hi - lo > 24.0 {
                    ((a.tip.x + b.tip.x) / 2.0 + offset).clamp(lo + 12.0, hi - 12.0)
                } else {
                    (lo + hi) / 2.0
                };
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
            let trunk_x = avg_x + offset;
            let min_y = net_pins.iter().map(|p| p.tip.y).fold(f64::INFINITY, f64::min);
            let max_y = net_pins
                .iter()
                .map(|p| p.tip.y)
                .fold(f64::NEG_INFINITY, f64::max);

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
