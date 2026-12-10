#![forbid(unsafe_code)]

mod editor;

use std::path::{Path, PathBuf};

use editor::{CanvasTool, NetFilter, SidebarTab, StudioState, WireTarget, snap_to_grid};
use j2e_core::erc::Severity;
use j2e_sch_layout::scene::{Orientation, PinSide, PlacedSymbol, Point, SymbolKind};
use rune::{
    Align, AppSpec, Color, Cursor, Cx, El, Key, LineCap, Phase, PointerButton, ScrollSpec, Shape,
    TextEdit, TextStyle, Tx, canvas, col, edit_access, el, row, text, text_input,
};

#[derive(Debug, Clone, Copy)]
struct Palette {
    bg_app: Color,
    bg_panel: Color,
    bg_card: Color,
    bg_card_active: Color,
    bg_input: Color,
    bg_ic_header: Color,
    border: Color,
    grid_dot: Color,
    txt_primary: Color,
    txt_muted: Color,
    txt_pin: Color,
    wire_sig: Color,
    wire_hs: Color,
    wire_pwr: Color,
    wire_gnd: Color,
    wire_highlight: Color,
    sym_stroke: Color,
    pin_stroke: Color,
    badge_pass: Color,
    badge_fail: Color,
    badge_warn: Color,
}

const DARK_PALETTE: Palette = Palette {
    bg_app: Color { r: 0.039, g: 0.063, b: 0.118, a: 1.0 },
    bg_panel: Color { r: 0.059, g: 0.090, b: 0.165, a: 1.0 },
    bg_card: Color { r: 0.106, g: 0.149, b: 0.220, a: 1.0 },
    bg_card_active: Color { r: 0.145, g: 0.245, b: 0.380, a: 1.0 },
    bg_input: Color { r: 0.035, g: 0.055, b: 0.102, a: 1.0 },
    bg_ic_header: Color { r: 0.118, g: 0.184, b: 0.294, a: 1.0 },
    border: Color { r: 0.188, g: 0.243, b: 0.325, a: 1.0 },
    grid_dot: Color { r: 0.165, g: 0.220, b: 0.310, a: 0.85 },
    txt_primary: Color { r: 0.965, g: 0.976, b: 0.988, a: 1.0 },
    txt_muted: Color { r: 0.580, g: 0.639, b: 0.722, a: 1.0 },
    txt_pin: Color { r: 0.820, g: 0.855, b: 0.902, a: 1.0 },
    wire_sig: Color { r: 0.220, g: 0.741, b: 0.973, a: 1.0 },
    wire_hs: Color { r: 0.961, g: 0.620, b: 0.043, a: 1.0 },
    wire_pwr: Color { r: 0.984, g: 0.443, b: 0.522, a: 1.0 },
    wire_gnd: Color { r: 0.431, g: 0.906, b: 0.620, a: 1.0 },
    wire_highlight: Color { r: 0.992, g: 0.878, b: 0.278, a: 1.0 },
    sym_stroke: Color { r: 0.886, g: 0.910, b: 0.941, a: 1.0 },
    pin_stroke: Color { r: 0.580, g: 0.639, b: 0.722, a: 1.0 },
    badge_pass: Color { r: 0.086, g: 0.396, b: 0.204, a: 1.0 },
    badge_fail: Color { r: 0.600, g: 0.106, b: 0.106, a: 1.0 },
    badge_warn: Color { r: 0.706, g: 0.325, b: 0.035, a: 1.0 },
};

const LIGHT_PALETTE: Palette = Palette {
    bg_app: Color { r: 0.969, g: 0.976, b: 0.988, a: 1.0 },
    bg_panel: Color { r: 1.0, g: 1.0, b: 1.0, a: 1.0 },
    bg_card: Color { r: 0.945, g: 0.961, b: 0.976, a: 1.0 },
    bg_card_active: Color { r: 0.859, g: 0.918, b: 0.996, a: 1.0 },
    bg_input: Color { r: 1.0, g: 1.0, b: 1.0, a: 1.0 },
    bg_ic_header: Color { r: 0.886, g: 0.910, b: 0.941, a: 1.0 },
    border: Color { r: 0.796, g: 0.835, b: 0.882, a: 1.0 },
    grid_dot: Color { r: 0.796, g: 0.835, b: 0.882, a: 0.85 },
    txt_primary: Color { r: 0.059, g: 0.090, b: 0.165, a: 1.0 },
    txt_muted: Color { r: 0.392, g: 0.455, b: 0.545, a: 1.0 },
    txt_pin: Color { r: 0.200, g: 0.255, b: 0.333, a: 1.0 },
    wire_sig: Color { r: 0.008, g: 0.518, b: 0.780, a: 1.0 },
    wire_hs: Color { r: 0.851, g: 0.467, b: 0.024, a: 1.0 },
    wire_pwr: Color { r: 0.882, g: 0.114, b: 0.282, a: 1.0 },
    wire_gnd: Color { r: 0.086, g: 0.506, b: 0.267, a: 1.0 },
    wire_highlight: Color { r: 0.918, g: 0.345, b: 0.047, a: 1.0 },
    sym_stroke: Color { r: 0.118, g: 0.161, b: 0.231, a: 1.0 },
    pin_stroke: Color { r: 0.392, g: 0.455, b: 0.545, a: 1.0 },
    badge_pass: Color { r: 0.086, g: 0.506, b: 0.267, a: 1.0 },
    badge_fail: Color { r: 0.725, g: 0.110, b: 0.110, a: 1.0 },
    badge_warn: Color { r: 0.780, g: 0.400, b: 0.040, a: 1.0 },
};

fn palette(s: &StudioState) -> Palette {
    if s.dark_mode { DARK_PALETTE } else { LIGHT_PALETTE }
}

fn with_alpha(c: Color, a: f32) -> Color {
    Color { a: (c.a * a).clamp(0.0, 1.0), ..c }
}

/// Returns true if spotlight dimming is active (only when tracing a Net, never when dragging/selecting a Part).
fn is_spotlight_active(s: &StudioState) -> bool {
    s.selected_net.is_some()
}

/// Returns true if `net_name` should stay bright under current spotlight selection.
fn is_net_focused(s: &StudioState, net_name: &str) -> bool {
    if let Some(sel_net) = &s.selected_net {
        return sel_net == net_name;
    }
    if let Some(sel_part) = &s.selected_part {
        if let Some(net) = s.netlist.as_ref().and_then(|nl| nl.nets.get(net_name)) {
            return net.pins.iter().any(|p| &p.part == sel_part);
        }
        return false;
    }
    true
}

/// Returns true if `refdes` should stay bright under current spotlight selection.
fn is_part_focused(s: &StudioState, refdes: &str) -> bool {
    if let Some(sel_part) = &s.selected_part {
        return sel_part == refdes;
    }
    if let Some(sel_net) = &s.selected_net {
        if let Some(net) = s.netlist.as_ref().and_then(|nl| nl.nets.get(sel_net)) {
            return net.pins.iter().any(|p| p.part == refdes);
        }
        return false;
    }
    true
}

fn mono(size: f32) -> TextStyle {
    TextStyle {
        size,
        ..rune::tok::type_::LABEL
    }
}

fn mono_bold(size: f32) -> TextStyle {
    TextStyle {
        size,
        weight: 600.0,
        ..rune::tok::type_::LABEL
    }
}

fn resolve_input_path() -> PathBuf {
    if let Ok(env_path) = std::env::var("J2E_FILE") {
        if !env_path.is_empty() {
            return PathBuf::from(env_path);
        }
    }
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut skip_next = false;
    for arg in &args {
        if skip_next {
            skip_next = false;
            continue;
        }
        if matches!(
            arg.as_str(),
            "--snap" | "--tree" | "--at" | "--script" | "--trace" | "--strip" | "--video" | "--html" | "--scene" | "--size"
        ) {
            skip_next = true;
            continue;
        }
        if arg.starts_with('-') {
            continue;
        }
        if Path::new(arg).exists() || arg.ends_with(".mao") {
            return PathBuf::from(arg);
        }
    }
    PathBuf::from("examples/02_buck_3v3.mao")
}

fn rect_points(x: f32, y: f32, w: f32, h: f32) -> Vec<[f32; 2]> {
    vec![[x, y], [x + w, y], [x + w, y + h], [x, y + h], [x, y]]
}

fn ring_points(cx: f32, cy: f32, r: f32) -> Vec<[f32; 2]> {
    (0..=16)
        .map(|i| {
            let a = (i as f32 / 16.0) * std::f32::consts::TAU;
            [cx + r * a.cos(), cy + r * a.sin()]
        })
        .collect()
}

