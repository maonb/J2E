use std::collections::HashMap;

use j2e_core::ast::PartDef;
use j2e_core::netlist::{Netlist, PinRef};

use crate::scene::{Orientation, PinSide, PlacedPin, PlacedSymbol, Point, Rect, SymbolKind};

pub const PIN_LEN: f64 = 18.0;
pub const PIN_PITCH: f64 = 24.0;

#[derive(Debug, Clone)]
pub struct SymbolTemplate {
    pub refdes: String,
    pub value: Option<String>,
    pub role: Option<String>,
    pub kind: SymbolKind,
    pub orientation: Orientation,
    pub body_width: f64,
    pub body_height: f64,
    /// Local pin definitions relative to top-left of body `(0, 0)`.
    pub local_pins: Vec<(String, PinSide, Point, Point)>,
}

impl SymbolTemplate {
    /// Extra horizontal clearance needed on the right for Refdes/Value text on vertical passives.
    pub fn label_right_clearance(&self) -> f64 {
        if self.orientation == Orientation::Vertical {
            let max_chars = self
                .refdes
                .len()
                .max(self.value.as_deref().map_or(0, str::len))
                .min(16);
            (max_chars as f64 * 6.8 + 14.0).max(48.0)
        } else {
            0.0
        }
    }

    /// Extra vertical clearance above body for top pins, power rail symbols, and Refdes/Value text.
    pub fn clearance_top(&self) -> f64 {
        let has_top = self.local_pins.iter().any(|p| p.1 == PinSide::Top);
        let pin_and_rail = if has_top { PIN_LEN + 40.0 } else { 0.0 };
        let label_h = match self.kind {
            SymbolKind::IcBox | SymbolKind::Connector => 38.0,
            _ if self.orientation == Orientation::Horizontal => 24.0,
            _ => 8.0,
        };
        pin_and_rail.max(label_h)
    }

    /// Extra vertical clearance below body for bottom pins, GND symbols, and Value text.
    pub fn clearance_bottom(&self) -> f64 {
        let has_bottom = self.local_pins.iter().any(|p| p.1 == PinSide::Bottom);
        let pin_and_rail = if has_bottom { PIN_LEN + 36.0 } else { 0.0 };
        let label_h = if self.orientation == Orientation::Horizontal
            && !matches!(self.kind, SymbolKind::IcBox | SymbolKind::Connector)
        {
            22.0
        } else {
            8.0
        };
        pin_and_rail.max(label_h)
    }

    /// Total bounding box width including pin stubs and side label clearance.
    pub fn total_width(&self) -> f64 {
        let has_left = self.local_pins.iter().any(|p| p.1 == PinSide::Left);
        let has_right = self.local_pins.iter().any(|p| p.1 == PinSide::Right);
        self.body_width
            + if has_left { PIN_LEN } else { 0.0 }
            + if has_right { PIN_LEN } else { 0.0 }
            + self.label_right_clearance()
    }

    /// Total bounding box height including pin stubs, rail symbols, and label clearance.
    pub fn total_height(&self) -> f64 {
        self.body_height + self.clearance_top() + self.clearance_bottom()
    }

    /// Instantiate this template with body top-left placed at `(bx, by)`.
    pub fn instantiate(&self, bx: f64, by: f64) -> PlacedSymbol {
        let pins = self
            .local_pins
            .iter()
            .map(|(name, side, body_local, tip_local)| PlacedPin {
                name: name.clone(),
                side: *side,
                body_pt: Point::new(bx + body_local.x, by + body_local.y),
                tip_pt: Point::new(bx + tip_local.x, by + tip_local.y),
            })
            .collect();

        PlacedSymbol {
            refdes: self.refdes.clone(),
            value: self.value.clone(),
            role: self.role.clone(),
            kind: self.kind,
            orientation: self.orientation,
            bounds: Rect {
                x: bx,
                y: by,
                width: self.body_width,
                height: self.body_height,
            },
            pins,
        }
    }
}

