use std::fmt::Write;

use crate::scene::{Orientation, PinSide, PlacedSymbol, SchematicScene, SymbolKind};

fn esc(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

/// Render a `SchematicScene` to a standalone, crisp dark-blueprint SVG string.
pub fn render_svg(scene: &SchematicScene) -> String {
    let mut svg = String::with_capacity(8192);
    let w = scene.width;
    let h = scene.height;

    let _ = writeln!(
        svg,
        r##"<svg xmlns="http://www.w3.org/2000/svg" width="{w}" height="{h}" viewBox="0 0 {w} {h}">"##
    );
    let _ = writeln!(
        svg,
        r##"  <defs>
    <pattern id="grid" width="24" height="24" patternUnits="userSpaceOnUse">
      <path d="M 24 0 L 0 0 0 24" fill="none" stroke="#1e293b" stroke-width="0.7"/>
    </pattern>
    <style>
      .wire {{ fill: none; stroke: #38bdf8; stroke-width: 2; stroke-linecap: round; stroke-linejoin: round; }}
      .wire-hs {{ fill: none; stroke: #f59e0b; stroke-width: 2.2; stroke-linecap: round; stroke-linejoin: round; }}
      .wire-pwr {{ fill: none; stroke: #fb7185; stroke-width: 2; stroke-linecap: round; stroke-linejoin: round; }}
      .pin-line {{ stroke: #94a3b8; stroke-width: 1.8; stroke-linecap: round; }}
      .sym-body {{ fill: #0f172a; stroke: #e2e8f0; stroke-width: 2; }}
      .sym-passive {{ fill: none; stroke: #e2e8f0; stroke-width: 2; stroke-linecap: round; stroke-linejoin: round; }}
      .txt-ref {{ fill: #f8fafc; font-family: monospace; font-size: 12px; font-weight: bold; }}
      .txt-val {{ fill: #94a3b8; font-family: monospace; font-size: 10px; }}
      .txt-pin {{ fill: #cbd5e1; font-family: monospace; font-size: 9px; }}
      .txt-net {{ fill: #7dd3fc; font-family: monospace; font-size: 10px; }}
      .txt-rail {{ fill: #fda4af; font-family: monospace; font-size: 10px; font-weight: bold; }}
      .txt-gnd {{ fill: #86efac; font-family: monospace; font-size: 10px; font-weight: bold; }}
      .txt-title {{ fill: #e2e8f0; font-family: monospace; font-size: 14px; font-weight: bold; }}
      .txt-pin-num {{ fill: #64748b; font-family: monospace; font-size: 8px; }}
      .txt-unit {{ fill: #38bdf8; font-family: monospace; font-size: 9px; font-weight: bold; }}
      .pin-free {{ fill: #0b1120; stroke: #64748b; stroke-width: 1.3; }}
      .pin-nc {{ stroke: #f87171; stroke-width: 1.8; stroke-linecap: round; }}
    </style>
  </defs>"##
    );

    // Background + grid + border
    let _ = writeln!(
        svg,
        r##"  <rect width="{w}" height="{h}" fill="#0b1120"/>
  <rect width="{w}" height="{h}" fill="url(#grid)"/>
  <rect x="8" y="8" width="{}" height="{}" fill="none" stroke="#334155" stroke-width="1.5" rx="6"/>
  <text x="20" y="30" class="txt-title">J2E Schematic — {}</text>"##,
        w - 16.0,
        h - 16.0,
        esc(&scene.project)
    );

    // 1. Wires
    for wire in &scene.wires {
        if wire.points.len() < 2 {
            continue;
        }
        let pts: Vec<String> = wire
            .points
            .iter()
            .map(|p| format!("{:.1},{:.1}", p.x, p.y))
            .collect();
        let cls = if wire.is_power {
            "wire-pwr"
        } else if wire.is_high_speed {
            "wire-hs"
        } else {
            "wire"
        };
        let _ = writeln!(
            svg,
            r##"  <polyline class="{cls}" points="{}" data-net="{}"/>"##,
            pts.join(" "),
            esc(&wire.net)
        );
    }

    // 2. Junctions
    for j in &scene.junctions {
        let _ = writeln!(
            svg,
            r##"  <circle cx="{:.1}" cy="{:.1}" r="3.5" fill="#38bdf8"/>"##,
            j.pos.x, j.pos.y
        );
    }

    // 3. Rail & GND symbols
    for rs in &scene.rail_symbols {
        if rs.is_ground {
            let x = rs.pos.x;
            let y = rs.pos.y;
            let _ = writeln!(
                svg,
                r##"  <g class="gnd-sym">
    <line x1="{:.1}" y1="{:.1}" x2="{:.1}" y2="{:.1}" stroke="#86efac" stroke-width="2"/>
    <line x1="{:.1}" y1="{:.1}" x2="{:.1}" y2="{:.1}" stroke="#86efac" stroke-width="1.8"/>
    <line x1="{:.1}" y1="{:.1}" x2="{:.1}" y2="{:.1}" stroke="#86efac" stroke-width="1.6"/>
    <text x="{:.1}" y="{:.1}" text-anchor="middle" class="txt-gnd">{}</text>
  </g>"##,
                x - 9.0,
                y,
                x + 9.0,
                y,
                x - 6.0,
                y + 4.0,
                x + 6.0,
                y + 4.0,
                x - 3.0,
                y + 8.0,
                x + 3.0,
                y + 8.0,
                x,
                y + 20.0,
                esc(&rs.rail_name)
            );
        } else {
            let x = rs.pos.x;
            let y = rs.pos.y;
            let _ = writeln!(
                svg,
                r##"  <g class="pwr-sym">
    <polygon points="{:.1},{:.1} {:.1},{:.1} {:.1},{:.1}" fill="none" stroke="#fb7185" stroke-width="1.8"/>
    <text x="{:.1}" y="{:.1}" text-anchor="middle" class="txt-rail">{}</text>
  </g>"##,
                x,
                y - 8.0,
                x - 6.0,
                y,
                x + 6.0,
                y,
                x,
                y - 12.0,
                esc(&rs.rail_name)
            );
        }
    }

    // 4. Component symbols
    for sym in &scene.symbols {
        render_symbol(&mut svg, sym);
    }

    // 5. Net labels & flags
    for lbl in &scene.labels {
        if lbl.is_flag {
            let anchor = if lbl.align_right { "end" } else { "start" };
            let tx = if lbl.align_right {
                lbl.pos.x - 4.0
            } else {
                lbl.pos.x + 4.0
            };
            let _ = writeln!(
                svg,
                r##"  <text x="{:.1}" y="{:.1}" text-anchor="{anchor}" class="txt-net">[{}]</text>"##,
                tx,
                lbl.pos.y + 3.0,
                esc(&lbl.net)
            );
        } else {
            let _ = writeln!(
                svg,
                r##"  <text x="{:.1}" y="{:.1}" text-anchor="middle" class="txt-net">{}</text>"##,
                lbl.pos.x,
                lbl.pos.y,
                esc(&lbl.net)
            );
        }
    }

    let _ = writeln!(svg, "</svg>");
    svg
}

fn render_symbol(svg: &mut String, sym: &PlacedSymbol) {
    let r = sym.bounds;
    let cx = r.x + r.width / 2.0;
    let cy = r.y + r.height / 2.0;

    let unit_attr = if let Some(unit_id) = &sym.unit_id {
        format!(" data-unit=\"{}\"", esc(unit_id))
    } else {
        String::new()
    };

    let _ = writeln!(svg, r##"  <g data-part="{}"{}>"##, esc(&sym.refdes), unit_attr);

    // Draw pin stubs
    for pin in &sym.pins {
        let _ = writeln!(
            svg,
            r##"    <line class="pin-line" x1="{:.1}" y1="{:.1}" x2="{:.1}" y2="{:.1}"/>"##,
            pin.body_pt.x, pin.body_pt.y, pin.tip_pt.x, pin.tip_pt.y
        );

        if pin.is_no_connect {
            let x = pin.tip_pt.x;
            let y = pin.tip_pt.y;
            let _ = writeln!(
                svg,
                r##"    <line class="pin-nc" x1="{:.1}" y1="{:.1}" x2="{:.1}" y2="{:.1}"/>
    <line class="pin-nc" x1="{:.1}" y1="{:.1}" x2="{:.1}" y2="{:.1}"/>"##,
                x - 3.5, y - 3.5, x + 3.5, y + 3.5,
                x - 3.5, y + 3.5, x + 3.5, y - 3.5
            );
        } else if !pin.connected {
            let _ = writeln!(
                svg,
                r##"    <circle class="pin-free" cx="{:.1}" cy="{:.1}" r="2.6"/>"##,
                pin.tip_pt.x, pin.tip_pt.y
            );
        }

        // Render physical pin number badge
        if let Some(num) = &pin.number {
            if num != &pin.name {
                let (bx, by, anchor) = match pin.side {
                    PinSide::Left => (pin.body_pt.x - 4.0, pin.body_pt.y - 3.0, "end"),
                    PinSide::Right => (pin.body_pt.x + 4.0, pin.body_pt.y - 3.0, "start"),
                    PinSide::Top => (pin.body_pt.x + 4.0, pin.body_pt.y - 4.0, "start"),
                    PinSide::Bottom => (pin.body_pt.x + 4.0, pin.body_pt.y + 10.0, "start"),
                };
                let _ = writeln!(
                    svg,
                    r##"    <text x="{:.1}" y="{:.1}" text-anchor="{anchor}" class="txt-pin-num">{}</text>"##,
                    bx,
                    by,
                    esc(num)
                );
            }
        }
    }

    // Draw body archetype
    match sym.kind {
        SymbolKind::Resistor => {
            if sym.orientation == Orientation::Horizontal {
                let _ = writeln!(
                    svg,
                    r##"    <rect class="sym-body" x="{:.1}" y="{:.1}" width="{:.1}" height="{:.1}" rx="2"/>"##,
                    r.x + 4.0,
                    r.y + 6.0,
                    r.width - 8.0,
                    r.height - 12.0
                );
            } else {
                let _ = writeln!(
                    svg,
                    r##"    <rect class="sym-body" x="{:.1}" y="{:.1}" width="{:.1}" height="{:.1}" rx="2"/>"##,
                    r.x + 8.0,
                    r.y + 4.0,
                    r.width - 16.0,
                    r.height - 8.0
                );
            }
        }
        SymbolKind::Capacitor => {
            if sym.orientation == Orientation::Vertical {
                let _ = writeln!(
                    svg,
                    r##"    <line class="sym-passive" x1="{:.1}" y1="{:.1}" x2="{:.1}" y2="{:.1}"/>
    <line class="sym-passive" x1="{:.1}" y1="{:.1}" x2="{:.1}" y2="{:.1}"/>
    <line class="sym-passive" x1="{:.1}" y1="{:.1}" x2="{:.1}" y2="{:.1}"/>
    <line class="sym-passive" x1="{:.1}" y1="{:.1}" x2="{:.1}" y2="{:.1}"/>"##,
                    cx,
                    r.y,
                    cx,
                    cy - 4.0,
                    r.x + 4.0,
                    cy - 4.0,
                    r.right() - 4.0,
                    cy - 4.0,
                    r.x + 4.0,
                    cy + 4.0,
                    r.right() - 4.0,
                    cy + 4.0,
                    cx,
                    cy + 4.0,
                    cx,
                    r.bottom()
                );
            } else {
                let _ = writeln!(
                    svg,
                    r##"    <line class="sym-passive" x1="{:.1}" y1="{:.1}" x2="{:.1}" y2="{:.1}"/>
    <line class="sym-passive" x1="{:.1}" y1="{:.1}" x2="{:.1}" y2="{:.1}"/>
    <line class="sym-passive" x1="{:.1}" y1="{:.1}" x2="{:.1}" y2="{:.1}"/>
    <line class="sym-passive" x1="{:.1}" y1="{:.1}" x2="{:.1}" y2="{:.1}"/>"##,
                    r.x,
                    cy,
                    cx - 4.0,
                    cy,
                    cx - 4.0,
                    r.y + 4.0,
                    cx - 4.0,
                    r.bottom() - 4.0,
                    cx + 4.0,
                    r.y + 4.0,
                    cx + 4.0,
                    r.bottom() - 4.0,
                    cx + 4.0,
                    cy,
                    r.right(),
                    cy
                );
            }
        }
        SymbolKind::Inductor => {
            // 3 coils
            let x0 = r.x;
            let seg = r.width / 3.0;
            let _ = writeln!(
                svg,
                r##"    <path class="sym-passive" d="M {:.1} {:.1} A {:.1} {:.1} 0 0 1 {:.1} {:.1} A {:.1} {:.1} 0 0 1 {:.1} {:.1} A {:.1} {:.1} 0 0 1 {:.1} {:.1}"/>"##,
                x0,
                cy,
                seg / 2.0,
                seg / 2.0,
                x0 + seg,
                cy,
                seg / 2.0,
                seg / 2.0,
                x0 + 2.0 * seg,
                cy,
                seg / 2.0,
                seg / 2.0,
                r.right(),
                cy
            );
        }
        SymbolKind::Diode | SymbolKind::Led => {
            if sym.orientation == Orientation::Vertical {
                let _ = writeln!(
                    svg,
                    r##"    <polygon class="sym-body" points="{:.1},{:.1} {:.1},{:.1} {:.1},{:.1}"/>
    <line class="sym-passive" x1="{:.1}" y1="{:.1}" x2="{:.1}" y2="{:.1}"/>"##,
                    cx - 10.0,
                    r.y + 10.0,
                    cx + 10.0,
                    r.y + 10.0,
                    cx,
                    r.bottom() - 10.0,
                    cx - 10.0,
                    r.bottom() - 10.0,
                    cx + 10.0,
                    r.bottom() - 10.0
                );
            } else {
                let _ = writeln!(
                    svg,
                    r##"    <polygon class="sym-body" points="{:.1},{:.1} {:.1},{:.1} {:.1},{:.1}"/>
    <line class="sym-passive" x1="{:.1}" y1="{:.1}" x2="{:.1}" y2="{:.1}"/>"##,
                    r.x + 12.0,
                    cy - 9.0,
                    r.x + 12.0,
                    cy + 9.0,
                    r.right() - 12.0,
                    cy,
                    r.right() - 12.0,
                    cy - 9.0,
                    r.right() - 12.0,
                    cy + 9.0
                );
            }
        }
        _ => {
            // IC Box / Connector / MOSFET
            let _ = writeln!(
                svg,
                r##"    <rect class="sym-body" x="{:.1}" y="{:.1}" width="{:.1}" height="{:.1}" rx="4"/>"##,
                r.x, r.y, r.width, r.height
            );

            // Draw header strip if unit_title exists and no Top pins
            if let Some(title) = &sym.unit_title {
                if !sym.pins.iter().any(|p| p.side == PinSide::Top) {
                    let _ = writeln!(
                        svg,
                        r##"    <rect x="{:.1}" y="{:.1}" width="{:.1}" height="17.0" fill="#1e293b" rx="2"/>
    <text x="{:.1}" y="{:.1}" text-anchor="middle" class="txt-unit">{}</text>"##,
                        r.x,
                        r.y,
                        r.width,
                        cx,
                        r.y + 12.0,
                        esc(title)
                    );
                }
            }

            // Draw pin labels inside IC/Connector box
            for pin in &sym.pins {
                let (tx, ty, anchor) = match pin.side {
                    PinSide::Left => (pin.body_pt.x + 5.0, pin.body_pt.y + 3.0, "start"),
                    PinSide::Right => (pin.body_pt.x - 5.0, pin.body_pt.y + 3.0, "end"),
                    PinSide::Top => (pin.body_pt.x, pin.body_pt.y + 11.0, "middle"),
                    PinSide::Bottom => (pin.body_pt.x, pin.body_pt.y - 4.0, "middle"),
                };
                let _ = writeln!(
                    svg,
                    r##"    <text x="{:.1}" y="{:.1}" text-anchor="{anchor}" class="txt-pin">{}</text>"##,
                    tx,
                    ty,
                    esc(&pin.name)
                );
            }
        }
    }

    // Refdes & Value labels
    let (label_x, ref_y, val_y, anchor) = if sym.orientation == Orientation::Vertical {
        (r.right() + 6.0, cy - 2.0, cy + 11.0, "start")
    } else if matches!(sym.kind, SymbolKind::IcBox | SymbolKind::Connector) {
        (cx, r.y - 24.0, r.y - 10.0, "middle")
    } else {
        (cx, r.y - 8.0, r.bottom() + 13.0, "middle")
    };

    let display_refdes = sym.display_refdes();
    let has_top_pins = sym.pins.iter().any(|p| p.side == PinSide::Top);

    if let Some(title) = &sym.unit_title {
        if has_top_pins {
            let _ = writeln!(
                svg,
                r##"    <text x="{:.1}" y="{:.1}" text-anchor="{anchor}" class="txt-unit">{}</text>"##,
                label_x,
                ref_y - 14.0,
                esc(title)
            );
        }
    }

    let _ = writeln!(
        svg,
        r##"    <text x="{:.1}" y="{:.1}" text-anchor="{anchor}" class="txt-ref">{}</text>"##,
        label_x,
        ref_y,
        esc(display_refdes)
    );
    if let Some(val) = &sym.value {
        let _ = writeln!(
            svg,
            r##"    <text x="{:.1}" y="{:.1}" text-anchor="{anchor}" class="txt-val">{}</text>"##,
            label_x,
            val_y,
            esc(val)
        );
    }

    let _ = writeln!(svg, "  </g>");
}