fn build_schematic_shape(s: &StudioState, viewport_w: f32, viewport_h: f32) -> Shape {
    let pal = palette(s);
    let mut shape = Shape::new();

    // 1. Blueprint dot grid (dynamic to current viewport)
    if s.show_grid {
        let step = (24.0 * s.zoom).max(14.0);
        let ox = s.pan[0].rem_euclid(step);
        let oy = s.pan[1].rem_euclid(step);
        let cols = (viewport_w / step).ceil() as i32 + 1;
        let rows = (viewport_h / step).ceil() as i32 + 1;
        for gx in 0..cols.min(160) {
            for gy in 0..rows.min(120) {
                let p = [ox + gx as f32 * step, oy + gy as f32 * step];
                shape = shape.line(p, p, 1.5, LineCap::Round, with_alpha(pal.grid_dot, 0.75));
            }
        }
    }

    let Some(scene) = &s.scene else {
        return shape;
    };
    let spotlight = is_spotlight_active(s);

    // 2. Orthogonal Wires (automatically re-routed on Move / Rotate!)
    for wire in &scene.wires {
        if wire.points.len() < 2 {
            continue;
        }
        let is_selected = s.selected_net.as_deref() == Some(wire.net.as_str());
        let is_hovered = s.hovered_net.as_deref() == Some(wire.net.as_str());
        let focused = is_net_focused(s, &wire.net);
        let base_color = if is_selected {
            pal.wire_highlight
        } else if wire.is_power {
            let is_gnd = s
                .netlist
                .as_ref()
                .and_then(|nl| nl.rails.get(&wire.net))
                .map(|r| r.reference)
                .unwrap_or(false);
            if is_gnd { pal.wire_gnd } else { pal.wire_pwr }
        } else if wire.is_high_speed {
            pal.wire_hs
        } else {
            pal.wire_sig
        };
        let color = if spotlight && !focused && !is_hovered {
            with_alpha(base_color, 0.45)
        } else {
            base_color
        };
        let width = if is_selected {
            3.8 * s.zoom
        } else if is_hovered {
            3.2 * s.zoom
        } else if spotlight && focused {
            2.8 * s.zoom
        } else if wire.is_high_speed {
            2.4 * s.zoom
        } else {
            2.0 * s.zoom
        };

        let pts: Vec<[f32; 2]> = wire
            .points
            .iter()
            .map(|p| s.world_to_screen(p.x, p.y))
            .collect();
        if is_selected {
            shape = shape.stroke(pts.clone(), (width + 4.0).max(4.0), with_alpha(pal.wire_highlight, 0.22));
        }
        shape = shape.stroke(pts, width.max(1.2), color);
    }

    // 3. Junction dots
    for j in &scene.junctions {
        let p = s.world_to_screen(j.pos.x, j.pos.y);
        let is_selected = s.selected_net.as_deref() == Some(j.net.as_str());
        let focused = is_net_focused(s, &j.net);
        let mut color = if is_selected { pal.wire_highlight } else { pal.wire_sig };
        if spotlight && !focused {
            color = with_alpha(color, 0.45);
        }
        shape = shape.line(p, p, (7.5 * s.zoom).max(4.5), LineCap::Round, color);
    }

    // 4. Rail & Ground symbols
    for rs in &scene.rail_symbols {
        let [x, y] = s.world_to_screen(rs.pos.x, rs.pos.y);
        let z = s.zoom;
        let is_selected = s.selected_net.as_deref() == Some(rs.rail_name.as_str());
        let focused = is_net_focused(s, &rs.rail_name);
        let alpha = if spotlight && !focused { 0.45 } else { 1.0 };
        if rs.is_ground {
            let c = with_alpha(if is_selected { pal.wire_highlight } else { pal.wire_gnd }, alpha);
            shape = shape
                .line([x - 9.0 * z, y], [x + 9.0 * z, y], 2.0 * z, LineCap::Round, c)
                .line([x - 6.0 * z, y + 4.0 * z], [x + 6.0 * z, y + 4.0 * z], 1.8 * z, LineCap::Round, c)
                .line([x - 3.0 * z, y + 8.0 * z], [x + 3.0 * z, y + 8.0 * z], 1.6 * z, LineCap::Round, c);
        } else {
            let c = with_alpha(if is_selected { pal.wire_highlight } else { pal.wire_pwr }, alpha);
            let tri = vec![
                [x, y - 8.0 * z],
                [x - 6.0 * z, y],
                [x + 6.0 * z, y],
                [x, y - 8.0 * z],
            ];
            shape = shape.stroke(tri, 1.8 * z, c);
        }
    }

    for sr in &s.standalone_rails {
        let [x, y] = s.world_to_screen(sr.pos.x, sr.pos.y);
        let z = s.zoom;
        let is_sel = s.selected_standalone_rail == Some(sr.id);
        let is_hov = s.hovered_standalone_rail == Some(sr.id);
        let focused = is_net_focused(s, &sr.rail_name);
        let alpha = if spotlight && !focused && !is_hov && !is_sel { 0.45 } else { 1.0 };

        if is_sel || is_hov {
            let pad = 12.0 * z.clamp(0.6, 1.5);
            let halo = rect_points(x - pad, y - pad, pad * 2.0, pad * 2.0);
            let halo_col = if is_sel { pal.wire_highlight } else { pal.wire_sig };
            shape = shape
                .fill(halo.clone(), with_alpha(halo_col, if is_sel { 0.14 } else { 0.08 }))
                .stroke(halo, 1.3, with_alpha(halo_col, 0.8));
        }

        let base_col = if is_sel {
            pal.wire_highlight
        } else if is_hov {
            pal.wire_sig
        } else if sr.is_ground {
            pal.wire_gnd
        } else {
            pal.wire_pwr
        };
        let c = with_alpha(base_col, alpha);
        if sr.is_ground {
            shape = shape
                .line([x - 9.0 * z, y], [x + 9.0 * z, y], 2.0 * z, LineCap::Round, c)
                .line([x - 6.0 * z, y + 4.0 * z], [x + 6.0 * z, y + 4.0 * z], 1.8 * z, LineCap::Round, c)
                .line([x - 3.0 * z, y + 8.0 * z], [x + 3.0 * z, y + 8.0 * z], 1.6 * z, LineCap::Round, c);
        } else {
            let tri = vec![
                [x, y - 8.0 * z],
                [x - 6.0 * z, y],
                [x + 6.0 * z, y],
                [x, y - 8.0 * z],
            ];
            shape = shape.stroke(tri, 1.8 * z, c);
        }
        shape = shape.line([x, y], [x, y], (4.5 * z).max(2.8), LineCap::Round, c);
    }

    // 5. Component symbols & pin stubs
    for sym in &scene.symbols {
        let is_selected = s.selected_part.as_deref() == Some(sym.refdes.as_str());
        let is_hovered = s.hovered_part.as_deref() == Some(sym.refdes.as_str());
        let focused = is_part_focused(s, &sym.refdes);
        let alpha = if spotlight && !focused && !is_hovered { 0.48 } else { 1.0 };
        let stroke_col = with_alpha(
            if is_selected {
                pal.wire_highlight
            } else if is_hovered {
                pal.wire_sig
            } else {
                pal.sym_stroke
            },
            alpha,
        );
        let pin_col = with_alpha(pal.pin_stroke, alpha);
        let stroke_w = if is_selected {
            2.8 * s.zoom
        } else if is_hovered {
            2.4 * s.zoom
        } else {
            2.0 * s.zoom
        };

        for pin in &sym.pins {
            let a = s.world_to_screen(pin.body_pt.x, pin.body_pt.y);
            let b = s.world_to_screen(pin.tip_pt.x, pin.tip_pt.y);
            shape = shape.line(a, b, (1.8 * s.zoom).max(1.0), LineCap::Round, pin_col);
            let is_hovered_pin = s
                .hovered_pin
                .as_ref()
                .is_some_and(|(pr, _)| pr.part == sym.refdes && pr.pin == pin.name);
            if pin.is_no_connect {
                let r = (4.2 * s.zoom).max(3.0);
                let nc_col = with_alpha(pal.wire_pwr, alpha);
                shape = shape
                    .line([b[0] - r, b[1] - r], [b[0] + r, b[1] + r], (1.9 * s.zoom).max(1.4), LineCap::Round, nc_col)
                    .line([b[0] - r, b[1] + r], [b[0] + r, b[1] - r], (1.9 * s.zoom).max(1.4), LineCap::Round, nc_col);
            } else if !pin.connected {
                let active_mode = matches!(
                    s.tool,
                    CanvasTool::Wire | CanvasTool::Label | CanvasTool::Power | CanvasTool::NoConnect
                );
                let ring_col = if is_hovered_pin {
                    pal.wire_highlight
                } else if active_mode {
                    with_alpha(pal.wire_sig, 0.90 * alpha)
                } else {
                    with_alpha(pal.wire_sig, 0.50 * alpha)
                };
                shape = shape.stroke(
                    ring_points(b[0], b[1], (3.4 * s.zoom).max(2.2)),
                    if is_hovered_pin { 2.0 } else { 1.3 },
                    ring_col,
                );
            } else {
                shape = shape.line(b, b, (4.2 * s.zoom).max(2.5), LineCap::Round, pin_col);
            }
        }

        let r = sym.bounds;
        let [x, y] = s.world_to_screen(r.x, r.y);
        let w = r.width as f32 * s.zoom;
        let h = r.height as f32 * s.zoom;
        let cx = x + w / 2.0;
        let cy = y + h / 2.0;
        let z = s.zoom;

        // Subtle selection / hover bounding halo around the component
        if is_selected || is_hovered {
            let pad = 6.0 * z.clamp(0.5, 1.5);
            let halo = rect_points(x - pad, y - pad, w + pad * 2.0, h + pad * 2.0);
            let halo_col = if is_selected { pal.wire_highlight } else { pal.wire_sig };
            shape = shape
                .fill(halo.clone(), with_alpha(halo_col, if is_selected { 0.12 } else { 0.07 }))
                .stroke(halo, 1.3, with_alpha(halo_col, 0.75));
        }

        match sym.kind {
            SymbolKind::Resistor => {
                let (rx, ry, rw, rh) = if sym.orientation == Orientation::Horizontal {
                    (x + 4.0 * z, y + 6.0 * z, w - 8.0 * z, h - 12.0 * z)
                } else {
                    (x + 8.0 * z, y + 4.0 * z, w - 16.0 * z, h - 8.0 * z)
                };
                let pts = rect_points(rx, ry, rw, rh);
                shape = shape
                    .fill(pts.clone(), with_alpha(pal.bg_panel, alpha))
                    .stroke(pts, stroke_w, stroke_col);
            }
            SymbolKind::Capacitor => {
                if sym.orientation == Orientation::Vertical {
                    shape = shape
                        .line([cx, y], [cx, cy - 4.0 * z], stroke_w, LineCap::Butt, stroke_col)
                        .line([x + 4.0 * z, cy - 4.0 * z], [x + w - 4.0 * z, cy - 4.0 * z], stroke_w, LineCap::Round, stroke_col)
                        .line([x + 4.0 * z, cy + 4.0 * z], [x + w - 4.0 * z, cy + 4.0 * z], stroke_w, LineCap::Round, stroke_col)
                        .line([cx, cy + 4.0 * z], [cx, y + h], stroke_w, LineCap::Butt, stroke_col);
                } else {
                    shape = shape
                        .line([x, cy], [cx - 4.0 * z, cy], stroke_w, LineCap::Butt, stroke_col)
                        .line([cx - 4.0 * z, y + 4.0 * z], [cx - 4.0 * z, y + h - 4.0 * z], stroke_w, LineCap::Round, stroke_col)
                        .line([cx + 4.0 * z, y + 4.0 * z], [cx + 4.0 * z, y + h - 4.0 * z], stroke_w, LineCap::Round, stroke_col)
                        .line([cx + 4.0 * z, cy], [x + w, cy], stroke_w, LineCap::Butt, stroke_col);
                }
            }
            SymbolKind::Inductor => {
                let seg = w / 3.0;
                let mut pts = Vec::new();
                for i in 0..3 {
                    let x0 = x + i as f32 * seg;
                    for step_i in 0..=8 {
                        let t = step_i as f32 / 8.0;
                        let angle = std::f32::consts::PI * (1.0 - t);
                        let px = x0 + seg * 0.5 + (seg * 0.5) * angle.cos();
                        let py = cy - (seg * 0.45) * angle.sin();
                        pts.push([px, py]);
                    }
                }
                shape = shape.stroke(pts, stroke_w, stroke_col);
            }
            SymbolKind::Diode | SymbolKind::Led => {
                if sym.orientation == Orientation::Vertical {
                    let tri = vec![
                        [cx - 10.0 * z, y + 10.0 * z],
                        [cx + 10.0 * z, y + 10.0 * z],
                        [cx, y + h - 10.0 * z],
                        [cx - 10.0 * z, y + 10.0 * z],
                    ];
                    shape = shape
                        .fill(tri.clone(), with_alpha(pal.bg_panel, alpha))
                        .stroke(tri, stroke_w, stroke_col)
                        .line([cx - 10.0 * z, y + h - 10.0 * z], [cx + 10.0 * z, y + h - 10.0 * z], stroke_w, LineCap::Round, stroke_col);
                } else {
                    let tri = vec![
                        [x + 12.0 * z, cy - 9.0 * z],
                        [x + 12.0 * z, cy + 9.0 * z],
                        [x + w - 12.0 * z, cy],
                        [x + 12.0 * z, cy - 9.0 * z],
                    ];
                    shape = shape
                        .fill(tri.clone(), with_alpha(pal.bg_panel, alpha))
                        .stroke(tri, stroke_w, stroke_col)
                        .line([x + w - 12.0 * z, cy - 9.0 * z], [x + w - 12.0 * z, cy + 9.0 * z], stroke_w, LineCap::Round, stroke_col);
                }
                if sym.kind == SymbolKind::Led {
                    let led_col = with_alpha(pal.wire_gnd, alpha);
                    shape = shape
                        .line([cx + 11.0 * z, cy - 4.0 * z], [cx + 19.0 * z, cy - 11.0 * z], 1.5 * z, LineCap::Round, led_col)
                        .line([cx + 13.0 * z, cy + 2.0 * z], [cx + 21.0 * z, cy - 5.0 * z], 1.5 * z, LineCap::Round, led_col);
                }
            }
            _ => {
                let pts = rect_points(x, y, w, h);
                let hdr_pts = rect_points(x, y, w, 14.0 * z);
                shape = shape
                    .fill(pts.clone(), with_alpha(pal.bg_panel, alpha))
                    .fill(hdr_pts, with_alpha(pal.bg_ic_header, alpha))
                    .stroke(pts, stroke_w, stroke_col);
            }
        }
    }

    // 6. KiCad Interactive Crosshair & Snap Target Ring (`◎`) for Pin / Rail / Existing Wire
    let snapped_cursor = if matches!(
        s.tool,
        CanvasTool::Wire | CanvasTool::Label | CanvasTool::Power | CanvasTool::Place | CanvasTool::NoConnect
    ) && s.cursor_in_canvas
    {
        if s.tool == CanvasTool::Wire {
            if let Some(target) = &s.hovered_wire_target {
                let pt = target.point();
                Some((s.world_to_screen(pt.x, pt.y), true))
            } else {
                let (wx, wy) = s.screen_to_world(s.cursor_screen[0], s.cursor_screen[1]);
                Some((s.world_to_screen(snap_to_grid(wx), snap_to_grid(wy)), false))
            }
        } else if let Some((_, pt)) = &s.hovered_pin {
            Some((s.world_to_screen(pt.x, pt.y), true))
        } else {
            let (wx, wy) = s.screen_to_world(s.cursor_screen[0], s.cursor_screen[1]);
            Some((s.world_to_screen(snap_to_grid(wx), snap_to_grid(wy)), false))
        }
    } else {
        None
    };

    if let Some(([cx, cy], is_snap)) = snapped_cursor {
        let cross_col = with_alpha(if is_snap { pal.wire_highlight } else { pal.txt_muted }, 0.24);
        shape = shape
            .line([0.0, cy], [viewport_w, cy], 1.0, LineCap::Butt, cross_col)
            .line([cx, 0.0], [cx, viewport_h], 1.0, LineCap::Butt, cross_col);
        if is_snap {
            let ring_col = match &s.hovered_wire_target {
                Some(WireTarget::Rail(..)) if s.tool == CanvasTool::Wire => pal.wire_pwr,
                Some(WireTarget::Net(..)) if s.tool == CanvasTool::Wire => pal.wire_sig,
                _ => pal.wire_highlight,
            };
            shape = shape
                .stroke(ring_points(cx, cy, 8.5), 2.2, ring_col)
                .line([cx, cy], [cx, cy], 5.0, LineCap::Round, ring_col);
        } else {
            shape = shape.line([cx, cy], [cx, cy], 4.5, LineCap::Round, with_alpha(pal.wire_sig, 0.85));
        }
    }

    // 7. Live KiCad Multi-Segment Orthogonal Rubber-Band Wire Preview (`W` mode)
    if s.tool == CanvasTool::Wire {
        if let Some(start_target) = &s.wire_start {
            let start_pt = start_target.point();
            let [sx, sy] = s.world_to_screen(start_pt.x, start_pt.y);
            let [ex, ey] = if let Some((pt, _)) = snapped_cursor {
                pt
            } else {
                s.cursor_screen
            };
            let mut poly: Vec<[f32; 2]> = Vec::with_capacity(s.wire_waypoints.len() + 3);
            poly.push([sx, sy]);
            for wp in &s.wire_waypoints {
                poly.push(s.world_to_screen(wp.x, wp.y));
            }
            let [lx, ly] = *poly.last().unwrap_or(&[sx, sy]);
            let elbow = if s.wire_hv_first { [ex, ly] } else { [lx, ey] };
            poly.push(elbow);
            poly.push([ex, ey]);

            shape = shape
                .stroke(ring_points(sx, sy, 7.5), 2.2, pal.wire_gnd)
                .stroke(poly.clone(), 6.0, with_alpha(pal.wire_highlight, 0.22))
                .stroke(poly, 2.4, pal.wire_highlight)
                .line([ex, ey], [ex, ey], 6.0, LineCap::Round, pal.wire_highlight);

            for wp in &s.wire_waypoints {
                let p = s.world_to_screen(wp.x, wp.y);
                shape = shape.line(p, p, 5.0, LineCap::Round, pal.wire_highlight);
            }
        }
    }

    // 8. Live Ghost Component Preview in Place (`A`) mode snapped to grid
    if s.tool == CanvasTool::Place && s.cursor_in_canvas {
        if let Some(([cx, cy], _)) = snapped_cursor {
            let z = s.zoom;
            let (gw, gh) = match s.new_part_type {
                "ic" => (110.0 * z, 96.0 * z),
                "conn" => (86.0 * z, 84.0 * z),
                "cap" => (32.0 * z, 48.0 * z),
                _ => (60.0 * z, 28.0 * z),
            };
            let ghost = rect_points(cx - gw * 0.5, cy - gh * 0.5, gw, gh);
            shape = shape
                .fill(ghost.clone(), with_alpha(pal.wire_gnd, 0.14))
                .stroke(ghost, 1.8, with_alpha(pal.wire_gnd, 0.90))
                .line([cx - 6.0, cy], [cx + 6.0, cy], 1.2, LineCap::Round, with_alpha(pal.wire_gnd, 0.7))
                .line([cx, cy - 6.0], [cx, cy + 6.0], 1.2, LineCap::Round, with_alpha(pal.wire_gnd, 0.7));
        }
    }

    // 9. Live Ghost Power/GND Rail Preview in Power (`P`) mode when not snapped to a pin
    if s.tool == CanvasTool::Power && s.cursor_in_canvas && s.hovered_pin.is_none() {
        if let Some(([cx, cy], _)) = snapped_cursor {
            let z = s.zoom;
            let is_gnd = s
                .doc
                .as_ref()
                .and_then(|d| d.rails.get(s.active_power_rail.trim()))
                .map(|r| r.reference)
                .unwrap_or_else(|| editor::is_ground_rail_name(s.active_power_rail.trim()));
            let c = with_alpha(if is_gnd { pal.wire_gnd } else { pal.wire_pwr }, 0.72);
            if is_gnd {
                shape = shape
                    .line([cx - 9.0 * z, cy], [cx + 9.0 * z, cy], 2.0 * z, LineCap::Round, c)
                    .line([cx - 6.0 * z, cy + 4.0 * z], [cx + 6.0 * z, cy + 4.0 * z], 1.8 * z, LineCap::Round, c)
                    .line([cx - 3.0 * z, cy + 8.0 * z], [cx + 3.0 * z, cy + 8.0 * z], 1.6 * z, LineCap::Round, c);
            } else {
                let tri = vec![
                    [cx, cy - 8.0 * z],
                    [cx - 6.0 * z, cy],
                    [cx + 6.0 * z, cy],
                    [cx, cy - 8.0 * z],
                ];
                shape = shape.stroke(tri, 1.8 * z, c);
            }
            shape = shape.line([cx, cy], [cx, cy], (4.5 * z).max(2.8), LineCap::Round, c);
        }
    }

    shape
}

fn in_viewport(x: f32, y: f32, vp_w: f32, vp_h: f32) -> bool {
    (-140.0..=vp_w + 140.0).contains(&x) && (-60.0..=vp_h + 60.0).contains(&y)
}

/// Screen-space 2D collision-avoidance placer ensuring text labels never overlap
/// component bodies or each other.
struct LabelPlacer {
    bodies: Vec<[f32; 4]>,
    labels: Vec<[f32; 4]>,
}

impl LabelPlacer {
    fn new() -> Self {
        Self {
            bodies: Vec::new(),
            labels: Vec::new(),
        }
    }

    fn rects_overlap(a: [f32; 4], b: [f32; 4], pad: f32) -> bool {
        a[0] - pad < b[0] + b[2]
            && a[0] + a[2] + pad > b[0]
            && a[1] - pad < b[1] + b[3]
            && a[1] + a[3] + pad > b[1]
    }

    fn reserve_body(&mut self, x: f32, y: f32, w: f32, h: f32) {
        self.bodies.push([x, y, w.max(1.0), h.max(1.0)]);
    }

    fn try_place(
        &mut self,
        candidates: &[(f32, f32)],
        w: f32,
        h: f32,
        avoid_bodies: bool,
    ) -> Option<(f32, f32)> {
        for &(cx, cy) in candidates {
            let rect = [cx, cy, w, h];
            let hits_label = self.labels.iter().any(|&l| Self::rects_overlap(rect, l, 2.0));
            if hits_label {
                continue;
            }
            if avoid_bodies && self.bodies.iter().any(|&b| Self::rects_overlap(rect, b, 2.0)) {
                continue;
            }
            self.labels.push(rect);
            return Some((cx, cy));
        }
        None
    }
}

fn estimate_text_size(s: &str, font_size: f32) -> (f32, f32) {
    let chars = s.chars().count().max(1) as f32;
    (chars * font_size * 0.62 + 6.0, font_size * 1.25 + 2.0)
}

fn truncate_label(s: &str, max_chars: usize) -> String {
    if max_chars < 3 {
        return String::new();
    }
    let count = s.chars().count();
    if count <= max_chars {
        s.to_string()
    } else {
        let mut out: String = s.chars().take(max_chars - 1).collect();
        out.push('…');
        out
    }
}