pub fn infer_symbol_kind(refdes: &str, part: &PartDef) -> SymbolKind {
    if let Some(t) = part.part_type.as_deref() {
        match t.to_lowercase().as_str() {
            "res" | "resistor" => return SymbolKind::Resistor,
            "cap" | "capacitor" => return SymbolKind::Capacitor,
            "ind" | "inductor" => return SymbolKind::Inductor,
            "diode" | "diode_schottky" | "schottky" => return SymbolKind::Diode,
            "led" => return SymbolKind::Led,
            "mosfet" | "nfet" | "pfet" | "bjt" => return SymbolKind::Mosfet,
            "conn" | "connector" => return SymbolKind::Connector,
            "ic" | "mcu" | "fpga" | "sram" => return SymbolKind::IcBox,
            _ => {}
        }
    }
    let prefix: String = refdes.chars().take_while(|c| c.is_ascii_alphabetic()).collect();
    match prefix.as_str() {
        "R" => SymbolKind::Resistor,
        "C" => SymbolKind::Capacitor,
        "L" => SymbolKind::Inductor,
        "D" => SymbolKind::Diode,
        "Q" => SymbolKind::Mosfet,
        "J" | "P" => SymbolKind::Connector,
        _ => SymbolKind::IcBox,
    }
}

fn is_ground_pin(pin_name: &str, pin_rail: Option<(&str, bool)>) -> bool {
    if let Some((_, is_ref)) = pin_rail {
        if is_ref {
            return true;
        }
    }
    let up = pin_name.to_uppercase();
    up.starts_with("GND") || up.starts_with("VSS") || up == "EPAD" || up == "PGND" || up == "AGND"
}

fn is_power_pin(pin_name: &str, pin_rail: Option<(&str, bool)>) -> bool {
    if let Some((_, is_ref)) = pin_rail {
        if !is_ref {
            return true;
        }
    }
    let up = pin_name.to_uppercase();
    up.starts_with("VCC")
        || up.starts_with("VDD")
        || up.starts_with("VIN")
        || up.starts_with("VBUS")
        || up.starts_with("VBAT")
}

fn is_input_like_pin(pin_name: &str) -> bool {
    let up = pin_name.to_uppercase();
    up.contains("IN")
        || up.contains("EN")
        || up.contains("CLK")
        || up.contains("RST")
        || up.contains("RX")
        || up.contains("DP")
        || up.contains("DN")
        || up.contains("VSENSE")
        || up.contains("FB")
        || up.contains("COMP")
        || up.contains("SS")
        || up.contains("BOOT")
}

fn resolve_pins(refdes: &str, part: &PartDef, netlist: &Netlist) -> (Vec<String>, usize) {
    let mut connected: Vec<String> = Vec::new();
    for net in netlist.nets.values() {
        for p in &net.pins {
            if p.part == refdes && !connected.contains(&p.pin) {
                connected.push(p.pin.clone());
            }
        }
    }

    // For large ICs (> 16 declared pins), prune unconnected NC pins so the symbol stays compact and readable.
    if part.pins.len() > 16 && !connected.is_empty() {
        let mut ordered = Vec::new();
        for p in &part.pins {
            if connected.contains(p) && !ordered.contains(p) {
                ordered.push(p.clone());
            }
        }
        for p in &connected {
            if !ordered.contains(p) {
                ordered.push(p.clone());
            }
        }
        let nc_count = part.pins.len().saturating_sub(ordered.len());
        return (ordered, nc_count);
    }

    let mut pins = Vec::new();
    if !part.pins.is_empty() {
        pins.extend(part.pins.iter().cloned());
    }
    for p in connected {
        if !pins.contains(&p) {
            pins.push(p);
        }
    }
    if pins.is_empty() {
        pins.push("1".to_string());
        pins.push("2".to_string());
    }
    (pins, 0)
}

