pub mod placer;
pub mod router;
pub mod scene;
pub mod svg;
pub mod symbol;

use std::collections::HashMap;

use j2e_core::netlist::{Netlist, PinRef};

pub use scene::{PartPlacementOverride, SchematicScene};
pub use svg::render_svg;

use scene::{Orientation, PinSide, PlacedSymbol, Point, Rect};

#[derive(Debug, Clone)]
pub struct LayoutOptions {
    /// Default `false`: NEVER hide unconnected pins in interactive Studio or default KiCad mode!
    pub fold_unconnected_pins: bool,
    /// Default `true`: Split multi-unit parts (`unit_count > 1` or > 28 pins) into U1A, U1B...
    pub split_multi_unit: bool,
    pub resolved_parts: HashMap<String, j2e_parts::ResolvedPart>,
}

impl Default for LayoutOptions {
    fn default() -> Self {
        Self {
            fold_unconnected_pins: false,
            split_multi_unit: true,
            resolved_parts: HashMap::new(),
        }
    }
}

fn rotate_pt_cw_90(p: Point, center: Point) -> Point {
    // In Y-down coordinates, 90° clockwise around `center` is (cx - (y - cy), cy + (x - cx)).
    Point::new(center.x - (p.y - center.y), center.y + (p.x - center.x))
}

fn rotate_side_cw_90(side: PinSide) -> PinSide {
    match side {
        PinSide::Left => PinSide::Top,
        PinSide::Top => PinSide::Right,
        PinSide::Right => PinSide::Bottom,
        PinSide::Bottom => PinSide::Left,
    }
}

fn apply_override(sym: &mut PlacedSymbol, ov: PartPlacementOverride) {
    let steps = ov.rotation_steps % 4;
    let center = sym.bounds.center();

    for _ in 0..steps {
        sym.orientation = match sym.orientation {
            Orientation::Horizontal => Orientation::Vertical,
            Orientation::Vertical => Orientation::Horizontal,
        };
        let new_w = sym.bounds.height;
        let new_h = sym.bounds.width;
        sym.bounds = Rect {
            x: center.x - new_w / 2.0,
            y: center.y - new_h / 2.0,
            width: new_w,
            height: new_h,
        };
        for pin in &mut sym.pins {
            pin.side = rotate_side_cw_90(pin.side);
            pin.body_pt = rotate_pt_cw_90(pin.body_pt, center);
            pin.tip_pt = rotate_pt_cw_90(pin.tip_pt, center);
        }
    }

    if ov.dx.abs() > 1e-6 || ov.dy.abs() > 1e-6 {
        sym.bounds.x += ov.dx;
        sym.bounds.y += ov.dy;
        for pin in &mut sym.pins {
            pin.body_pt.x += ov.dx;
            pin.body_pt.y += ov.dy;
            pin.tip_pt.x += ov.dx;
            pin.tip_pt.y += ov.dy;
        }
    }
}

/// Automatically lay out a compiled `Netlist` into a complete `SchematicScene`.
pub fn layout_schematic(netlist: &Netlist) -> SchematicScene {
    layout_schematic_with_options(netlist, &HashMap::new(), &LayoutOptions::default())
}

/// Lay out a compiled `Netlist` while honoring interactive user Move & Rotate overrides,
/// then orthogonally re-route all wires, junctions, and rail symbols in real time.
pub fn layout_schematic_with_overrides(
    netlist: &Netlist,
    overrides: &HashMap<String, PartPlacementOverride>,
) -> SchematicScene {
    layout_schematic_with_options(netlist, overrides, &LayoutOptions::default())
}

/// Lay out a compiled `Netlist` with full control over layout options and overrides.
pub fn layout_schematic_with_options(
    netlist: &Netlist,
    overrides: &HashMap<String, PartPlacementOverride>,
    options: &LayoutOptions,
) -> SchematicScene {
    let mut pin_rail_map: HashMap<PinRef, (String, bool)> = HashMap::new();
    for (net_name, net) in &netlist.nets {
        if net.is_rail {
            let is_ref = netlist
                .rails
                .get(net_name)
                .map(|r| r.reference)
                .unwrap_or(false);
            for p in &net.pins {
                pin_rail_map.insert(p.clone(), (net_name.clone(), is_ref));
            }
        }
    }

    let mut symbols = placer::place_symbols_with_options(netlist, &pin_rail_map, options);
    if !overrides.is_empty() {
        for sym in &mut symbols {
            if let Some(ov) = overrides
                .get(sym.override_key())
                .or_else(|| overrides.get(&sym.refdes))
            {
                apply_override(sym, *ov);
            }
        }
    }
    router::route_schematic(netlist, symbols)
}