fn symbol_text_overlays(
    s: &StudioState,
    sym: &PlacedSymbol,
    vp_w: f32,
    vp_h: f32,
    placer: &mut LabelPlacer,
    out: &mut Vec<El>,
) {
    let pal = palette(s);
    let r = sym.bounds;
    let [x, y] = s.world_to_screen(r.x, r.y);
    if !in_viewport(x, y, vp_w, vp_h) {
        return;
    }
    let w = r.width as f32 * s.zoom;
    let h = r.height as f32 * s.zoom;
    let z = s.zoom;

    let spotlight = is_spotlight_active(s);
    let focused = is_part_focused(s, &sym.refdes);
    let is_hovered = s.hovered_part.as_deref() == Some(sym.refdes.as_str());
    let is_selected = s.selected_part.as_deref() == Some(sym.refdes.as_str());
    let alpha = if spotlight && !focused && !is_hovered { 0.48 } else { 1.0 };

    if z < 0.20 && !matches!(sym.kind, SymbolKind::IcBox | SymbolKind::Connector) && !is_selected && !(spotlight && focused) {
        return;
    }

    // 1. Refdes label (collision-free against all bodies & other labels)
    let display_ref = sym.display_refdes();
    let ref_fs = (11.5 * z).clamp(8.0, 20.0);
    let (rw, rh) = estimate_text_size(display_ref, ref_fs);
    let ref_candidates: [(f32, f32); 4] = if sym.orientation == Orientation::Vertical {
        [
            (x + w + 6.0 * z, y + h * 0.5 - rh - 1.0),
            (x - rw - 6.0 * z, y + h * 0.5 - rh - 1.0),
            (x + (w - rw) * 0.5, y - rh - 4.0),
            (x + (w - rw) * 0.5, y + h + 4.0),
        ]
    } else if matches!(sym.kind, SymbolKind::IcBox | SymbolKind::Connector) {
        [
            (x + 2.0, y - rh - 4.0),
            (x + 2.0, y + h + 4.0),
            (x + (w - rw) * 0.5, y - rh - 16.0),
            (x + w + 6.0, y),
        ]
    } else {
        [
            (x + 2.0, y - rh - 4.0),
            (x + 2.0, y + h + 4.0),
            (x + w + 6.0, y + (h - rh) * 0.5),
            (x - rw - 6.0, y + (h - rh) * 0.5),
        ]
    };

    let ref_pos = placer.try_place(&ref_candidates, rw, rh, true);
    if let Some((rx, ry)) = ref_pos {
        out.push(
            el().absolute(rx, ry)
                .px(2.5)
                .py(0.5)
                .radius(3.0)
                .fill(with_alpha(pal.bg_app, if spotlight && !focused { 0.35 } else { 0.80 }))
                .child(
                    text(display_ref.to_string())
                        .font(mono_bold(ref_fs))
                        .color(with_alpha(if is_selected { pal.wire_highlight } else { pal.txt_primary }, alpha)),
                ),
        );
    }

    // 2. Value label (truncated & collision-free) or IC header role
    if z >= 0.38 || is_selected || (spotlight && focused) {
        if let Some(val) = &sym.value {
            let val_fs = (9.5 * z).clamp(7.5, 16.0);
            let max_c = if is_selected { 24 } else { 16 };
            let val_txt = truncate_label(val, max_c);
            let (vw, vh) = estimate_text_size(&val_txt, val_fs);
            let val_candidates: [(f32, f32); 4] = if let Some((rx, ry)) = ref_pos {
                if sym.orientation == Orientation::Vertical {
                    [
                        (rx, ry + rh + 1.0),
                        (x + w + 6.0 * z, y + h * 0.5 + 2.0),
                        (x - vw - 6.0 * z, y + h * 0.5 + 2.0),
                        (x + (w - vw) * 0.5, y + h + 4.0),
                    ]
                } else if matches!(sym.kind, SymbolKind::IcBox | SymbolKind::Connector) {
                    [
                        (rx + rw + 6.0, ry + (rh - vh) * 0.5),
                        (x + 2.0, y + h + 4.0),
                        (rx, ry - vh - 2.0),
                        (x + w + 6.0, y + rh + 4.0),
                    ]
                } else {
                    [
                        (x + 2.0, y + h + 4.0),
                        (rx, ry - vh - 2.0),
                        (rx + rw + 6.0, ry),
                        (x + w + 6.0, y + h * 0.5),
                    ]
                }
            } else {
                [
                    (x + 2.0, y + h + 4.0),
                    (x + w + 6.0, y + h * 0.5),
                    (x + 2.0, y - vh - 4.0),
                    (x - vw - 6.0, y + h * 0.5),
                ]
            };
            if let Some((vx, vy)) = placer.try_place(&val_candidates, vw, vh, true) {
                out.push(
                    el().absolute(vx, vy)
                        .px(2.5)
                        .py(0.5)
                        .radius(3.0)
                        .fill(with_alpha(pal.bg_app, if spotlight && !focused { 0.35 } else { 0.78 }))
                        .child(text(val_txt).font(mono(val_fs)).color(with_alpha(pal.txt_muted, alpha))),
                );
            }
        } else if sym.unit_title.is_none() {
            if let Some(role) = &sym.role {
                if matches!(sym.kind, SymbolKind::IcBox | SymbolKind::Connector) && w >= 54.0 {
                    let role_fs = (8.8 * z).clamp(7.0, 13.0);
                    let max_chars = (((w - 10.0 * z) / (role_fs * 0.62)).floor() as usize).clamp(3, 28);
                    let role_txt = truncate_label(role, max_chars);
                    let (rw_r, rh_r) = estimate_text_size(&role_txt, role_fs);
                    if let Some((hx, hy)) = placer.try_place(&[(x + 5.0 * z, y + 1.5 * z)], rw_r, rh_r, false) {
                        out.push(
                            el().absolute(hx, hy)
                                .child(text(role_txt).font(mono(role_fs)).color(with_alpha(pal.wire_sig, alpha))),
                        );
                    }
                }
            }
        }
        if let Some(title) = &sym.unit_title {
            if matches!(sym.kind, SymbolKind::IcBox | SymbolKind::Connector) {
                if !sym.pins.iter().any(|p| p.side == PinSide::Top)
                    && w >= 54.0
                    && (z >= 0.38 || is_selected || (spotlight && focused))
                {
                    let title_fs = (8.8 * z).clamp(7.0, 13.0);
                    let max_chars = (((w - 10.0 * z) / (title_fs * 0.62)).floor() as usize).clamp(3, 28);
                    let title_txt = truncate_label(title, max_chars);
                    let (tw, th) = estimate_text_size(&title_txt, title_fs);
                    if let Some((hx, hy)) = placer.try_place(&[(x + 5.0 * z, y + 1.5 * z)], tw, th, false) {
                        out.push(
                            el().absolute(hx, hy)
                                .child(text(title_txt).font(mono(title_fs)).color(with_alpha(pal.wire_sig, alpha))),
                        );
                    }
                } else if sym.pins.iter().any(|p| p.side == PinSide::Top) {
                    let title_fs = (8.8 * z).clamp(7.0, 13.0);
                    let title_txt = truncate_label(title, 28);
                    let (tw, th) = estimate_text_size(&title_txt, title_fs);
                    let title_candidates: [(f32, f32); 4] = [
                        (x + 2.0, y - th - 4.0),
                        (x + 2.0, y + h + 4.0),
                        (x + (w - tw) * 0.5, y - th - 16.0),
                        (x + w + 6.0, y),
                    ];
                    if let Some((tx, ty)) = placer.try_place(&title_candidates, tw, th, true) {
                        out.push(
                            el().absolute(tx, ty)
                                .child(text(title_txt).font(mono(title_fs)).color(with_alpha(pal.txt_muted, alpha))),
                        );
                    }
                }
            }
        }
    }

    // 3. Pin names inside IC / Connector bodies (clamped & collision-free with each other)
    if matches!(sym.kind, SymbolKind::IcBox | SymbolKind::Connector) && s.zoom >= 0.55 {
        let pin_fs = (8.8 * z).clamp(7.0, 14.0);
        let max_lr_chars = (((w * 0.43) / (pin_fs * 0.62)).floor() as usize).clamp(3, 18);
        for pin in &sym.pins {
            let [px, py] = s.world_to_screen(pin.body_pt.x, pin.body_pt.y);
            if !in_viewport(px, py, vp_w, vp_h) {
                continue;
            }
            let pname = match pin.side {
                PinSide::Left | PinSide::Right => truncate_label(&pin.name, max_lr_chars),
                PinSide::Top | PinSide::Bottom => truncate_label(&pin.name, 10),
            };
            let (pw, ph) = estimate_text_size(&pname, pin_fs);
            let (tx, ty) = match pin.side {
                PinSide::Left => (px + 4.0 * z, py - ph * 0.5),
                PinSide::Right => (px - pw + 2.0 - 4.0 * z, py - ph * 0.5),
                PinSide::Top => (px - (pw - 6.0) * 0.5, py + 15.0 * z),
                PinSide::Bottom => (px - (pw - 6.0) * 0.5, py - ph - 3.0 * z),
            };
            if let Some((fx, fy)) = placer.try_place(&[(tx, ty)], pw - 4.0, ph - 1.0, false) {
                out.push(
                    el().absolute(fx, fy)
                        .child(text(pname).font(mono(pin_fs)).color(with_alpha(pal.txt_pin, alpha))),
                );
            }
            if let Some(num) = &pin.number {
                if num != &pin.name {
                    let num_fs = (7.5 * z).clamp(6.5, 11.0);
                    let (nw, nh) = estimate_text_size(num, num_fs);
                    let (nx, ny) = match pin.side {
                        PinSide::Left => (px - nw - 1.0 * z, py - nh - 1.0 * z),
                        PinSide::Right => (px + 1.0 * z, py - nh - 1.0 * z),
                        PinSide::Top => (px + 3.0 * z, py - nh - 2.0 * z),
                        PinSide::Bottom => (px + 3.0 * z, py + 2.0 * z),
                    };
                    if let Some((bx, by)) = placer.try_place(&[(nx, ny)], nw - 2.0, nh - 1.0, false) {
                        out.push(
                            el().absolute(bx, by)
                                .child(text(num.clone()).font(mono(num_fs)).color(with_alpha(pal.txt_muted, alpha))),
                        );
                    }
                }
            }
        }
    }
}

fn input_field<F>(
    key: &'static str,
    label: &'static str,
    edit: &TextEdit,
    pal: Palette,
    accessor: F,
) -> El
where
    F: for<'a> Fn(&'a mut StudioState) -> &'a mut TextEdit + 'static,
{
    input_field_submit(key, label, edit, pal, accessor, None)
}

fn input_field_submit<F>(
    key: &'static str,
    label: &'static str,
    edit: &TextEdit,
    pal: Palette,
    accessor: F,
    on_enter: Option<fn(&mut StudioState)>,
) -> El
where
    F: for<'a> Fn(&'a mut StudioState) -> &'a mut TextEdit + 'static,
{
    let mut field = text_input(edit, mono(11.0))
        .key(key)
        .single_line()
        .w_full()
        .h(26.0)
        .px(8.0)
        .align_y(Align::Center)
        .radius(5.0)
        .fill(pal.bg_input)
        .border(1.0, pal.border)
        .color(pal.txt_primary)
        .on_focus_change(|st: &mut StudioState, focused, _| {
            st.input_focused = focused;
        })
        .on_edit(edit_access(accessor));

    if let Some(submit_fn) = on_enter {
        field = field.on_submit(move |st: &mut StudioState, _| {
            submit_fn(st);
        });
    }

    col()
        .w_full()
        .gap(3.0)
        .child(text(label).font(mono(9.5)).color(pal.txt_muted))
        .child(field)
}

fn action_btn(
    key: &'static str,
    label: &'static str,
    bg: Color,
    fg: Color,
    on_click: fn(&mut StudioState),
) -> El {
    el().key(key)
        .role("button")
        .grow(1.0)
        .h(28.0)
        .center()
        .radius(6.0)
        .fill(bg)
        .cursor(Cursor::Pointer)
        .on_press(on_click)
        .child(text(label).font(mono_bold(10.5)).color(fg))
}

fn toolbar_button(
    key: &'static str,
    label: &'static str,
    pal: Palette,
    on_click: fn(&mut StudioState),
) -> El {
    el().key(key)
        .role("button")
        .px(9.0)
        .h(28.0)
        .center()
        .radius(6.0)
        .fill(pal.bg_card)
        .border(1.0, pal.border)
        .hover(pal.bg_card_active)
        .cursor(Cursor::Pointer)
        .on_press(on_click)
        .child(text(label).font(mono(11.0)).color(pal.txt_primary))
}

fn rail_button(
    key: &'static str,
    label: &'static str,
    hint: &'static str,
    active: bool,
    pal: Palette,
    on_click: fn(&mut StudioState),
) -> El {
    let mut inner = col()
        .items_center()
        .center()
        .gap(1.0)
        .child(
            text(label)
                .font(mono_bold(9.0))
                .color(if active { pal.wire_highlight } else { pal.txt_primary }),
        );
    if !hint.is_empty() {
        inner = inner.child(
            text(hint)
                .font(mono(7.5))
                .color(if active { pal.wire_highlight } else { pal.txt_muted }),
        );
    }
    el().key(key)
        .role("button")
        .w(50.0)
        .h(if hint.is_empty() { 24.0 } else { 30.0 })
        .center()
        .radius(6.0)
        .fill(if active { pal.bg_card_active } else { pal.bg_card })
        .border(1.0, if active { pal.wire_highlight } else { pal.border })
        .hover(pal.bg_card_active)
        .cursor(Cursor::Pointer)
        .on_press(on_click)
        .child(inner)
}

fn rail_divider(pal: Palette, label: &'static str) -> El {
    col()
        .w_full()
        .items_center()
        .gap(1.0)
        .py(1.0)
        .child(el().w(38.0).h(1.0).fill(pal.border))
        .child(text(label).font(mono_bold(7.0)).color(pal.txt_muted))
}

fn tool_rail(s: &StudioState) -> El {
    let pal = palette(s);
    col()
        .key("tool-rail")
        .w(64.0)
        .h_full()
        .py(6.0)
        .items_center()
        .gap(3.0)
        .fill(pal.bg_panel)
        .border(1.0, pal.border)
        .child(text("DRAW").font(mono_bold(7.0)).color(pal.txt_muted))
        .child(rail_button("rail-sel", "SEL", "Esc", s.tool == CanvasTool::Select, pal, |st| {
            st.set_tool(CanvasTool::Select);
        }))
        .child(rail_button("rail-mov", "MOV", "M", s.tool == CanvasTool::Move, pal, |st| {
            st.set_tool(CanvasTool::Move);
        }))
        .child(rail_button("rail-wire", "WIRE", "W", s.tool == CanvasTool::Wire, pal, |st| {
            st.set_tool(CanvasTool::Wire);
        }))
        .child(rail_button("rail-lbl", "LBL", "L", s.tool == CanvasTool::Label, pal, |st| {
            st.set_tool(CanvasTool::Label);
        }))
        .child(rail_button("rail-pwr", "PWR", "P", s.tool == CanvasTool::Power, pal, |st| {
            st.set_tool(CanvasTool::Power);
        }))
        .child(rail_button("rail-add", "ADD", "A", s.tool == CanvasTool::Place, pal, |st| {
            st.set_tool(CanvasTool::Place);
        }))
        .child(rail_button("rail-nc", "NC", "X", s.tool == CanvasTool::NoConnect, pal, |st| {
            st.set_tool(CanvasTool::NoConnect);
        }))
        .child(rail_divider(pal, "EDIT"))
        .child(rail_button("rail-rot", "ROT", "R", false, pal, |st| {
            st.rotate_selected_part();
        }))
        .child(rail_button("rail-del", "DEL", "Del", false, pal, |st| {
            st.delete_selected();
        }))
        .child(rail_divider(pal, "VIEW"))
        .child(rail_button("rail-fit", "FIT", "F", false, pal, |st| {
            st.fit_to_viewport();
        }))
        .child(rail_button("rail-grid", "GRID", "G", s.show_grid, pal, |st| {
            st.show_grid = !st.show_grid;
        }))
        .child(rail_button("rail-theme", if s.dark_mode { "DARK" } else { "LITE" }, "", !s.dark_mode, pal, |st| {
            st.dark_mode = !st.dark_mode;
        }))
        .child(rail_divider(pal, "OUT"))
        .child(rail_button("rail-svg", "SVG", "", false, pal, |st| {
            st.export_svg_beside_file();
        }))
        .child(rail_button("rail-kicad", "KICAD", "", false, pal, |st| {
            st.export_kicad_beside_file();
        }))
        .child(el().grow(1.0))
        .child(rail_button("rail-auto", "LAYOUT", "^L", !s.overrides.is_empty(), pal, |st| {
            st.refresh_layout();
        }))
}