/// Build a sized `SymbolTemplate` for a part using netlist context and optional neighbor direction hints.
/// `pin_side_hints` maps `pin_name -> PinSide` (Left/Right) computed from placed neighbor ranks.
pub fn build_symbol_template(
    refdes: &str,
    part: &PartDef,
    netlist: &Netlist,
    pin_rail_map: &HashMap<PinRef, (String, bool)>,
    pin_side_hints: &HashMap<String, PinSide>,
) -> SymbolTemplate {
    let kind = infer_symbol_kind(refdes, part);
    let (pins, nc_count) = resolve_pins(refdes, part, netlist);
    let role_with_nc = if nc_count > 0 {
        match &part.role {
            Some(r) => Some(format!("{r} (+{nc_count} NC)")),
            None => Some(format!("+{nc_count} NC")),
        }
    } else {
        part.role.clone()
    };

    let is_two_pin_passive = matches!(
        kind,
        SymbolKind::Resistor
            | SymbolKind::Capacitor
            | SymbolKind::Inductor
            | SymbolKind::Diode
            | SymbolKind::Led
    ) && pins.len() == 2;

    if is_two_pin_passive {
        let p0_rail = pin_rail_map
            .get(&PinRef {
                part: refdes.to_string(),
                pin: pins[0].clone(),
            })
            .map(|(n, r)| (n.as_str(), *r));
        let p1_rail = pin_rail_map
            .get(&PinRef {
                part: refdes.to_string(),
                pin: pins[1].clone(),
            })
            .map(|(n, r)| (n.as_str(), *r));

        let p0_is_gnd = matches!(p0_rail, Some((_, true)));
        let p1_is_gnd = matches!(p1_rail, Some((_, true)));
        let should_be_vertical = p0_is_gnd || p1_is_gnd || kind == SymbolKind::Capacitor;

        if should_be_vertical {
            let (bw, bh) = (32.0, 44.0);
            let cx = bw / 2.0;
            // Put GND pin on Bottom, non-GND pin on Top
            let (top_pin, bot_pin) = if p0_is_gnd && !p1_is_gnd {
                (pins[1].clone(), pins[0].clone())
            } else {
                (pins[0].clone(), pins[1].clone())
            };
            let local_pins = vec![
                (
                    top_pin,
                    PinSide::Top,
                    Point::new(cx, 0.0),
                    Point::new(cx, -PIN_LEN),
                ),
                (
                    bot_pin,
                    PinSide::Bottom,
                    Point::new(cx, bh),
                    Point::new(cx, bh + PIN_LEN),
                ),
            ];
            return SymbolTemplate {
                refdes: refdes.to_string(),
                value: part.val.clone(),
                role: part.role.clone(),
                kind,
                orientation: Orientation::Vertical,
                body_width: bw,
                body_height: bh,
                local_pins,
            };
        } else {
            let (bw, bh) = (56.0, 28.0);
            let cy = bh / 2.0;
            let local_pins = vec![
                (
                    pins[0].clone(),
                    PinSide::Left,
                    Point::new(0.0, cy),
                    Point::new(-PIN_LEN, cy),
                ),
                (
                    pins[1].clone(),
                    PinSide::Right,
                    Point::new(bw, cy),
                    Point::new(bw + PIN_LEN, cy),
                ),
            ];
            return SymbolTemplate {
                refdes: refdes.to_string(),
                value: part.val.clone(),
                role: part.role.clone(),
                kind,
                orientation: Orientation::Horizontal,
                body_width: bw,
                body_height: bh,
                local_pins,
            };
        }
    }

    // Multi-pin IC / Connector / MOSFET box: classify pins into Top (power), Bottom (GND), Left, Right.
    let mut top_pins = Vec::new();
    let mut bot_pins = Vec::new();
    let mut left_pins = Vec::new();
    let mut right_pins = Vec::new();

    for p in &pins {
        let rail = pin_rail_map
            .get(&PinRef {
                part: refdes.to_string(),
                pin: p.clone(),
            })
            .map(|(n, r)| (n.as_str(), *r));

        if is_ground_pin(p, rail) {
            if bot_pins.len() < 5 {
                bot_pins.push(p.clone());
            } else {
                left_pins.push(p.clone());
            }
        } else if is_power_pin(p, rail) {
            if top_pins.len() < 5 {
                top_pins.push(p.clone());
            } else {
                left_pins.push(p.clone());
            }
        } else if let Some(&hint_side) = pin_side_hints.get(p) {
            match hint_side {
                PinSide::Left => left_pins.push(p.clone()),
                _ => right_pins.push(p.clone()),
            }
        } else if kind == SymbolKind::Connector {
            right_pins.push(p.clone());
        } else if is_input_like_pin(p) {
            left_pins.push(p.clone());
        } else {
            right_pins.push(p.clone());
        }
    }

    // Balance Left/Right only when no neighbor hints forced a specific side.
    if kind != SymbolKind::Connector
        && pin_side_hints.is_empty()
        && left_pins.is_empty()
        && right_pins.len() >= 4
    {
        let split = right_pins.len() / 2;
        left_pins = right_pins.drain(..split).collect();
    }

    let max_lr = left_pins.len().max(right_pins.len()).max(2);
    let max_tb = top_pins.len().max(bot_pins.len());

    // Size IC/Connector body wide enough that Left & Right pin names never collide in the middle.
    let max_left_chars = left_pins.iter().map(|p| p.len().min(16)).max().unwrap_or(0);
    let max_right_chars = right_pins.iter().map(|p| p.len().min(16)).max().unwrap_or(0);
    let lr_text_width = (max_left_chars + max_right_chars) as f64 * 6.5 + 36.0;
    let role_width = role_with_nc
        .as_deref()
        .map_or(0.0, |r| r.len().min(26) as f64 * 6.2 + 20.0);
    let body_width = ((max_tb as f64 + 1.0) * 64.0)
        .max(lr_text_width)
        .max(role_width)
        .max(164.0);

    let top_inset = if top_pins.is_empty() { 28.0 } else { 38.0 };
    let bot_inset = if bot_pins.is_empty() { 20.0 } else { 32.0 };
    let body_height = (top_inset + ((max_lr.saturating_sub(1)) as f64) * PIN_PITCH + bot_inset).max(88.0);

    let mut local_pins = Vec::new();

    for (i, p) in left_pins.iter().enumerate() {
        let y = top_inset + (i as f64) * PIN_PITCH;
        local_pins.push((
            p.clone(),
            PinSide::Left,
            Point::new(0.0, y),
            Point::new(-PIN_LEN, y),
        ));
    }
    for (i, p) in right_pins.iter().enumerate() {
        let y = top_inset + (i as f64) * PIN_PITCH;
        local_pins.push((
            p.clone(),
            PinSide::Right,
            Point::new(body_width, y),
            Point::new(body_width + PIN_LEN, y),
        ));
    }
    for (i, p) in top_pins.iter().enumerate() {
        let step = body_width / (top_pins.len() as f64 + 1.0);
        let x = step * (i as f64 + 1.0);
        local_pins.push((
            p.clone(),
            PinSide::Top,
            Point::new(x, 0.0),
            Point::new(x, -PIN_LEN),
        ));
    }
    for (i, p) in bot_pins.iter().enumerate() {
        let step = body_width / (bot_pins.len() as f64 + 1.0);
        let x = step * (i as f64 + 1.0);
        local_pins.push((
            p.clone(),
            PinSide::Bottom,
            Point::new(x, body_height),
            Point::new(x, body_height + PIN_LEN),
        ));
    }

    SymbolTemplate {
        refdes: refdes.to_string(),
        value: part.val.clone(),
        role: role_with_nc,
        kind,
        orientation: Orientation::Horizontal,
        body_width,
        body_height,
        local_pins,
    }
}