/// KiCad-style context-sensitive tool bar above the canvas for Wire / Label / Power / Place modes.
fn tool_quick_bar(s: &StudioState) -> Option<El> {
    let pal = palette(s);
    match s.tool {
        CanvasTool::Wire => {
            let msg = match &s.wire_start {
                Some(start) => format!(
                    "WIRE: {} → Click Pin / Wire / Rail · Empty = corner · [Space] flip · [Bksp] undo corner",
                    start.display_label()
                ),
                None => "WIRE [W]: Click any Pin, Wire (T-junction), or Power/GND symbol to start".to_string(),
            };
            Some(
                row()
                    .key("tool-qbar")
                    .w_full()
                    .h(36.0)
                    .px(12.0)
                    .items_center()
                    .gap(8.0)
                    .fill(pal.bg_card)
                    .border(1.0, pal.wire_highlight)
                    .child(text(msg).font(mono_bold(10.5)).color(pal.wire_highlight).grow(1.0))
                    .child(toolbar_button(
                        "qbar-flip-wire",
                        if s.wire_hv_first { "Corner: H→V [Space]" } else { "Corner: V→H [Space]" },
                        pal,
                        |st| st.toggle_wire_posture(),
                    ))
                    .child(toolbar_button("qbar-cancel-wire", "Cancel [Esc]", pal, |st| {
                        st.cancel_wire();
                    })),
            )
        }
        CanvasTool::Label => {
            let preset = |key: &'static str, name: &'static str| {
                el().key(key)
                    .role("button")
                    .px(7.0)
                    .h(24.0)
                    .center()
                    .radius(4.0)
                    .fill(pal.bg_panel)
                    .border(1.0, pal.border)
                    .cursor(Cursor::Pointer)
                    .on_press(move |st: &mut StudioState| {
                        st.active_label_edit = TextEdit::new(name);
                    })
                    .child(text(name).font(mono(10.0)).color(pal.wire_sig))
            };
            Some(
                row()
                    .key("tool-qbar")
                    .w_full()
                    .h(38.0)
                    .px(12.0)
                    .items_center()
                    .gap(8.0)
                    .fill(pal.bg_card)
                    .border(1.0, pal.wire_sig)
                    .child(text("LABEL [L]:").font(mono_bold(11.0)).color(pal.wire_sig))
                    .child(
                        text_input(&s.active_label_edit, mono(11.0))
                            .key("qbar-label-input")
                            .single_line()
                            .w(140.0)
                            .h(26.0)
                            .px(8.0)
                            .align_y(Align::Center)
                            .radius(5.0)
                            .fill(pal.bg_input)
                            .border(1.0, pal.border)
                            .color(pal.txt_primary)
                            .on_focus_change(|st: &mut StudioState, focused, _| {
                                st.input_focused = focused;
                            })
                            .on_edit(edit_access(|st: &mut StudioState| &mut st.active_label_edit)),
                    )
                    .child(preset("pre-clk", "CLK"))
                    .child(preset("pre-tx", "UART_TX"))
                    .child(preset("pre-rx", "UART_RX"))
                    .child(preset("pre-sda", "I2C_SDA"))
                    .child(preset("pre-scl", "I2C_SCL"))
                    .child(text("Click any Pin or Wire to apply").font(mono(10.0)).color(pal.txt_muted)),
            )
        }
        CanvasTool::Power => {
            let mut bar = row()
                .key("tool-qbar")
                .w_full()
                .h(38.0)
                .px(12.0)
                .items_center()
                .gap(6.0)
                .fill(pal.bg_card)
                .border(1.0, pal.wire_pwr)
                .child(text("POWER [P]:").font(mono_bold(11.0)).color(pal.wire_pwr));

            let mut rail_choices: Vec<String> = vec![
                "GND".to_string(),
                "VCC_3V3".to_string(),
                "VCC_5V".to_string(),
                "VIN_12V".to_string(),
            ];
            if let Some(doc) = &s.doc {
                for r in doc.rails.keys() {
                    if !rail_choices.contains(r) {
                        rail_choices.push(r.clone());
                    }
                }
            }
            for (i, rname) in rail_choices.into_iter().take(7).enumerate() {
                let active = s.active_power_rail == rname;
                let r_clone = rname.clone();
                bar = bar.child(
                    el().key(format!("qbar-pwr-{i}"))
                        .role("button")
                        .px(8.0)
                        .h(24.0)
                        .center()
                        .radius(4.0)
                        .fill(if active { pal.bg_card_active } else { pal.bg_panel })
                        .border(1.0, if active { pal.wire_highlight } else { pal.border })
                        .cursor(Cursor::Pointer)
                        .on_press(move |st: &mut StudioState| {
                            st.active_power_rail = r_clone.clone();
                        })
                        .child(text(rname).font(mono_bold(10.0)).color(if active { pal.wire_highlight } else { pal.txt_primary })),
                );
            }
            Some(bar.child(text("Click Pin to attach · Click empty canvas to drop standalone").font(mono(10.0)).color(pal.txt_muted)))
        }
        CanvasTool::Place => {
            let tpill = |key: &'static str, lbl: &'static str, kind: &'static str| {
                let active = s.new_part_type == kind;
                el().key(key)
                    .role("button")
                    .px(8.0)
                    .h(24.0)
                    .center()
                    .radius(4.0)
                    .fill(if active { pal.bg_card_active } else { pal.bg_panel })
                    .border(1.0, if active { pal.wire_gnd } else { pal.border })
                    .cursor(Cursor::Pointer)
                    .on_press(move |st: &mut StudioState| {
                        st.new_part_type = kind;
                        st.suggest_next_refdes();
                    })
                    .child(text(lbl).font(mono_bold(10.0)).color(if active { pal.wire_gnd } else { pal.txt_primary }))
            };
            Some(
                row()
                    .key("tool-qbar")
                    .w_full()
                    .h(38.0)
                    .px(12.0)
                    .items_center()
                    .gap(6.0)
                    .fill(pal.bg_card)
                    .border(1.0, pal.wire_gnd)
                    .child(text("PLACE [A]:").font(mono_bold(11.0)).color(pal.wire_gnd))
                    .child(tpill("qp-res", "RES", "res"))
                    .child(tpill("qp-cap", "CAP", "cap"))
                    .child(tpill("qp-ind", "IND", "ind"))
                    .child(tpill("qp-diode", "DIODE", "diode"))
                    .child(tpill("qp-led", "LED", "led"))
                    .child(tpill("qp-ic", "IC", "ic"))
                    .child(tpill("qp-conn", "CONN", "conn"))
                    .child(text("Ref:").font(mono(9.5)).color(pal.txt_muted))
                    .child(
                        text_input(&s.new_part_ref, mono(10.5))
                            .key("qbar-place-ref")
                            .single_line()
                            .w(56.0)
                            .h(24.0)
                            .px(6.0)
                            .align_y(Align::Center)
                            .radius(4.0)
                            .fill(pal.bg_input)
                            .border(1.0, pal.border)
                            .color(pal.txt_primary)
                            .on_focus_change(|st: &mut StudioState, focused, _| {
                                st.input_focused = focused;
                            })
                            .on_edit(edit_access(|st: &mut StudioState| &mut st.new_part_ref)),
                    )
                    .child(text("Val:").font(mono(9.5)).color(pal.txt_muted))
                    .child(
                        text_input(&s.new_part_val, mono(10.5))
                            .key("qbar-place-val")
                            .single_line()
                            .w(78.0)
                            .h(24.0)
                            .px(6.0)
                            .align_y(Align::Center)
                            .radius(4.0)
                            .fill(pal.bg_input)
                            .border(1.0, pal.border)
                            .color(pal.txt_primary)
                            .on_focus_change(|st: &mut StudioState, focused, _| {
                                st.input_focused = focused;
                            })
                            .on_edit(edit_access(|st: &mut StudioState| &mut st.new_part_val)),
                    )
                    .child(text("Click canvas to drop · Right-click cancels").font(mono(9.5)).color(pal.txt_muted)),
            )
        }
        _ => None,
    }
}

fn property_card(s: &StudioState) -> El {
    let pal = palette(s);
    let card = col()
        .key("property-card")
        .w_full()
        .padding(10.0)
        .gap(6.0)
        .radius(8.0)
        .fill(pal.bg_card)
        .border(1.0, pal.border);

    if let Some(rail_id) = s.selected_standalone_rail {
        if let Some(sr) = s.standalone_rails.iter().find(|r| r.id == rail_id) {
            let inner = col()
                .key("prop-standalone-rail")
                .w_full()
                .gap(6.0)
                .child(
                    row()
                        .w_full()
                        .items_center()
                        .gap(6.0)
                        .child(
                            text(format!("STANDALONE RAIL: {}", sr.rail_name))
                                .font(mono_bold(10.5))
                                .color(pal.wire_highlight)
                                .grow(1.0),
                        )
                        .child(
                            el().key("btn-clear-sel-rail")
                                .role("button")
                                .px(6.0)
                                .h(20.0)
                                .center()
                                .radius(4.0)
                                .fill(pal.bg_panel)
                                .border(1.0, pal.border)
                                .cursor(Cursor::Pointer)
                                .on_press(|st: &mut StudioState| {
                                    st.selected_standalone_rail = None;
                                })
                                .child(text("×").font(mono_bold(10.0)).color(pal.txt_muted)),
                        ),
                )
                .child(
                    text(format!("Pos: ({:.0}, {:.0}) · {}", sr.pos.x, sr.pos.y, if sr.is_ground { "GND" } else { "PWR" }))
                        .font(mono(10.0))
                        .color(pal.txt_muted),
                )
                .child(
                    text("Use [W] Wire to connect any pin")
                        .font(mono(9.5))
                        .color(pal.txt_muted)
                        .wrap(),
                )
                .child(
                    row()
                        .w_full()
                        .gap(5.0)
                        .child(action_btn("btn-dup-rail", "Dup", pal.bg_card_active, pal.txt_primary, |st| {
                            st.duplicate_selected();
                        }))
                        .child(action_btn("btn-del-rail", "Del", pal.badge_fail, Color::WHITE, |st| {
                            st.delete_selected();
                        })),
                );
            return card.child(inner);
        }
    }

    if let Some(net_name) = &s.selected_net {
        if let Some(net) = s.netlist.as_ref().and_then(|nl| nl.nets.get(net_name)) {
            let max_show = 16usize;
            let mut pins_str: String = net
                .pins
                .iter()
                .take(max_show)
                .map(|p| p.to_string())
                .collect::<Vec<_>>()
                .join(", ");
            if net.pins.len() > max_show {
                pins_str.push_str(&format!(" … (+{} more)", net.pins.len() - max_show));
            }
            let net_for_focus = net_name.clone();
            let mut inner = col()
                .key("prop-net")
                .w_full()
                .gap(6.0)
                .child(
                    row()
                        .w_full()
                        .items_center()
                        .gap(6.0)
                        .child(text("SELECTED NET").font(mono_bold(10.0)).color(pal.wire_highlight).grow(1.0))
                        .child(
                            el().key("btn-clear-sel-net")
                                .role("button")
                                .px(6.0)
                                .h(20.0)
                                .center()
                                .radius(4.0)
                                .fill(pal.bg_panel)
                                .border(1.0, pal.border)
                                .cursor(Cursor::Pointer)
                                .on_press(|st: &mut StudioState| {
                                    st.selected_net = None;
                                })
                                .child(text("Clear").font(mono(9.0)).color(pal.txt_muted)),
                        ),
                )
                .child(text(net_name.clone()).font(mono_bold(13.0)).color(pal.txt_primary).wrap())
                .child(text(format!("Pins ({}): {pins_str}", net.pins.len())).font(mono(10.0)).color(pal.txt_muted).wrap());
            if !net.attrs.is_empty() {
                let attrs_str = net
                    .attrs
                    .iter()
                    .map(|(k, v)| format!("{k}: {v}"))
                    .collect::<Vec<_>>()
                    .join(" · ");
                inner = inner.child(text(attrs_str).font(mono(10.0)).color(pal.wire_hs).wrap());
            }
            inner = inner.child(
                row()
                    .w_full()
                    .gap(5.0)
                    .child(
                        el().key("btn-focus-net")
                            .role("button")
                            .grow(1.0)
                            .h(28.0)
                            .center()
                            .radius(6.0)
                            .fill(pal.bg_card_active)
                            .cursor(Cursor::Pointer)
                            .on_press(move |st: &mut StudioState| {
                                st.center_on_net(&net_for_focus);
                            })
                            .child(text("Focus").font(mono_bold(10.5)).color(pal.txt_primary)),
                    )
                    .child(action_btn("btn-del-net", "Delete Net", pal.badge_fail, Color::WHITE, |st| {
                        st.delete_selected();
                    })),
            );
            if net.is_rail {
                inner = inner.child(
                    row()
                        .w_full()
                        .gap(5.0)
                        .child(action_btn("btn-dup-net", "Dup", pal.bg_card_active, pal.txt_primary, |st| {
                            st.duplicate_selected();
                        })),
                );
            }
            return card.child(inner);
        }
    }

    if let Some(part_name) = &s.selected_part {
        if let Some(part) = s.doc.as_ref().and_then(|d| d.parts.get(part_name)) {
            let uid_short = part
                .uid
                .as_deref()
                .map(|u| format!("UID: {}…", &u[..u.len().min(10)]))
                .unwrap_or_else(|| "UID: auto".to_string());
            let inner = col()
                .key("prop-part")
                .w_full()
                .gap(6.0)
                .child(
                    row()
                        .w_full()
                        .items_center()
                        .gap(6.0)
                        .child(text(format!("EDIT: {part_name}")).font(mono_bold(10.5)).color(pal.wire_highlight).grow(1.0))
                        .child(text(uid_short).font(mono(8.5)).color(pal.txt_muted))
                        .child(
                            el().key("btn-clear-sel-part")
                                .role("button")
                                .px(6.0)
                                .h(20.0)
                                .center()
                                .radius(4.0)
                                .fill(pal.bg_panel)
                                .border(1.0, pal.border)
                                .cursor(Cursor::Pointer)
                                .on_press(|st: &mut StudioState| {
                                    st.select_part(None);
                                })
                                .child(text("×").font(mono_bold(10.0)).color(pal.txt_muted)),
                        ),
                )
                .child(
                    row()
                        .w_full()
                        .gap(6.0)
                        .child(el().min_w(0.0).grow(1.0).child(input_field_submit("edit-val", "Value (Enter)", &s.edit_part_val, pal, |st| &mut st.edit_part_val, Some(StudioState::apply_selected_part_edits))))
                        .child(el().min_w(0.0).grow(1.0).child(input_field_submit("edit-pkg", "Package", &s.edit_part_pkg, pal, |st| &mut st.edit_part_pkg, Some(StudioState::apply_selected_part_edits)))),
                )
                .child(
                    row()
                        .w_full()
                        .gap(6.0)
                        .child(el().min_w(0.0).grow(1.0).child(input_field_submit("edit-role", "Role", &s.edit_part_role, pal, |st| &mut st.edit_part_role, Some(StudioState::apply_selected_part_edits))))
                        .child(el().min_w(0.0).grow(1.0).child(input_field_submit("edit-lib", "Lib / MPN", &s.edit_part_lib, pal, |st| &mut st.edit_part_lib, Some(StudioState::apply_selected_part_edits)))),
                )
                .child(
                    row()
                        .w_full()
                        .gap(5.0)
                        .child(action_btn("btn-apply-part", "Apply", pal.badge_pass, Color::WHITE, |st| {
                            st.apply_selected_part_edits();
                        }))
                        .child(action_btn("btn-dup-part", "Dup", pal.bg_card_active, pal.txt_primary, |st| {
                            st.duplicate_selected_part();
                        }))
                        .child(action_btn("btn-rot-part", "Rot 90°", pal.bg_card_active, pal.txt_primary, |st| {
                            st.rotate_selected_part();
                        }))
                        .child(action_btn("btn-del-part", "Del", pal.badge_fail, Color::WHITE, |st| {
                            st.delete_selected_part();
                        })),
                );
            return card.child(inner);
        }
    }

    card.child(
        col()
            .key("prop-tips")
            .w_full()
            .gap(4.0)
            .child(text("QUICK TIPS").font(mono_bold(10.0)).color(pal.txt_muted))
            .child(
                text("Scroll: Zoom · Drag part: Move · Drag bg / Mid-drag: Pan · Right-click: Cancel · [W] Wire ([Space] flip) · [R] Rotate · [L] Label · [P] Power · [A] Place · [Ctrl+C/V/D] Copy/Paste/Dup · [Ctrl+L] Refresh Layout · [Ctrl+Z/S]")
                    .font(mono(9.5))
                    .color(pal.txt_muted)
                    .wrap(),
            ),
    )
}

fn edit_builder_panel(s: &StudioState) -> El {
    let pal = palette(s);
    let type_pill = |key: &'static str, label: &'static str, kind: &'static str| {
        let active = s.new_part_type == kind;
        el().key(key)
            .role("button")
            .grow(1.0)
            .h(22.0)
            .center()
            .radius(4.0)
            .fill(if active { pal.bg_card_active } else { pal.bg_card })
            .border(1.0, if active { pal.wire_sig } else { pal.border })
            .cursor(Cursor::Pointer)
            .on_press(move |st: &mut StudioState| {
                st.new_part_type = kind;
                st.suggest_next_refdes();
            })
            .child(text(label).font(mono_bold(8.5)).color(if active { pal.txt_primary } else { pal.txt_muted }))
    };

    let add_part_card = col()
        .w_full()
        .padding(9.0)
        .gap(6.0)
        .radius(7.0)
        .fill(pal.bg_card)
        .border(1.0, pal.border)
        .child(text("ADD COMPONENT").font(mono_bold(10.0)).color(pal.wire_sig))
        .child(
            row()
                .w_full()
                .gap(3.0)
                .child(type_pill("tp-res", "RES", "res"))
                .child(type_pill("tp-cap", "CAP", "cap"))
                .child(type_pill("tp-ind", "IND", "ind"))
                .child(type_pill("tp-diode", "DIO", "diode"))
                .child(type_pill("tp-led", "LED", "led"))
                .child(type_pill("tp-ic", "IC", "ic"))
                .child(type_pill("tp-conn", "CON", "conn")),
        )
        .child(
            row()
                .w_full()
                .gap(5.0)
                .child(el().w(62.0).child(input_field("new-ref", "Refdes", &s.new_part_ref, pal, |st| &mut st.new_part_ref)))
                .child(el().grow(1.0).child(input_field("new-val", "Value", &s.new_part_val, pal, |st| &mut st.new_part_val)))
                .child(el().w(68.0).child(input_field("new-pkg", "Pkg", &s.new_part_pkg, pal, |st| &mut st.new_part_pkg))),
        )
        .child(action_btn("btn-add-part", "+ Add Component", pal.badge_pass, Color::WHITE, |st| {
            st.add_new_part();
        }));

    let add_wire_card = col()
        .w_full()
        .padding(9.0)
        .gap(6.0)
        .radius(7.0)
        .fill(pal.bg_card)
        .border(1.0, pal.border)
        .child(text("ADD WIRE (.mao DSL)").font(mono_bold(10.0)).color(pal.wire_hs))
        .child(input_field("new-wire", "e.g. R1.2 --[SIG]--> U1.IN", &s.new_wire_expr, pal, |st| &mut st.new_wire_expr))
        .child(action_btn("btn-add-wire", "+ Connect Wire", pal.bg_card_active, pal.txt_primary, |st| {
            st.add_new_wire();
        }));

    let add_rail_card = col()
        .w_full()
        .padding(9.0)
        .gap(6.0)
        .radius(7.0)
        .fill(pal.bg_card)
        .border(1.0, pal.border)
        .child(text("ADD POWER RAIL").font(mono_bold(10.0)).color(pal.wire_pwr))
        .child(
            row()
                .w_full()
                .gap(5.0)
                .child(el().grow(1.0).child(input_field("new-rail-n", "Rail Name", &s.new_rail_name, pal, |st| &mut st.new_rail_name)))
                .child(el().w(74.0).child(input_field("new-rail-v", "Voltage", &s.new_rail_volt, pal, |st| &mut st.new_rail_volt))),
        )
        .child(action_btn("btn-add-rail", "+ Add Rail", pal.bg_card_active, pal.txt_primary, |st| {
            st.add_new_rail();
        }));

    let mut wires_card = col()
        .w_full()
        .padding(9.0)
        .gap(4.0)
        .radius(7.0)
        .fill(pal.bg_card)
        .border(1.0, pal.border)
        .child(text("RECENT WIRES (Click × to remove)").font(mono_bold(9.5)).color(pal.txt_muted));

    if let Some(doc) = &s.doc {
        let total = doc.nets.len();
        let start = total.saturating_sub(5);
        for (i, expr) in doc.nets.iter().enumerate().skip(start) {
            wires_card = wires_card.child(
                row()
                    .key(format!("wire-row-{i}"))
                    .w_full()
                    .items_center()
                    .gap(6.0)
                    .child(text(expr.clone()).font(mono(9.5)).color(pal.txt_primary).wrap().grow(1.0))
                    .child(
                        el().key(format!("del-wire-{i}"))
                            .role("button")
                            .w(20.0)
                            .h(20.0)
                            .center()
                            .radius(4.0)
                            .fill(pal.badge_fail)
                            .cursor(Cursor::Pointer)
                            .on_press(move |st: &mut StudioState| st.delete_wire_at(i))
                            .child(text("×").font(mono_bold(11.0)).color(Color::WHITE)),
                    ),
            );
        }
    }

    col()
        .key("edit-scroll")
        .w_full()
        .gap(8.0)
        .min_h(0.0)
        .grow(1.0)
        .scroll(ScrollSpec::default())
        .child(add_part_card)
        .child(add_wire_card)
        .child(add_rail_card)
        .child(wires_card)
}

fn pinout_inspector(s: &StudioState, part_name: &str, pal: Palette) -> El {
    struct PinRow {
        unit: String,
        number: Option<String>,
        name: String,
        net: Option<String>,
        is_rail: bool,
        is_nc: bool,
        tip_pt: Option<Point>,
        alt_names: Vec<String>,
    }

    let mut rows: Vec<PinRow> = Vec::new();
    let mut seen_names: Vec<String> = Vec::new();
    let resolved = s.resolved_parts.get(part_name);

    let find_net = |pin_name: &str| -> (Option<String>, bool) {
        if let Some(nl) = &s.netlist {
            for (net_name, net) in &nl.nets {
                if net.pins.iter().any(|pr| pr.part == part_name && pr.pin == pin_name) {
                    return (Some(net_name.clone()), net.is_rail);
                }
            }
        }
        (None, false)
    };

    if let Some(scene) = &s.scene {
        for sym in &scene.symbols {
            if sym.refdes != part_name {
                continue;
            }
            for pin in &sym.pins {
                if seen_names.contains(&pin.name) {
                    continue;
                }
                seen_names.push(pin.name.clone());
                let (net, is_rail) = find_net(&pin.name);
                let alt_names = resolved
                    .and_then(|rp| rp.find_pin(&pin.name))
                    .map(|p| p.alt_names.clone())
                    .unwrap_or_default();
                rows.push(PinRow {
                    unit: sym.display_refdes().to_string(),
                    number: pin.number.clone(),
                    name: pin.name.clone(),
                    net,
                    is_rail,
                    is_nc: pin.is_no_connect,
                    tip_pt: Some(pin.tip_pt),
                    alt_names,
                });
            }
        }
    }

    if s.fold_unused_pins {
        if let Some(rp) = resolved {
            for rpin in &rp.pins {
                if seen_names.iter().any(|n| rpin.matches(n)) {
                    continue;
                }
                seen_names.push(rpin.name.clone());
                let (net, is_rail) = find_net(&rpin.name);
                let is_nc = s
                    .doc
                    .as_ref()
                    .and_then(|d| d.parts.get(part_name))
                    .is_some_and(|p| p.no_connect.iter().any(|nc| rpin.matches(nc)));
                let unit = if rp.unit_count > 1 {
                    let idx = rpin.unit.saturating_sub(1) as usize;
                    let suf = if idx < 26 {
                        ((b'A' + idx as u8) as char).to_string()
                    } else {
                        format!("U{}", idx + 1)
                    };
                    format!("{part_name}{suf}")
                } else {
                    part_name.to_string()
                };
                rows.push(PinRow {
                    unit,
                    number: Some(rpin.number.clone()),
                    name: rpin.name.clone(),
                    net,
                    is_rail,
                    is_nc,
                    tip_pt: None,
                    alt_names: rpin.alt_names.clone(),
                });
            }
        } else if let Some(part_def) = s.doc.as_ref().and_then(|d| d.parts.get(part_name)) {
            for p in &part_def.pins {
                if seen_names.contains(p) {
                    continue;
                }
                seen_names.push(p.clone());
                let (net, is_rail) = find_net(p);
                rows.push(PinRow {
                    unit: part_name.to_string(),
                    number: None,
                    name: p.clone(),
                    net,
                    is_rail,
                    is_nc: part_def.no_connect.contains(p),
                    tip_pt: None,
                    alt_names: Vec::new(),
                });
            }
        }
    }

    let total_pins = rows.len();
    let free_count = rows.iter().filter(|r| r.net.is_none() && !r.is_nc).count();
    let pq = s.pin_search.text.trim().to_lowercase();

    let filtered: Vec<&PinRow> = rows
        .iter()
        .filter(|r| {
            if pq.is_empty() {
                return true;
            }
            if pq == "free" {
                return r.net.is_none() && !r.is_nc;
            }
            if pq == "nc" || pq == "no_connect" {
                return r.is_nc;
            }
            r.name.to_lowercase().contains(&pq)
                || r.number.as_deref().unwrap_or("").to_lowercase().contains(&pq)
                || r.unit.to_lowercase().contains(&pq)
                || r.net.as_deref().unwrap_or("").to_lowercase().contains(&pq)
                || r.alt_names.iter().any(|a| a.to_lowercase().contains(&pq))
        })
        .collect();

    let mut search_row = row()
        .w_full()
        .items_center()
        .gap(4.0)
        .child(
            text_input(&s.pin_search, mono(10.0))
                .key("pinout-search")
                .label("Pin / # / net / free / nc")
                .single_line()
                .grow(1.0)
                .h(24.0)
                .px(7.0)
                .align_y(Align::Center)
                .radius(4.0)
                .fill(pal.bg_input)
                .border(1.0, if !pq.is_empty() { pal.wire_sig } else { pal.border })
                .color(pal.txt_primary)
                .on_focus_change(|st: &mut StudioState, focused, _| {
                    st.input_focused = focused;
                })
                .on_edit(edit_access(|st: &mut StudioState| &mut st.pin_search)),
        );
    if !pq.is_empty() {
        search_row = search_row.child(
            el().key("pinout-search-clear")
                .role("button")
                .w(22.0)
                .h(24.0)
                .center()
                .radius(4.0)
                .fill(pal.bg_panel)
                .border(1.0, pal.border)
                .cursor(Cursor::Pointer)
                .on_press(|st: &mut StudioState| {
                    st.pin_search = TextEdit::new("");
                })
                .child(text("×").font(mono_bold(10.5)).color(pal.txt_muted)),
        );
    }

    let mut list_col = col()
        .key("pinout-list")
        .w_full()
        .gap(3.0)
        .min_h(0.0)
        .grow(1.0)
        .scroll(ScrollSpec::default());

    for (idx, r) in filtered.iter().take(260).enumerate() {
        let num_txt = r.number.as_deref().unwrap_or("-");
        let status_txt = if let Some(n) = &r.net {
            truncate_label(n, 9)
        } else if r.is_nc {
            "NC ×".to_string()
        } else {
            "Free".to_string()
        };
        let status_col = if r.net.is_some() {
            if r.is_rail { pal.wire_pwr } else { pal.wire_sig }
        } else if r.is_nc {
            pal.wire_pwr
        } else {
            pal.wire_gnd
        };

        let part_go = part_name.to_string();
        let pin_go = r.name.clone();
        let part_wire = part_name.to_string();
        let pin_wire = r.name.clone();
        let tip_wire = r.tip_pt;
        let part_nc = part_name.to_string();
        let pin_nc = r.name.clone();

        let mut prow = row()
            .key(format!("pinout-row-{part_name}-{idx}"))
            .w_full()
            .px(6.0)
            .py(3.5)
            .items_center()
            .gap(4.0)
            .radius(4.0)
            .fill(pal.bg_panel)
            .border(1.0, pal.border)
            .child(text(format!("#{num_txt}")).font(mono(8.5)).color(pal.txt_muted).w(26.0))
            .child(text(truncate_label(&r.name, 14)).font(mono_bold(9.5)).color(pal.txt_primary).grow(1.0));

        if r.unit != part_name {
            prow = prow.child(text(r.unit.clone()).font(mono(8.0)).color(pal.txt_muted));
        }

        prow = prow
            .child(text(status_txt).font(mono(8.5)).color(status_col))
            .child(
                el().key(format!("pin-go-{idx}"))
                    .role("button")
                    .px(5.0)
                    .h(18.0)
                    .center()
                    .radius(3.0)
                    .fill(pal.bg_card)
                    .border(1.0, pal.border)
                    .cursor(Cursor::Pointer)
                    .on_press(move |st: &mut StudioState| {
                        st.focus_pin(&part_go, &pin_go);
                    })
                    .child(text("Go").font(mono_bold(8.0)).color(pal.txt_primary)),
            )
            .child(
                el().key(format!("pin-wire-{idx}"))
                    .role("button")
                    .px(5.0)
                    .h(18.0)
                    .center()
                    .radius(3.0)
                    .fill(pal.bg_card_active)
                    .border(1.0, pal.wire_sig)
                    .cursor(Cursor::Pointer)
                    .on_press(move |st: &mut StudioState| {
                        st.set_tool(CanvasTool::Wire);
                        if let Some(pt) = tip_wire {
                            st.wire_start = Some(WireTarget::Pin(
                                j2e_core::netlist::PinRef {
                                    part: part_wire.clone(),
                                    pin: pin_wire.clone(),
                                },
                                pt,
                            ));
                            st.wire_waypoints.clear();
                            st.status_msg = format!("Wiring from {part_wire}.{pin_wire} → click target");
                        } else {
                            st.focus_pin(&part_wire, &pin_wire);
                        }
                    })
                    .child(text("W").font(mono_bold(8.0)).color(pal.wire_sig)),
            )
            .child(
                el().key(format!("pin-nc-{idx}"))
                    .role("button")
                    .px(5.0)
                    .h(18.0)
                    .center()
                    .radius(3.0)
                    .fill(if r.is_nc { pal.badge_fail } else { pal.bg_card })
                    .border(1.0, if r.is_nc { pal.wire_pwr } else { pal.border })
                    .cursor(Cursor::Pointer)
                    .on_press(move |st: &mut StudioState| {
                        st.toggle_pin_no_connect(&part_nc, &pin_nc);
                    })
                    .child(text("×").font(mono_bold(9.0)).color(if r.is_nc { Color::WHITE } else { pal.txt_muted })),
            );
        list_col = list_col.child(prow);
    }

    if filtered.is_empty() {
        list_col = list_col.child(text("No matching pins").font(mono(9.5)).color(pal.txt_muted));
    }

    col()
        .key("pinout-inspector")
        .w_full()
        .min_h(0.0)
        .grow(1.0)
        .padding(8.0)
        .gap(5.0)
        .radius(7.0)
        .fill(pal.bg_card)
        .border(1.0, pal.border)
        .child(
            text(format!("PINOUT: {part_name} ({total_pins}p · {free_count} free)"))
                .font(mono_bold(10.0))
                .color(pal.wire_sig),
        )
        .child(search_row)
        .child(list_col)
}

fn sidebar(s: &StudioState) -> El {
    const MAX_RENDERED: usize = 200;
    let pal = palette(s);
    let tab_btn = |key: &'static str, title: String, tab: SidebarTab| {
        let active = s.active_tab == tab;
        el().key(key)
            .role("tab")
            .grow(1.0)
            .h(28.0)
            .center()
            .radius(6.0)
            .fill(if active { pal.bg_card_active } else { pal.bg_card })
            .border(1.0, if active { pal.wire_sig } else { pal.border })
            .cursor(Cursor::Pointer)
            .on_press(move |st: &mut StudioState| {
                st.active_tab = tab;
                st.sidebar_page = 0;
            })
            .child(text(title).font(mono_bold(10.0)).color(if active { pal.txt_primary } else { pal.txt_muted }))
    };

    let net_count = s.netlist.as_ref().map(|n| n.nets.len()).unwrap_or(0);
    let part_count = s.netlist.as_ref().map(|n| n.parts.len()).unwrap_or(0);
    let erc_count = s.erc.as_ref().map(|e| e.diagnostics.len()).unwrap_or(0);

    let tabs = row()
        .w_full()
        .gap(4.0)
        .child(tab_btn("tab-nets", format!("Nets({net_count})"), SidebarTab::Nets))
        .child(tab_btn("tab-parts", format!("Parts({part_count})"), SidebarTab::Parts))
        .child(tab_btn("tab-edit", "Edit".to_string(), SidebarTab::Edit))
        .child(tab_btn("tab-erc", format!("ERC({erc_count})"), SidebarTab::Erc));

    if s.active_tab == SidebarTab::Edit {
        return col()
            .key("sidebar")
            .w(336.0)
            .h_full()
            .min_h(0.0)
            .padding(11.0)
            .gap(8.0)
            .fill(pal.bg_panel)
            .border(1.0, pal.border)
            .child(text("CIRCUIT EDITOR").font(mono_bold(10.5)).color(pal.wire_highlight))
            .child(tabs)
            .child(edit_builder_panel(s));
    }

    let query = s.search_query.text.trim().to_lowercase();

    let search_bar = if matches!(s.active_tab, SidebarTab::Nets | SidebarTab::Parts) {
        let filter_lbl = if s.active_tab == SidebarTab::Nets { "Find net" } else { "Find part" };
        let mut srow = row()
            .w_full()
            .items_center()
            .gap(6.0)
            .child(text(filter_lbl).font(mono(9.5)).color(pal.txt_muted))
            .child(
                text_input(&s.search_query, mono(10.5))
                    .key("sidebar-search")
                    .label(filter_lbl)
                    .single_line()
                    .grow(1.0)
                    .h(26.0)
                    .px(8.0)
                    .align_y(Align::Center)
                    .radius(5.0)
                    .fill(pal.bg_input)
                    .border(1.0, if !query.is_empty() { pal.wire_sig } else { pal.border })
                    .color(pal.txt_primary)
                    .on_focus_change(|st: &mut StudioState, focused, _| {
                        st.input_focused = focused;
                    })
                    .on_edit(edit_access(|st: &mut StudioState| &mut st.search_query)),
            );
        if !query.is_empty() {
            srow = srow.child(
                el().key("search-clear")
                    .role("button")
                    .w(24.0)
                    .h(26.0)
                    .center()
                    .radius(5.0)
                    .fill(pal.bg_card)
                    .border(1.0, pal.border)
                    .cursor(Cursor::Pointer)
                    .on_press(|st: &mut StudioState| {
                        st.search_query = TextEdit::new("");
                    })
                    .child(text("×").font(mono_bold(11.0)).color(pal.txt_muted)),
            );
        }
        Some(srow)
    } else {
        None
    };

    let filter_bar = if s.active_tab == SidebarTab::Nets {
        let fbtn = |key: &'static str, label: &'static str, f: NetFilter| {
            let active = s.net_filter == f;
            el().key(key)
                .role("button")
                .grow(1.0)
                .h(22.0)
                .center()
                .radius(4.0)
                .fill(if active { pal.bg_card_active } else { pal.bg_card })
                .border(1.0, if active { pal.wire_sig } else { pal.border })
                .cursor(Cursor::Pointer)
                .on_press(move |st: &mut StudioState| {
                    st.net_filter = f;
                    st.sidebar_page = 0;
                })
                .child(text(label).font(mono_bold(9.0)).color(if active { pal.txt_primary } else { pal.txt_muted }))
        };
        Some(
            row()
                .w_full()
                .gap(4.0)
                .child(fbtn("flt-all", "ALL", NetFilter::All))
                .child(fbtn("flt-rail", "RAIL", NetFilter::Rail))
                .child(fbtn("flt-hs", "HS", NetFilter::HighSpeed))
                .child(fbtn("flt-sig", "SIG", NetFilter::Signal)),
        )
    } else {
        None
    };

    let mut items_col = col()
        .key("sidebar-list")
        .w_full()
        .gap(5.0)
        .min_h(0.0)
        .scroll(ScrollSpec::default());
    if s.active_tab == SidebarTab::Parts && s.selected_part.is_some() {
        items_col = items_col.h(130.0);
    } else {
        items_col = items_col.grow(1.0);
    }

    match s.active_tab {
        SidebarTab::Nets => {
            if let Some(nl) = &s.netlist {
                let filtered: Vec<_> = nl
                    .nets
                    .iter()
                    .filter(|(name, net)| {
                        if !query.is_empty() && !name.to_lowercase().contains(&query) {
                            return false;
                        }
                        let is_hs = net.attrs.contains_key("diff") || net.attrs.contains_key("match");
                        match s.net_filter {
                            NetFilter::All => true,
                            NetFilter::Rail => net.is_rail,
                            NetFilter::HighSpeed => is_hs,
                            NetFilter::Signal => !net.is_rail && !is_hs,
                        }
                    })
                    .collect();
                let total = filtered.len();
                for (net_name, net) in filtered.into_iter().take(MAX_RENDERED) {
                    let selected = s.selected_net.as_deref() == Some(net_name.as_str());
                    let name_clone = net_name.clone();
                    let badge = if net.is_rail {
                        "RAIL"
                    } else if net.attrs.contains_key("diff") || net.attrs.contains_key("match") {
                        "HS"
                    } else {
                        "SIG"
                    };
                    let badge_col = if net.is_rail {
                        pal.wire_pwr
                    } else if badge == "HS" {
                        pal.wire_hs
                    } else {
                        pal.wire_sig
                    };
                    items_col = items_col.child(
                        row()
                            .key(format!("net-item-{net_name}"))
                            .w_full()
                            .px(10.0)
                            .py(5.5)
                            .items_center()
                            .gap(8.0)
                            .radius(6.0)
                            .fill(if selected { pal.bg_card_active } else { pal.bg_card })
                            .border(1.0, if selected { pal.wire_highlight } else { pal.border })
                            .hover(pal.bg_card_active)
                            .cursor(Cursor::Pointer)
                            .on_press(move |st: &mut StudioState| {
                                st.selected_part = None;
                                st.selected_standalone_rail = None;
                                if st.selected_net.as_deref() == Some(name_clone.as_str()) {
                                    st.selected_net = None;
                                } else {
                                    st.selected_net = Some(name_clone.clone());
                                    st.center_on_net(&name_clone);
                                }
                            })
                            .child(text(badge).font(mono_bold(9.5)).color(badge_col))
                            .child(text(net_name.clone()).font(mono(11.0)).color(pal.txt_primary).grow(1.0))
                            .child(text(format!("{}p", net.pins.len())).font(mono(10.0)).color(pal.txt_muted)),
                    );
                }
                if total == 0 {
                    items_col = items_col.child(
                        text("No matching nets").font(mono(10.5)).color(pal.txt_muted),
                    );
                } else if total > MAX_RENDERED {
                    items_col = items_col.child(
                        text(format!("Showing {MAX_RENDERED}/{total} — type to search"))
                            .font(mono(9.5))
                            .color(pal.txt_muted),
                    );
                }
            }
        }
        SidebarTab::Parts => {
            if let Some(nl) = &s.netlist {
                let filtered: Vec<_> = nl
                    .parts
                    .iter()
                    .filter(|(refdes, part)| {
                        if query.is_empty() {
                            return true;
                        }
                        refdes.to_lowercase().contains(&query)
                            || part.val.as_deref().unwrap_or("").to_lowercase().contains(&query)
                            || part.role.as_deref().unwrap_or("").to_lowercase().contains(&query)
                            || part.pkg.as_deref().unwrap_or("").to_lowercase().contains(&query)
                    })
                    .collect();
                let total = filtered.len();
                for (refdes, part) in filtered.into_iter().take(MAX_RENDERED) {
                    let selected = s.selected_part.as_deref() == Some(refdes.as_str());
                    let ref_clone = refdes.clone();
                    let val_str = part.val.as_deref().unwrap_or(part.role.as_deref().unwrap_or("-"));
                    let pkg_str = part.pkg.as_deref().unwrap_or("");
                    items_col = items_col.child(
                        row()
                            .key(format!("part-item-{refdes}"))
                            .w_full()
                            .px(10.0)
                            .py(5.5)
                            .items_center()
                            .gap(8.0)
                            .radius(6.0)
                            .fill(if selected { pal.bg_card_active } else { pal.bg_card })
                            .border(1.0, if selected { pal.wire_highlight } else { pal.border })
                            .hover(pal.bg_card_active)
                            .cursor(Cursor::Pointer)
                            .on_press(move |st: &mut StudioState| {
                                if st.selected_part.as_deref() == Some(ref_clone.as_str()) {
                                    st.select_part(None);
                                } else {
                                    st.select_part(Some(ref_clone.clone()));
                                    if let Some(center) = st
                                        .scene
                                        .as_ref()
                                        .and_then(|sc| sc.symbols.iter().find(|sy| sy.refdes == ref_clone))
                                        .map(|sy| sy.bounds.center())
                                    {
                                        st.center_on_world(center.x, center.y);
                                    }
                                }
                            })
                            .child(text(refdes.clone()).font(mono_bold(11.0)).color(pal.txt_primary))
                            .child(text(val_str.to_string()).font(mono(10.5)).color(pal.wire_sig).grow(1.0))
                            .child(text(pkg_str.to_string()).font(mono(10.0)).color(pal.txt_muted)),
                    );
                }
                if total == 0 {
                    items_col = items_col.child(
                        text("No matching parts").font(mono(10.5)).color(pal.txt_muted),
                    );
                } else if total > MAX_RENDERED {
                    items_col = items_col.child(
                        text(format!("Showing {MAX_RENDERED}/{total} — type to search"))
                            .font(mono(9.5))
                            .color(pal.txt_muted),
                    );
                }
            }
        }
        SidebarTab::Erc => {
            if let Some(report) = &s.erc {
                if report.diagnostics.is_empty() {
                    items_col = items_col.child(
                        el().w_full()
                            .padding(12.0)
                            .radius(6.0)
                            .fill(pal.badge_pass)
                            .child(text("PASS: 0 errors, 0 warnings").font(mono_bold(11.5)).color(Color::WHITE)),
                    );
                } else {
                    for (i, d) in report.diagnostics.iter().enumerate().take(MAX_RENDERED) {
                        let col_tag = match d.severity {
                            Severity::Error => pal.wire_pwr,
                            Severity::Warning => pal.wire_hs,
                        };
                        let mut hdr = row()
                            .w_full()
                            .items_center()
                            .child(text(d.code.clone()).font(mono_bold(11.0)).color(col_tag).grow(1.0));
                        if let Some(t) = &d.target {
                            hdr = hdr.child(
                                text(format!("{t} →")).font(mono_bold(9.5)).color(pal.wire_sig),
                            );
                        }
                        let mut card = col()
                            .key(format!("erc-{i}"))
                            .w_full()
                            .padding(8.0)
                            .gap(3.0)
                            .radius(6.0)
                            .fill(pal.bg_card)
                            .border(1.0, pal.border)
                            .child(hdr)
                            .child(text(d.message.clone()).font(mono(10.5)).color(pal.txt_primary).wrap());
                        if let Some(target) = d.target.clone() {
                            card = card
                                .hover(pal.bg_card_active)
                                .cursor(Cursor::Pointer)
                                .on_press(move |st: &mut StudioState| {
                                    st.focus_erc_target(&target);
                                });
                        }
                        items_col = items_col.child(card);
                    }
                }
            }
        }
        SidebarTab::Edit => {}
    }

    let mut panel = col()
        .key("sidebar")
        .w(336.0)
        .h_full()
        .min_h(0.0)
        .padding(11.0)
        .gap(8.0)
        .fill(pal.bg_panel)
        .border(1.0, pal.border)
        .child(text("INSPECTOR").font(mono_bold(10.5)).color(pal.txt_muted))
        .child(tabs);

    if let Some(sb) = search_bar {
        panel = panel.child(sb);
    }
    if let Some(fb) = filter_bar {
        panel = panel.child(fb);
    }
    panel = panel.child(items_col);
    if s.active_tab == SidebarTab::Parts {
        if let Some(sel_part) = &s.selected_part {
            panel = panel.child(pinout_inspector(s, sel_part, pal));
        }
    }
    panel.child(property_card(s))
}

fn view(s: &StudioState, cx: &mut Cx<StudioState>) -> El {
    let pal = palette(s);
    let (raw_w, raw_h) = cx.window_size();
    let win_w = if raw_w > 100.0 { raw_w } else { 1360.0 };
    let win_h = if raw_h > 100.0 { raw_h } else { 860.0 };
    let qbar_h = match s.tool {
        CanvasTool::Wire => 36.0,
        CanvasTool::Label | CanvasTool::Power | CanvasTool::Place => 38.0,
        _ => 0.0,
    };
    let canvas_w = (win_w - 64.0 - 336.0).max(320.0);
    let canvas_h = (win_h - 50.0 - 26.0 - qbar_h).max(240.0);
    let project_title = s
        .scene
        .as_ref()
        .map(|sc| sc.project.as_str())
        .unwrap_or("J2E Studio");

    let (erc_label, erc_bg) = match (&s.load_error, &s.erc) {
        (Some(_), _) => ("PARSE ERR".to_string(), pal.badge_fail),
        (None, Some(r)) if r.passed => (format!("ERC PASS · {}W", r.warning_count), pal.badge_pass),
        (None, Some(r)) => (format!("ERC FAIL · {}E", r.error_count), pal.badge_fail),
        _ => ("LOADING".to_string(), pal.bg_card),
    };

    let curr_idx = s
        .sibling_files
        .iter()
        .position(|p| p == &s.file_path)
        .unwrap_or(0);
    let win_start = curr_idx
        .saturating_sub(1)
        .min(s.sibling_files.len().saturating_sub(3));
    let mut file_pills = row().items_center().gap(4.0);
    if s.sibling_files.len() > 3 {
        let prev_path = s.sibling_files[curr_idx.saturating_sub(1)].clone();
        file_pills = file_pills.child(
            el().key("file-prev")
                .role("button")
                .px(7.0)
                .h(26.0)
                .center()
                .radius(6.0)
                .fill(pal.bg_card)
                .border(1.0, pal.border)
                .cursor(Cursor::Pointer)
                .on_press(move |st: &mut StudioState| st.switch_file(prev_path.clone()))
                .child(text("‹").font(mono_bold(12.0)).color(pal.txt_primary)),
        );
    }
    for (offset, path) in s.sibling_files.iter().skip(win_start).take(3).enumerate() {
        let idx = win_start + offset;
        let is_curr = path == &s.file_path;
        let label = path
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("circuit")
            .to_string();
        let target_path = path.clone();
        file_pills = file_pills.child(
            el().key(format!("file-pill-{idx}"))
                .role("button")
                .px(7.0)
                .h(26.0)
                .center()
                .radius(6.0)
                .fill(if is_curr { pal.bg_card_active } else { pal.bg_card })
                .border(1.0, if is_curr { pal.wire_sig } else { pal.border })
                .cursor(Cursor::Pointer)
                .on_press(move |st: &mut StudioState| st.switch_file(target_path.clone()))
                .child(text(label).font(mono(10.0)).color(if is_curr { pal.txt_primary } else { pal.txt_muted })),
        );
    }
    if s.sibling_files.len() > 3 {
        let next_idx = (curr_idx + 1).min(s.sibling_files.len() - 1);
        let next_path = s.sibling_files[next_idx].clone();
        file_pills = file_pills.child(
            el().key("file-next")
                .role("button")
                .px(7.0)
                .h(26.0)
                .center()
                .radius(6.0)
                .fill(pal.bg_card)
                .border(1.0, pal.border)
                .cursor(Cursor::Pointer)
                .on_press(move |st: &mut StudioState| st.switch_file(next_path.clone()))
                .child(text("›").font(mono_bold(12.0)).color(pal.txt_primary)),
        );
    }

    let save_btn = el()
        .key("btn-save")
        .role("button")
        .px(10.0)
        .h(28.0)
        .center()
        .radius(6.0)
        .fill(if s.dirty { pal.badge_warn } else { pal.bg_card })
        .border(1.0, if s.dirty { pal.wire_highlight } else { pal.border })
        .cursor(Cursor::Pointer)
        .on_press(|st: &mut StudioState| st.save_to_disk())
        .child(
            text(if s.dirty { "● Save" } else { "Save" })
                .font(mono_bold(11.0))
                .color(if s.dirty { Color::WHITE } else { pal.txt_primary }),
        );

    let live_kicad_btn = el()
        .key("btn-live-kicad")
        .role("button")
        .px(9.0)
        .h(28.0)
        .center()
        .radius(6.0)
        .fill(if s.live_kicad_sync { pal.badge_pass } else { pal.bg_card })
        .border(1.0, if s.live_kicad_sync { pal.wire_gnd } else { pal.border })
        .hover(pal.bg_card_active)
        .cursor(Cursor::Pointer)
        .on_press(|st: &mut StudioState| {
            st.live_kicad_sync = !st.live_kicad_sync;
            st.status_msg = if st.live_kicad_sync {
                "Live KiCad Sync: ON".to_string()
            } else {
                "Live KiCad Sync: OFF".to_string()
            };
        })
        .child(
            text("Live KiCad")
                .font(mono(10.5))
                .color(if s.live_kicad_sync { Color::WHITE } else { pal.txt_muted }),
        );

    let pull_kicad_btn = el()
        .key("btn-pull-kicad")
        .role("button")
        .px(9.0)
        .h(28.0)
        .center()
        .radius(6.0)
        .fill(pal.bg_card)
        .border(1.0, pal.border)
        .hover(pal.bg_card_active)
        .cursor(Cursor::Pointer)
        .on_press(|st: &mut StudioState| match st.sync_from_kicad() {
            Ok(true) => {}
            Ok(false) => {
                st.status_msg = format!(
                    "No companion KiCad schematic at {}",
                    st.companion_kicad_sch_path().display()
                );
            }
            Err(e) => {
                st.kicad_sync_status = Some("KiCad Sync Err".to_string());
                st.status_msg = format!("KiCad sync error: {e}");
            }
        })
        .child(text("← Pull KiCad").font(mono(10.5)).color(pal.txt_muted));

    let mut header = row()
        .key("header")
        .w_full()
        .h(50.0)
        .px(12.0)
        .items_center()
        .gap(6.0)
        .fill(pal.bg_panel)
        .border(1.0, pal.border)
        .child(text("J2E STUDIO").font(mono_bold(13.0)).color(pal.wire_sig))
        .child(text(format!("— {project_title}")).font(mono_bold(12.5)).color(pal.txt_primary))
        .child(el().grow(1.0))
        .child(file_pills)
        .child(toolbar_button("btn-undo", "Undo", pal, |st| st.undo()))
        .child(toolbar_button("btn-redo", "Redo", pal, |st| st.redo()))
        .child(
            el().key("btn-fold-unused")
                .role("button")
                .px(9.0)
                .h(28.0)
                .center()
                .radius(6.0)
                .fill(if s.fold_unused_pins { pal.bg_card_active } else { pal.bg_card })
                .border(1.0, if s.fold_unused_pins { pal.wire_hs } else { pal.border })
                .hover(pal.bg_card_active)
                .cursor(Cursor::Pointer)
                .on_press(|st: &mut StudioState| st.toggle_fold_unused_pins())
                .child(
                    text(if s.fold_unused_pins { "Fold Unused: ON" } else { "Fold Unused" })
                        .font(mono(10.5))
                        .color(if s.fold_unused_pins { pal.wire_hs } else { pal.txt_muted }),
                ),
        )
        .child(save_btn)
        .child(live_kicad_btn)
        .child(pull_kicad_btn);
    if let Some(sync_status) = &s.kicad_sync_status {
        let is_err = sync_status.contains("Err");
        header = header.child(
            el()
                .key("kicad-sync-badge")
                .px(7.0)
                .h(26.0)
                .center()
                .radius(6.0)
                .fill(if is_err { pal.badge_fail } else { pal.bg_card_active })
                .border(1.0, if is_err { pal.wire_pwr } else { pal.wire_gnd })
                .child(text(sync_status.clone()).font(mono_bold(9.5))),
        );
    }
    header = header
        .child(
            el().px(9.0)
                .h(26.0)
                .center()
                .radius(6.0)
                .fill(erc_bg)
                .child(text(erc_label).font(mono_bold(10.5)).color(Color::WHITE)),
        )
        .child(toolbar_button("zoom-out", "−", pal, |st| {
            st.zoom_center(0.80);
        }))
        .child(toolbar_button("zoom-reset", "100%", pal, |st| {
            st.zoom = 1.0;
            st.pan = [24.0, 20.0];
        }))
        .child(toolbar_button("zoom-in", "+", pal, |st| {
            st.zoom_center(1.25);
        }));

    let mut overlays: Vec<El> = Vec::new();
    let spotlight = is_spotlight_active(s);
    if let Some(scene) = &s.scene {
        let mut label_placer = LabelPlacer::new();
        // Reserve every visible component body so external labels never draw over shapes.
        for sym in &scene.symbols {
            let [sx, sy] = s.world_to_screen(sym.bounds.x, sym.bounds.y);
            if in_viewport(sx, sy, canvas_w, canvas_h) {
                label_placer.reserve_body(
                    sx,
                    sy,
                    sym.bounds.width as f32 * s.zoom,
                    sym.bounds.height as f32 * s.zoom,
                );
            }
        }
        for sym in &scene.symbols {
            symbol_text_overlays(s, sym, canvas_w, canvas_h, &mut label_placer, &mut overlays);
        }
        if s.zoom >= 0.35 || spotlight {
            for rs in &scene.rail_symbols {
                let [rx, ry] = s.world_to_screen(rs.pos.x, rs.pos.y);
                if !in_viewport(rx, ry, canvas_w, canvas_h) {
                    continue;
                }
                let focused = is_net_focused(s, &rs.rail_name);
                if s.zoom < 0.35 && !focused {
                    continue;
                }
                let is_sel = s.selected_net.as_deref() == Some(rs.rail_name.as_str());
                let alpha = if spotlight && !focused { 0.45 } else { 1.0 };
                let z = s.zoom;
                let fs = (9.2 * z).clamp(7.0, 14.0);
                let rtxt = truncate_label(&rs.rail_name, 14);
                let (rw, rh) = estimate_text_size(&rtxt, fs);
                let col_txt = if rs.is_ground {
                    if is_sel { pal.wire_highlight } else { pal.wire_gnd }
                } else if is_sel {
                    pal.wire_highlight
                } else {
                    pal.wire_pwr
                };
                let candidates: [(f32, f32); 4] = if rs.is_ground {
                    [
                        (rx - rw * 0.5, ry + 10.0 * z),
                        (rx + 10.0 * z, ry + 2.0),
                        (rx - rw - 10.0 * z, ry + 2.0),
                        (rx - rw * 0.5, ry + 10.0 * z + rh + 2.0),
                    ]
                } else {
                    [
                        (rx - rw * 0.5, ry - 10.0 * z - rh),
                        (rx + 10.0 * z, ry - rh * 0.5 - 4.0 * z),
                        (rx - rw - 10.0 * z, ry - rh * 0.5 - 4.0 * z),
                        (rx - rw * 0.5, ry - 12.0 * z - rh * 2.0),
                    ]
                };
                if let Some((tx, ty)) = label_placer.try_place(&candidates, rw, rh, true) {
                    overlays.push(
                        el().absolute(tx, ty)
                            .px(3.0)
                            .py(1.0)
                            .radius(3.0)
                            .fill(with_alpha(pal.bg_app, if spotlight && !focused { 0.35 } else { 0.88 }))
                            .child(text(rtxt).font(mono_bold(fs)).color(with_alpha(col_txt, alpha))),
                    );
                }
            }
            for sr in &s.standalone_rails {
                let [rx, ry] = s.world_to_screen(sr.pos.x, sr.pos.y);
                if !in_viewport(rx, ry, canvas_w, canvas_h) {
                    continue;
                }
                let focused = is_net_focused(s, &sr.rail_name);
                if s.zoom < 0.35 && !focused {
                    continue;
                }
                let is_sel = s.selected_standalone_rail == Some(sr.id);
                let alpha = if spotlight && !focused { 0.45 } else { 1.0 };
                let z = s.zoom;
                let fs = (9.2 * z).clamp(7.0, 14.0);
                let rtxt = truncate_label(&sr.rail_name, 14);
                let (rw, rh) = estimate_text_size(&rtxt, fs);
                let col_txt = if sr.is_ground {
                    if is_sel { pal.wire_highlight } else { pal.wire_gnd }
                } else if is_sel {
                    pal.wire_highlight
                } else {
                    pal.wire_pwr
                };
                let candidates: [(f32, f32); 4] = if sr.is_ground {
                    [
                        (rx - rw * 0.5, ry + 10.0 * z),
                        (rx + 10.0 * z, ry + 2.0),
                        (rx - rw - 10.0 * z, ry + 2.0),
                        (rx - rw * 0.5, ry + 10.0 * z + rh + 2.0),
                    ]
                } else {
                    [
                        (rx - rw * 0.5, ry - 10.0 * z - rh),
                        (rx + 10.0 * z, ry - rh * 0.5 - 4.0 * z),
                        (rx - rw - 10.0 * z, ry - rh * 0.5 - 4.0 * z),
                        (rx - rw * 0.5, ry - 12.0 * z - rh * 2.0),
                    ]
                };
                if let Some((tx, ty)) = label_placer.try_place(&candidates, rw, rh, true) {
                    let mut pill = el()
                        .absolute(tx, ty)
                        .px(3.0)
                        .py(1.0)
                        .radius(3.0)
                        .fill(with_alpha(pal.bg_app, if spotlight && !focused { 0.35 } else { 0.88 }));
                    if is_sel {
                        pill = pill.border(1.0, pal.wire_highlight);
                    }
                    overlays.push(
                        pill.child(text(rtxt).font(mono_bold(fs)).color(with_alpha(col_txt, alpha))),
                    );
                }
            }
            for lbl in &scene.labels {
                let [lx, ly] = s.world_to_screen(lbl.pos.x, lbl.pos.y);
                if !in_viewport(lx, ly, canvas_w, canvas_h) {
                    continue;
                }
                let focused = is_net_focused(s, &lbl.net);
                if s.zoom < 0.35 && !focused {
                    continue;
                }
                let is_sel = s.selected_net.as_deref() == Some(lbl.net.as_str());
                let alpha = if spotlight && !focused { 0.45 } else { 1.0 };
                let z = s.zoom;
                let fs = (9.2 * z).clamp(7.0, 14.0);
                let raw_txt = if lbl.is_flag {
                    format!("[{}]", lbl.net)
                } else {
                    lbl.net.clone()
                };
                let txt = truncate_label(&raw_txt, if is_sel { 26 } else { 18 });
                let (lw, lh) = estimate_text_size(&txt, fs);
                let candidates: [(f32, f32); 5] = [
                    (lx - lw * 0.5, ly - lh - 3.0),
                    (lx - lw * 0.5, ly + 5.0),
                    (lx + 8.0, ly - lh * 0.5),
                    (lx - lw - 8.0, ly - lh * 0.5),
                    (lx - lw * 0.5, ly - lh * 2.0 - 4.0),
                ];
                if let Some((tx, ty)) = label_placer.try_place(&candidates, lw, lh, true) {
                    let mut pill = el()
                        .absolute(tx, ty)
                        .px(4.0)
                        .py(1.0)
                        .radius(3.0)
                        .fill(with_alpha(pal.bg_app, if spotlight && !focused { 0.4 } else { 0.90 }));
                    if is_sel {
                        pill = pill.border(1.0, pal.wire_highlight);
                    }
                    overlays.push(
                        pill.child(
                            text(txt)
                                .font(if is_sel { mono_bold(fs) } else { mono(fs) })
                                .color(with_alpha(if is_sel { pal.wire_highlight } else { pal.wire_sig }, alpha)),
                        ),
                    );
                }
            }
        }
    }

    // Floating hovered snap tooltip in Wire / Label / Power modes
    if s.tool == CanvasTool::Wire && s.cursor_in_canvas {
        if let Some(target) = &s.hovered_wire_target {
            let pt = target.point();
            let [px, py] = s.world_to_screen(pt.x, pt.y);
            let badge_txt = match &s.wire_start {
                Some(start) if !start.same_endpoint(target) => {
                    format!("{} → {}", start.display_label(), target.display_label())
                }
                _ => target.display_label(),
            };
            let badge_col = match target {
                WireTarget::Rail(..) => pal.wire_pwr,
                WireTarget::Net(..) => pal.wire_sig,
                WireTarget::Pin(..) => pal.wire_highlight,
            };
            overlays.push(
                el().absolute(px + 14.0, py - 22.0)
                    .px(6.0)
                    .py(2.0)
                    .radius(4.0)
                    .fill(pal.bg_panel)
                    .border(1.0, badge_col)
                    .child(text(badge_txt).font(mono_bold(10.0)).color(badge_col)),
            );
        }
    } else if matches!(s.tool, CanvasTool::Label | CanvasTool::Power | CanvasTool::NoConnect) && s.cursor_in_canvas {
        if let Some((pin_ref, pt)) = &s.hovered_pin {
            let [px, py] = s.world_to_screen(pt.x, pt.y);
            overlays.push(
                el().absolute(px + 12.0, py - 20.0)
                    .px(6.0)
                    .py(2.0)
                    .radius(4.0)
                    .fill(pal.bg_panel)
                    .border(1.0, pal.wire_highlight)
                    .child(text(if s.tool == CanvasTool::NoConnect { format!("{pin_ref} [NC ×]") } else { pin_ref.to_string() }).font(mono_bold(10.0)).color(pal.wire_highlight)),
            );
        }
    }

    // Floating ghost label in Place (`A`) mode
    if s.tool == CanvasTool::Place && s.cursor_in_canvas {
        let (wx, wy) = s.screen_to_world(s.cursor_screen[0], s.cursor_screen[1]);
        let [cx, cy] = s.world_to_screen(snap_to_grid(wx), snap_to_grid(wy));
        let tag = format!("{} ({})", s.new_part_ref.text.trim(), s.new_part_val.text.trim());
        overlays.push(
            el().absolute(cx + 14.0, cy - 26.0)
                .px(6.0)
                .py(2.0)
                .radius(4.0)
                .fill(pal.bg_panel)
                .border(1.0, pal.wire_gnd)
                .child(text(tag).font(mono_bold(10.0)).color(pal.wire_gnd)),
        );
    }

    if s.tool == CanvasTool::Power && s.cursor_in_canvas && s.hovered_pin.is_none() {
        let (wx, wy) = s.screen_to_world(s.cursor_screen[0], s.cursor_screen[1]);
        let [cx, cy] = s.world_to_screen(snap_to_grid(wx), snap_to_grid(wy));
        let is_gnd = s
            .doc
            .as_ref()
            .and_then(|d| d.rails.get(s.active_power_rail.trim()))
            .map(|r| r.reference)
            .unwrap_or_else(|| editor::is_ground_rail_name(s.active_power_rail.trim()));
        let col = if is_gnd { pal.wire_gnd } else { pal.wire_pwr };
        overlays.push(
            el().absolute(cx + 12.0, cy - 22.0)
                .px(6.0)
                .py(2.0)
                .radius(4.0)
                .fill(pal.bg_panel)
                .border(1.0, col)
                .child(text(s.active_power_rail.clone()).font(mono_bold(10.0)).color(col)),
        );
    }

    let part_count = s.netlist.as_ref().map(|n| n.parts.len()).unwrap_or(0);
    let net_count = s.netlist.as_ref().map(|n| n.nets.len()).unwrap_or(0);
    let hud_pill = el()
        .key("hud-pill")
        .inert()
        .absolute(16.0, (canvas_h - 42.0).max(12.0))
        .px(12.0)
        .h(28.0)
        .center()
        .radius(8.0)
        .fill(with_alpha(pal.bg_panel, 0.92))
        .border(1.0, pal.border)
        .child(
            text(format!(
                "Zoom {:.0}% · {} Parts · {} Nets · Tool: {:?} · Zero-XY .mao",
                s.zoom * 100.0,
                part_count,
                net_count,
                s.tool
            ))
            .font(mono(10.5))
            .color(pal.txt_muted),
        );

    let mut overlay_layer = el()
        .key("overlay-layer")
        .inert()
        .absolute(0.0, 0.0)
        .w_full()
        .h_full();
    for ov in overlays {
        overlay_layer = overlay_layer.child(ov);
    }

    let mut stage = canvas(build_schematic_shape(s, canvas_w, canvas_h))
        .key("schematic-canvas")
        .grow(1.0)
        .h_full()
        .fill(pal.bg_app)
        .clip_rounded(0.0)
        .focusable(true)
        .cursor(match s.tool {
            CanvasTool::Select => {
                if s.dragging_part.is_some()
                    || s.hovered_part.is_some()
                    || s.dragging_standalone_rail.is_some()
                    || s.hovered_standalone_rail.is_some()
                {
                    Cursor::Move
                } else {
                    Cursor::Default
                }
            }
            CanvasTool::Move => Cursor::Move,
            CanvasTool::Wire | CanvasTool::Label | CanvasTool::Power | CanvasTool::Place | CanvasTool::NoConnect => Cursor::Crosshair,
        })
        .on_hover_change(|st: &mut StudioState, inside, _| {
            st.cursor_in_canvas = inside;
            if !inside {
                st.hovered_pin = None;
                st.hovered_wire_target = None;
                st.hovered_part = None;
                st.hovered_net = None;
                st.hovered_standalone_rail = None;
            }
        })
        .on_wheel(move |st: &mut StudioState, e, _| {
            st.viewport_size = [canvas_w, canvas_h];
            st.cursor_in_canvas = true;
            st.cursor_screen = [e.x, e.y];
            if e.dy.abs() > 1e-4 {
                let factor = if e.precise {
                    (1.0 - e.dy * 0.004).clamp(0.75, 1.33)
                } else if e.dy < 0.0 {
                    1.15
                } else {
                    1.0 / 1.15
                };
                st.zoom_at(factor, [e.x, e.y]);
            }
            true
        })
        .on_magnify(move |st: &mut StudioState, e, _| {
            st.viewport_size = [canvas_w, canvas_h];
            st.cursor_in_canvas = true;
            st.zoom_at((1.0 + e.delta).clamp(0.75, 1.33), [e.x, e.y]);
            true
        })
        .on_secondary_press_local(|st: &mut StudioState, _, _| {
            if st.wire_start.is_some() {
                st.cancel_wire();
                st.status_msg = "Wire cancelled · Click any Pin, Wire, or Rail to start".to_string();
            } else if st.tool != CanvasTool::Select {
                st.set_tool(CanvasTool::Select);
            } else if st.selected_part.is_some() || st.selected_net.is_some() || st.selected_standalone_rail.is_some() {
                st.selected_part = None;
                st.selected_net = None;
                st.selected_standalone_rail = None;
                st.status_msg = "Cleared selection".to_string();
            }
        })
        .on_pointer_move_local(move |st: &mut StudioState, p, _| {
            st.viewport_size = [canvas_w, canvas_h];
            st.cursor_in_canvas = true;
            st.cursor_screen = [p.x, p.y];
            st.hovered_pin = st.hit_test_pin(p.x, p.y);
            if st.tool == CanvasTool::Wire {
                st.hovered_wire_target = st.hit_test_wire_target(p.x, p.y);
                st.hovered_part = None;
                st.hovered_standalone_rail = None;
                st.hovered_net = match &st.hovered_wire_target {
                    Some(WireTarget::Net(n, _)) | Some(WireTarget::Rail(n, _)) => Some(n.clone()),
                    _ => None,
                };
            } else if matches!(st.tool, CanvasTool::Select | CanvasTool::Move) {
                st.hovered_wire_target = None;
                st.hovered_standalone_rail = st.hit_test_standalone_rail(p.x, p.y);
                st.hovered_part = if st.hovered_standalone_rail.is_none() {
                    st.hit_test_symbol(p.x, p.y)
                } else {
                    None
                };
                st.hovered_net = if st.hovered_standalone_rail.is_none() && st.hovered_part.is_none() {
                    st.hit_test_wire(p.x, p.y)
                } else {
                    None
                };
            } else if st.tool == CanvasTool::Label {
                st.hovered_wire_target = None;
                st.hovered_part = None;
                st.hovered_standalone_rail = None;
                st.hovered_net = st.hit_test_wire(p.x, p.y);
            } else {
                st.hovered_wire_target = None;
                st.hovered_part = None;
                st.hovered_standalone_rail = None;
                st.hovered_net = None;
            }
        })
        .on_drag(move |st: &mut StudioState, d, tx| {
            // Secondary button is handled by `on_secondary_press_local` (never pan/drag on right-click).
            if tx.button() == PointerButton::Secondary {
                return;
            }
            st.viewport_size = [canvas_w, canvas_h];
            st.cursor_in_canvas = true;
            st.cursor_screen = [d.x, d.y];

            // Middle-mouse drag pans in ANY tool mode (KiCad standard!)
            if tx.button() == PointerButton::Middle {
                match d.phase {
                    Phase::Down => {
                        st.pan_active = true;
                        st.pan_start = st.pan;
                    }
                    Phase::Move => {
                        if st.pan_active && d.dx.is_finite() && d.dy.is_finite() {
                            st.pan = [st.pan_start[0] + d.dx, st.pan_start[1] + d.dy];
                        }
                    }
                    Phase::Up => {
                        if st.pan_active {
                            if d.cancelled() {
                                st.pan = st.pan_start;
                            } else if d.dx.is_finite() && d.dy.is_finite() {
                                st.pan = [st.pan_start[0] + d.dx, st.pan_start[1] + d.dy];
                            }
                            st.pan_active = false;
                        }
                    }
                }
                return;
            }

            match d.phase {
                Phase::Down => {
                    st.drag_undo_pushed = false;
                    st.wire_started_this_press = false;
                    st.pan_active = false;
                    match st.tool {
                        CanvasTool::Select | CanvasTool::Move => {
                            if let Some(rail_id) = st.hit_test_standalone_rail(d.x, d.y) {
                                if let Some(sr) = st.standalone_rails.iter().find(|r| r.id == rail_id) {
                                    st.drag_rail_origin = sr.pos;
                                }
                                st.dragging_standalone_rail = Some(rail_id);
                                st.dragging_part = None;
                                st.selected_part = None;
                                st.selected_net = None;
                                st.selected_standalone_rail = Some(rail_id);
                            } else if let Some((refdes, unit_key)) = st.hit_test_symbol_unit(d.x, d.y) {
                                let cur = st.overrides.get(&unit_key).copied().unwrap_or_default();
                                st.drag_part_origin = (cur.dx, cur.dy);
                                st.dragging_part = Some(refdes.clone());
                                st.dragging_unit = Some(unit_key.clone());
                                st.select_part_unit(Some(refdes), Some(unit_key));
                            } else {
                                st.dragging_part = None;
                                st.dragging_standalone_rail = None;
                                st.pan_active = true;
                                st.pan_start = st.pan;
                            }
                        }
                        CanvasTool::Wire => {
                            let hit = st.hit_test_wire_target(d.x, d.y);
                            st.hovered_wire_target = hit.clone();
                            if st.wire_start.is_none() {
                                if let Some(target) = hit {
                                    let lbl = target.display_label();
                                    st.wire_start = Some(target);
                                    st.wire_waypoints.clear();
                                    st.wire_started_this_press = true;
                                    st.status_msg = format!(
                                        "Wiring from {lbl} → click Pin/Wire/Rail (Empty = corner · [Space] flip)"
                                    );
                                }
                            }
                        }
                        _ => {}
                    }
                }
                Phase::Move => {
                    if !d.dx.is_finite() || !d.dy.is_finite() {
                        return;
                    }
                    if st.tool == CanvasTool::Wire {
                        st.hovered_wire_target = st.hit_test_wire_target(d.x, d.y);
                        st.hovered_net = match &st.hovered_wire_target {
                            Some(WireTarget::Net(n, _)) | Some(WireTarget::Rail(n, _)) => Some(n.clone()),
                            _ => None,
                        };
                        return;
                    }
                    if let Some(rail_id) = st.dragging_standalone_rail {
                        if d.dx.abs() >= 4.0 || d.dy.abs() >= 4.0 {
                            let dx_w = snap_to_grid((d.dx / st.zoom.max(0.05)) as f64);
                            let dy_w = snap_to_grid((d.dy / st.zoom.max(0.05)) as f64);
                            let new_x = st.drag_rail_origin.x + dx_w;
                            let new_y = st.drag_rail_origin.y + dy_w;
                            let changed = st
                                .standalone_rails
                                .iter()
                                .find(|r| r.id == rail_id)
                                .is_some_and(|r| (r.pos.x - new_x).abs() > 0.1 || (r.pos.y - new_y).abs() > 0.1);
                            if changed {
                                if !st.drag_undo_pushed {
                                    st.push_undo();
                                    st.drag_undo_pushed = true;
                                }
                                if let Some(sr) = st.standalone_rails.iter_mut().find(|r| r.id == rail_id) {
                                    sr.pos = Point::new(new_x, new_y);
                                }
                                st.dirty = true;
                            }
                        }
                    } else if let Some(drag_key) = st.dragging_unit.clone().or_else(|| st.dragging_part.clone()) {
                        if d.dx.abs() >= 4.0 || d.dy.abs() >= 4.0 {
                            let dx_w = snap_to_grid((d.dx / st.zoom.max(0.05)) as f64);
                            let dy_w = snap_to_grid((d.dy / st.zoom.max(0.05)) as f64);
                            let new_dx = st.drag_part_origin.0 + dx_w;
                            let new_dy = st.drag_part_origin.1 + dy_w;
                            let cur = st.overrides.get(&drag_key).copied().unwrap_or_default();
                            if (cur.dx - new_dx).abs() > 0.1 || (cur.dy - new_dy).abs() > 0.1 {
                                if !st.drag_undo_pushed {
                                    st.push_undo();
                                    st.drag_undo_pushed = true;
                                }
                                let entry = st.overrides.entry(drag_key).or_default();
                                entry.dx = new_dx;
                                entry.dy = new_dy;
                                st.dirty = true;
                                st.relayout_only();
                            }
                        }
                    } else if st.pan_active {
                        st.pan = [st.pan_start[0] + d.dx, st.pan_start[1] + d.dy];
                    }
                }
                Phase::Up => {
                    let is_click = d.dx.abs() < 5.0 && d.dy.abs() < 5.0;
                    if let Some(rail_id) = st.dragging_standalone_rail.take() {
                        let rname = st
                            .standalone_rails
                            .iter()
                            .find(|r| r.id == rail_id)
                            .map(|r| r.rail_name.clone())
                            .unwrap_or_else(|| "rail".to_string());
                        if d.cancelled() && st.drag_undo_pushed {
                            st.undo();
                            st.status_msg = format!("Cancelled move of standalone rail({rname})");
                        } else if is_click && !st.drag_undo_pushed {
                            st.status_msg = format!(
                                "Selected standalone rail({rname}) · Drag to move · [W] Wire to connect · [Del] Delete"
                            );
                        } else {
                            st.status_msg = format!("Moved standalone rail({rname}) (Ctrl+S saves .mao & regenerates layout)");
                        }
                        st.drag_undo_pushed = false;
                        return;
                    }
                    st.dragging_unit.take();
                    if let Some(dragged) = st.dragging_part.take() {
                        if d.cancelled() && st.drag_undo_pushed {
                            st.undo();
                            st.status_msg = format!("Cancelled move of {dragged}");
                        } else if is_click && !st.drag_undo_pushed {
                            st.status_msg = format!("Selected {dragged} · Drag to move · [R] Rotate · [Del] Delete");
                        } else {
                            st.status_msg = format!("Moved {dragged} (Ctrl+S saves .mao & regenerates layout)");
                        }
                        st.drag_undo_pushed = false;
                        return;
                    }

                    if st.pan_active {
                        st.pan_active = false;
                        if !is_click {
                            if d.cancelled() {
                                st.pan = st.pan_start;
                            } else if d.dx.is_finite() && d.dy.is_finite() {
                                st.pan = [st.pan_start[0] + d.dx, st.pan_start[1] + d.dy];
                            }
                            return;
                        }
                    }

                    match st.tool {
                        CanvasTool::Wire => {
                            let started_here = st.wire_started_this_press;
                            st.wire_started_this_press = false;
                            let hit = st.hit_test_wire_target(d.x, d.y);
                            if !is_click {
                                // Drag-from-source-to-target gesture!
                                if let Some(end_target) = hit {
                                    if let Some(start_target) = st.wire_start.clone() {
                                        if !start_target.same_endpoint(&end_target) {
                                            st.cancel_wire();
                                            st.connect_wire_targets(start_target, end_target);
                                        }
                                    }
                                }
                            } else if !started_here {
                                // Click while already drawing a wire:
                                // - On Pin / Rail / Wire -> finish connection!
                                // - On empty canvas -> commit KiCad corner waypoint and keep drawing!
                                if let Some(end_target) = hit {
                                    if let Some(start_target) = st.wire_start.take() {
                                        st.wire_waypoints.clear();
                                        st.connect_wire_targets(start_target, end_target);
                                    }
                                } else if st.wire_start.is_some() {
                                    let (wx, wy) = st.screen_to_world(d.x, d.y);
                                    st.push_wire_waypoint(Point::new(snap_to_grid(wx), snap_to_grid(wy)));
                                }
                            }
                        }
                        CanvasTool::Label if is_click => {
                            if let Some((pin_ref, _)) = st.hit_test_pin(d.x, d.y) {
                                st.attach_label_to_pin(pin_ref);
                            } else if let Some(net_name) = st.hit_test_wire(d.x, d.y) {
                                st.rename_net_label(&net_name);
                            }
                        }
                        CanvasTool::Power if is_click => {
                            if let Some((pin_ref, _)) = st.hit_test_pin(d.x, d.y) {
                                st.attach_power_to_pin(pin_ref);
                            } else {
                                let (wx, wy) = st.screen_to_world(d.x, d.y);
                                let rail = st.active_power_rail.clone();
                                st.place_standalone_rail(&rail, wx, wy);
                            }
                        }
                        CanvasTool::Place if is_click => {
                            let (wx, wy) = st.screen_to_world(d.x, d.y);
                            st.place_part_at_world(wx, wy);
                        }
                        CanvasTool::NoConnect if is_click => {
                            if let Some((pin_ref, _)) = st.hit_test_pin(d.x, d.y) {
                                st.toggle_pin_no_connect(&pin_ref.part, &pin_ref.pin);
                            }
                        }
                        CanvasTool::Select | CanvasTool::Move if is_click => {
                            if let Some(rail_id) = st.hit_test_standalone_rail(d.x, d.y) {
                                st.selected_part = None;
                                st.selected_net = None;
                                st.selected_standalone_rail = Some(rail_id);
                                if let Some(sr) = st.standalone_rails.iter().find(|r| r.id == rail_id) {
                                    st.status_msg = format!(
                                        "Selected standalone rail({}) · [Ctrl+C] Copy · [W] Wire · [Del] Delete",
                                        sr.rail_name
                                    );
                                }
                                return;
                            }
                            if let Some((hit_part, unit_key)) = st.hit_test_symbol_unit(d.x, d.y) {
                                st.select_part_unit(Some(hit_part.clone()), Some(unit_key.clone()));
                                st.status_msg = format!("Selected {unit_key} ({hit_part}) · Drag to move · [R] Rotate · [Del] Delete");
                                return;
                            }
                            if let Some((rail_name, _)) = st.hit_test_rail_symbol(d.x, d.y) {
                                st.selected_part = None;
                                st.selected_standalone_rail = None;
                                st.selected_net = Some(rail_name.clone());
                                st.status_msg = format!("Selected rail '{rail_name}' · [Ctrl+C] Copy · [Del] Delete");
                                return;
                            }
                            if let Some(hit_net) = st.hit_test_wire(d.x, d.y) {
                                st.selected_part = None;
                                st.selected_standalone_rail = None;
                                st.selected_net = Some(hit_net.clone());
                                st.status_msg = format!("Selected net '{hit_net}' · [L] Relabel · [Del] Delete");
                                return;
                            }
                            if st.selected_part.is_some() || st.selected_net.is_some() || st.selected_standalone_rail.is_some() {
                                st.selected_part = None;
                                st.selected_net = None;
                                st.selected_standalone_rail = None;
                            }
                        }
                        _ => {}
                    }
                }
            }
        });

    stage = stage.child(overlay_layer).child(hud_pill);

    if let Some(err) = &s.load_error {
        stage = stage.child(
            el().absolute(20.0, 20.0)
                .padding(12.0)
                .radius(8.0)
                .fill(pal.badge_fail)
                .child(text(format!("Error: {err}")).font(mono(12.0)).color(Color::WHITE)),
        );
    }

    let mut center_col = col().grow(1.0).h_full();
    if let Some(qbar) = tool_quick_bar(s) {
        center_col = center_col.child(qbar);
    }
    center_col = center_col.child(stage);

    let body = row()
        .w_full()
        .min_h(0.0)
        .grow(1.0)
        .child(tool_rail(s))
        .child(center_col)
        .child(sidebar(s));

    let status_bar = row()
        .key("status-bar")
        .w_full()
        .h(26.0)
        .px(12.0)
        .items_center()
        .gap(12.0)
        .fill(pal.bg_panel)
        .border(1.0, pal.border)
        .child(
            text(if s.dirty {
                "● UNSAVED".to_string()
            } else {
                format!("● LIVE #{}", s.reload_count)
            })
            .font(mono_bold(10.0))
            .color(if s.dirty { pal.wire_hs } else { pal.wire_gnd }),
        )
        .child(text(s.file_path.display().to_string()).font(mono(10.0)).color(pal.txt_muted))
        .child(text("·").font(mono(10.0)).color(pal.txt_muted))
        .child(text(s.status_msg.clone()).font(mono(10.0)).color(pal.txt_primary).grow(1.0))
        .child(text("J2E Studio v0.1 · KiCad-Style Editor").font(mono(10.0)).color(pal.txt_muted));

    col()
        .key("root")
        .w_full()
        .h_full()
        .fill(pal.bg_app)
        .on_key_preview(|st: &mut StudioState, k, _| {
            if k.is_command('z') {
                st.undo();
                return true;
            }
            if k.is_command('y') {
                st.redo();
                return true;
            }
            if k.is_command('s') {
                st.save_to_disk();
                return true;
            }
            if !st.input_focused {
                if k.is_command('c') {
                    st.copy_selected();
                    return true;
                }
                if k.is_command('v') {
                    let target = if st.cursor_in_canvas {
                        Some(st.screen_to_world(st.cursor_screen[0], st.cursor_screen[1]))
                    } else {
                        None
                    };
                    st.paste_part(target);
                    return true;
                }
                if k.is_command('d') {
                    st.duplicate_selected();
                    return true;
                }
                if k.is_command('l') {
                    st.refresh_layout();
                    return true;
                }
            }
            if matches!(k.key, Key::Escape) {
                if st.dragging_part.take().is_some() || st.dragging_unit.take().is_some() || st.dragging_standalone_rail.take().is_some() {
                    if st.drag_undo_pushed {
                        st.undo();
                        st.drag_undo_pushed = false;
                    }
                    st.status_msg = "Move cancelled".to_string();
                } else if st.pan_active {
                    st.pan = st.pan_start;
                    st.pan_active = false;
                } else if st.wire_start.is_some() {
                    st.cancel_wire();
                    st.status_msg = "Wire cancelled".to_string();
                } else if st.tool != CanvasTool::Select {
                    st.set_tool(CanvasTool::Select);
                } else {
                    st.selected_part = None;
                    st.selected_unit = None;
                    st.selected_net = None;
                    st.selected_standalone_rail = None;
                }
                return true;
            }
            false
        })
        .on_key(|st: &mut StudioState, k, _| {
            if st.input_focused {
                return false;
            }
            match &k.key {
                Key::Backspace if st.tool == CanvasTool::Wire && st.wire_start.is_some() => {
                    st.pop_wire_waypoint();
                    true
                }
                Key::Delete | Key::Backspace => {
                    st.delete_selected();
                    true
                }
                Key::Text(t) if !k.mods.cmd && !k.mods.ctrl && !k.mods.alt => match t.as_str() {
                    "w" | "W" => {
                        st.set_tool(CanvasTool::Wire);
                        true
                    }
                    "m" | "M" => {
                        st.set_tool(CanvasTool::Move);
                        true
                    }
                    "r" | "R" => {
                        st.rotate_selected_part();
                        true
                    }
                    "l" | "L" => {
                        st.set_tool(CanvasTool::Label);
                        true
                    }
                    "p" | "P" => {
                        st.set_tool(CanvasTool::Power);
                        true
                    }
                    "a" | "A" => {
                        st.set_tool(CanvasTool::Place);
                        true
                    }
                    "x" | "X" => {
                        st.set_tool(CanvasTool::NoConnect);
                        true
                    }
                    "f" | "F" => {
                        st.fit_to_viewport();
                        true
                    }
                    "g" | "G" => {
                        st.show_grid = !st.show_grid;
                        true
                    }
                    " " | "/" if st.tool == CanvasTool::Wire => {
                        st.toggle_wire_posture();
                        true
                    }
                    _ => false,
                },
                _ => false,
            }
        })
        .child(header)
        .child(body)
        .child(status_bar)
}

fn poll(s: &mut StudioState, t: f64, _: &mut Tx) -> bool {
    if t - s.last_poll_t < 0.35 || s.dirty {
        return false;
    }
    s.last_poll_t = t;
    s.poll_external_changes()
}

fn init_state() -> StudioState {
    StudioState::load(resolve_input_path())
}

fn main() {
    rune::run(AppSpec {
        poll: Some(poll),
        ..AppSpec::new("J2E Studio", (1360.0, 860.0), init_state, view)
    });
}
