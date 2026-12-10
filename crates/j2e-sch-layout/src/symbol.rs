use std::collections::{BTreeMap, HashMap};

use j2e_core::ast::PartDef;
use j2e_core::netlist::{Netlist, PinRef};

use crate::scene::{Orientation, PinSide, PlacedPin, PlacedSymbol, Point, Rect, SymbolKind};
use crate::LayoutOptions;

pub const PIN_LEN: f64 = 18.0;
pub const PIN_PITCH: f64 = 24.0;

#[derive(Debug, Clone)]
pub struct LocalPin {
    pub name: String,
    pub number: Option<String>,
    pub side: PinSide,
    pub body_pt: Point,
    pub tip_pt: Point,
    pub connected: bool,
    pub is_no_connect: bool,
}

#[derive(Debug, Clone)]
pub struct SymbolTemplate {
    pub refdes: String,
    pub value: Option<String>,
    pub role: Option<String>,
    pub kind: SymbolKind,
    pub orientation: Orientation,
    pub body_width: f64,
    pub body_height: f64,
    pub unit_id: Option<String>,
    pub unit_title: Option<String>,
    pub local_pins: Vec<LocalPin>,
}

impl SymbolTemplate {
    pub fn override_key(&self) -> &str {
        self.unit_id.as_deref().unwrap_or(&self.refdes)
    }

    /// Extra horizontal clearance needed on the right for Refdes/Value text on vertical passives.
    pub fn label_right_clearance(&self) -> f64 {
        if self.orientation == Orientation::Vertical {
            let max_chars = self
                .override_key()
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
        let has_top = self.local_pins.iter().any(|p| p.side == PinSide::Top);
        let pin_and_rail = if has_top { PIN_LEN + 40.0 } else { 0.0 };
        let label_h = if matches!(self.kind, SymbolKind::IcBox | SymbolKind::Connector)
            && self.unit_title.is_some()
        {
            44.0
        } else {
            match self.kind {
                SymbolKind::IcBox | SymbolKind::Connector => 38.0,
                _ if self.orientation == Orientation::Horizontal => 24.0,
                _ => 8.0,
            }
        };
        pin_and_rail.max(label_h)
    }

    /// Extra vertical clearance below body for bottom pins, GND symbols, and Value text.
    pub fn clearance_bottom(&self) -> f64 {
        let has_bottom = self.local_pins.iter().any(|p| p.side == PinSide::Bottom);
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
        let has_left = self.local_pins.iter().any(|p| p.side == PinSide::Left);
        let has_right = self.local_pins.iter().any(|p| p.side == PinSide::Right);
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
            .map(|p| PlacedPin {
                name: p.name.clone(),
                number: p.number.clone(),
                side: p.side,
                body_pt: Point::new(bx + p.body_pt.x, by + p.body_pt.y),
                tip_pt: Point::new(bx + p.tip_pt.x, by + p.tip_pt.y),
                connected: p.connected,
                is_no_connect: p.is_no_connect,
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
            unit_id: self.unit_id.clone(),
            unit_title: self.unit_title.clone(),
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

#[derive(Debug, Clone)]
struct ResolvedTemplatePin {
    name: String,
    number: Option<String>,
    unit: u32,
    unit_title: Option<String>,
    preferred_side: Option<PinSide>,
    elec_type: Option<j2e_parts::PinElecType>,
    connected: bool,
    is_no_connect: bool,
}

fn resolve_pins(
    refdes: &str,
    part: &PartDef,
    netlist: &Netlist,
    resolved_part: Option<&j2e_parts::ResolvedPart>,
    options: &LayoutOptions,
) -> (Vec<ResolvedTemplatePin>, usize) {
    let mut connected_pins: Vec<String> = Vec::new();
    for net in netlist.nets.values() {
        for p in &net.pins {
            if p.part == refdes && !connected_pins.contains(&p.pin) {
                connected_pins.push(p.pin.clone());
            }
        }
    }

    let mut all_pins: Vec<ResolvedTemplatePin> = Vec::new();

    let use_merged_logic = resolved_part.is_none_or(|rp| rp.pins.is_empty());

    if use_merged_logic {
        let mut merged: Vec<String> = Vec::new();
        for p in &part.pins {
            if !merged.contains(p) {
                merged.push(p.clone());
            }
        }
        for nc in &part.no_connect {
            if !merged.contains(nc) {
                merged.push(nc.clone());
            }
        }
        for c in &connected_pins {
            if !merged.contains(c) {
                merged.push(c.clone());
            }
        }
        if merged.is_empty() {
            merged.push("1".to_string());
            merged.push("2".to_string());
        }

        for name in merged {
            let is_conn = connected_pins.contains(&name);
            let is_nc = part.no_connect.contains(&name);
            all_pins.push(ResolvedTemplatePin {
                name,
                number: None,
                unit: 1,
                unit_title: None,
                preferred_side: None,
                elec_type: None,
                connected: is_conn,
                is_no_connect: is_nc,
            });
        }
    } else if let Some(rp) = resolved_part {
        let mut matched_part_pins: Vec<String> = Vec::new();

        for rpin in &rp.pins {
            let pin_name = rpin.name.clone();
            
            // Find matching connected pin
            let matching_conn = connected_pins.iter().find(|c| rpin.matches(c));
            
            // Prefer exact rpin.name if present in connected_pins, else the matching connected string c
            let final_name = if connected_pins.contains(&pin_name) {
                pin_name.clone()
            } else if let Some(c) = matching_conn {
                c.clone()
            } else {
                pin_name.clone()
            };

            let is_no_connect = part
                .no_connect
                .iter()
                .any(|nc| rpin.matches(nc) || nc == &pin_name);

            let preferred_side = rpin.preferred_side.as_deref().map(|s| match s {
                "left" => PinSide::Left,
                "right" => PinSide::Right,
                "top" => PinSide::Top,
                "bottom" => PinSide::Bottom,
                _ => PinSide::Right,
            });

            all_pins.push(ResolvedTemplatePin {
                name: final_name,
                number: Some(rpin.number.clone()),
                unit: rpin.unit.max(1),
                unit_title: rpin.unit_title.clone(),
                preferred_side,
                elec_type: Some(rpin.elec_type),
                connected: matching_conn.is_some(),
                is_no_connect,
            });

            // Track which part.pins were matched
            if let Some(p) = part.pins.iter().find(|p| rpin.matches(p)) {
                matched_part_pins.push(p.clone());
            }
        }

        // Append unmatched part.pins
        for p in &part.pins {
            if !matched_part_pins.contains(p) {
                all_pins.push(ResolvedTemplatePin {
                    name: p.clone(),
                    number: None,
                    unit: 1,
                    unit_title: None,
                    preferred_side: None,
                    elec_type: None,
                    connected: connected_pins.contains(p),
                    is_no_connect: part.no_connect.contains(p),
                });
            }
        }

        // Append unmatched no_connect pins
        for nc in &part.no_connect {
            let is_matched = all_pins.iter().any(|p| p.name == *nc || p.number.as_deref() == Some(nc.as_str()));
            if !is_matched {
                all_pins.push(ResolvedTemplatePin {
                    name: nc.clone(),
                    number: None,
                    unit: 1,
                    unit_title: None,
                    preferred_side: None,
                    elec_type: None,
                    connected: connected_pins.contains(nc),
                    is_no_connect: true,
                });
            }
        }

        // Append unmatched connected pins
        for c in &connected_pins {
            let is_matched = all_pins.iter().any(|p| p.name == *c || p.number.as_deref() == Some(c.as_str()));
            if !is_matched {
                all_pins.push(ResolvedTemplatePin {
                    name: c.clone(),
                    number: None,
                    unit: 1,
                    unit_title: None,
                    preferred_side: None,
                    elec_type: None,
                    connected: true,
                    is_no_connect: false,
                });
            }
        }
    }

    let total = all_pins.len();
    let folded_count;
    if options.fold_unconnected_pins && total > 16 && all_pins.iter().any(|p| p.connected) {
        let kept: Vec<ResolvedTemplatePin> = all_pins
            .into_iter()
            .filter(|p| p.connected || p.is_no_connect)
            .collect();
        folded_count = total - kept.len();
        all_pins = kept;
    } else {
        folded_count = 0;
    }

    (all_pins, folded_count)
}

fn unit_suffix(idx: usize) -> String {
    if idx < 26 {
        ((b'A' + idx as u8) as char).to_string()
    } else {
        format!("U{}", idx + 1)
    }
}

fn is_power_system_pin(pin: &ResolvedTemplatePin) -> bool {
    let up = pin.name.to_uppercase();
    if is_ground_pin(&pin.name, None) || is_power_pin(&pin.name, None) {
        return true;
    }
    if let Some(et) = pin.elec_type {
        if matches!(et, j2e_parts::PinElecType::PowerIn | j2e_parts::PinElecType::PowerOut) {
            return true;
        }
    }
    let keywords = [
        "CLK", "XTAL", "OSC", "RST", "NRST", "RESET", "BOOT", "SWD", "JTAG", "TCK", "TMS", "TDI",
        "TDO", "VREF", "AVDD", "AVSS", "EPAD",
    ];
    for kw in keywords {
        if up == kw || up.contains(kw) {
            return true;
        }
    }
    up == "NC" || up.starts_with("NC_")
}

/// Per-unit metadata for a box symbol template.
struct BoxMeta {
    role: Option<String>,
    unit_id: Option<String>,
    unit_title: Option<String>,
    folded_count: usize,
    is_first_unit: bool,
}

fn build_box_template(
    refdes: &str,
    part: &PartDef,
    kind: SymbolKind,
    meta: BoxMeta,
    pins: &[ResolvedTemplatePin],
    pin_rail_map: &HashMap<PinRef, (String, bool)>,
    pin_side_hints: &HashMap<String, PinSide>,
) -> SymbolTemplate {
    let BoxMeta {
        role,
        unit_id,
        unit_title,
        folded_count,
        is_first_unit,
    } = meta;
    let mut top_pins: Vec<&ResolvedTemplatePin> = Vec::new();
    let mut bot_pins: Vec<&ResolvedTemplatePin> = Vec::new();
    let mut left_pins: Vec<&ResolvedTemplatePin> = Vec::new();
    let mut right_pins: Vec<&ResolvedTemplatePin> = Vec::new();

    for p in pins {
        let rail = pin_rail_map
            .get(&PinRef {
                part: refdes.to_string(),
                pin: p.name.clone(),
            })
            .map(|(n, r)| (n.as_str(), *r));

        if is_ground_pin(&p.name, rail) {
            if bot_pins.len() < 5 {
                bot_pins.push(p);
            } else {
                // Overflow to Right or Left (prefer Right if left is empty, else Left)
                if left_pins.is_empty() {
                    right_pins.push(p);
                } else {
                    left_pins.push(p);
                }
            }
        } else if is_power_pin(&p.name, rail) {
            if top_pins.len() < 5 {
                top_pins.push(p);
            } else {
                left_pins.push(p);
            }
        } else if let Some(side) = p.preferred_side {
            match side {
                PinSide::Top => top_pins.push(p),
                PinSide::Bottom => bot_pins.push(p),
                PinSide::Left => left_pins.push(p),
                PinSide::Right => right_pins.push(p),
            }
        } else if let Some(&hint_side) = pin_side_hints.get(&p.name) {
            match hint_side {
                PinSide::Left => left_pins.push(p),
                _ => right_pins.push(p),
            }
        } else if kind == SymbolKind::Connector {
            right_pins.push(p);
        } else if is_input_like_pin(&p.name) {
            left_pins.push(p);
        } else {
            right_pins.push(p);
        }
    }

    // Balance Left/Right if kind != Connector && pin_side_hints.is_empty() && left_pins.is_empty() && right_pins.len() >= 4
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

    let max_left_chars = left_pins.iter().map(|p| p.name.len().min(16)).max().unwrap_or(0);
    let max_right_chars = right_pins.iter().map(|p| p.name.len().min(16)).max().unwrap_or(0);
    let lr_text_width = (max_left_chars + max_right_chars) as f64 * 6.5 + 36.0;

    let any_lr_has_number = left_pins.iter().any(|p| p.number.is_some())
        || right_pins.iter().any(|p| p.number.is_some());
    let number_width = if any_lr_has_number { 32.0 } else { 0.0 };

    let final_role = if is_first_unit && folded_count > 0 {
        match &role {
            Some(r) => Some(format!("{r} (+{folded_count} unused)")),
            None => Some(format!("+{folded_count} unused")),
        }
    } else {
        role
    };

    let role_width = final_role
        .as_deref()
        .map_or(0.0, |r| r.len().min(26) as f64 * 6.2 + 20.0);
        
    let unit_title_width = unit_title
        .as_deref()
        .map_or(0.0, |t| t.len().min(28) as f64 * 6.4 + 24.0);

    let body_width = ((max_tb as f64 + 1.0) * 64.0)
        .max(lr_text_width + number_width)
        .max(role_width)
        .max(unit_title_width)
        .max(164.0);

    let top_inset = if top_pins.is_empty() { 28.0 } else { 38.0 };
    let bot_inset = if bot_pins.is_empty() { 20.0 } else { 32.0 };
    let body_height = (top_inset + ((max_lr.saturating_sub(1)) as f64) * PIN_PITCH + bot_inset).max(88.0);

    let mut local_pins: Vec<LocalPin> = Vec::new();

    for (i, p) in left_pins.iter().enumerate() {
        let y = top_inset + (i as f64) * PIN_PITCH;
        local_pins.push(LocalPin {
            name: p.name.clone(),
            number: p.number.clone(),
            side: PinSide::Left,
            body_pt: Point::new(0.0, y),
            tip_pt: Point::new(-PIN_LEN, y),
            connected: p.connected,
            is_no_connect: p.is_no_connect,
        });
    }
    for (i, p) in right_pins.iter().enumerate() {
        let y = top_inset + (i as f64) * PIN_PITCH;
        local_pins.push(LocalPin {
            name: p.name.clone(),
            number: p.number.clone(),
            side: PinSide::Right,
            body_pt: Point::new(body_width, y),
            tip_pt: Point::new(body_width + PIN_LEN, y),
            connected: p.connected,
            is_no_connect: p.is_no_connect,
        });
    }
    for (i, p) in top_pins.iter().enumerate() {
        let step = body_width / (top_pins.len() as f64 + 1.0);
        let x = step * (i as f64 + 1.0);
        local_pins.push(LocalPin {
            name: p.name.clone(),
            number: p.number.clone(),
            side: PinSide::Top,
            body_pt: Point::new(x, 0.0),
            tip_pt: Point::new(x, -PIN_LEN),
            connected: p.connected,
            is_no_connect: p.is_no_connect,
        });
    }
    for (i, p) in bot_pins.iter().enumerate() {
        let step = body_width / (bot_pins.len() as f64 + 1.0);
        let x = step * (i as f64 + 1.0);
        local_pins.push(LocalPin {
            name: p.name.clone(),
            number: p.number.clone(),
            side: PinSide::Bottom,
            body_pt: Point::new(x, body_height),
            tip_pt: Point::new(x, body_height + PIN_LEN),
            connected: p.connected,
            is_no_connect: p.is_no_connect,
        });
    }

    SymbolTemplate {
        refdes: refdes.to_string(),
        value: part.val.clone(),
        role: final_role,
        kind,
        orientation: Orientation::Horizontal,
        body_width,
        body_height,
        unit_id,
        unit_title,
        local_pins,
    }
}

pub fn build_symbol_templates(
    refdes: &str,
    part: &PartDef,
    netlist: &Netlist,
    pin_rail_map: &HashMap<PinRef, (String, bool)>,
    pin_side_hints: &HashMap<String, PinSide>,
    resolved_part: Option<&j2e_parts::ResolvedPart>,
    options: &LayoutOptions,
) -> Vec<SymbolTemplate> {
    let kind = infer_symbol_kind(refdes, part);
    let (all_pins, folded_count) = resolve_pins(refdes, part, netlist, resolved_part, options);

    let is_two_pin_passive = matches!(
        kind,
        SymbolKind::Resistor
            | SymbolKind::Capacitor
            | SymbolKind::Inductor
            | SymbolKind::Diode
            | SymbolKind::Led
    ) && all_pins.len() == 2;

    if is_two_pin_passive {
        let p0 = &all_pins[0];
        let p1 = &all_pins[1];

        let p0_rail = pin_rail_map
            .get(&PinRef {
                part: refdes.to_string(),
                pin: p0.name.clone(),
            })
            .map(|(n, r)| (n.as_str(), *r));
        let p1_rail = pin_rail_map
            .get(&PinRef {
                part: refdes.to_string(),
                pin: p1.name.clone(),
            })
            .map(|(n, r)| (n.as_str(), *r));

        let p0_is_gnd = matches!(p0_rail, Some((_, true)));
        let p1_is_gnd = matches!(p1_rail, Some((_, true)));
        let should_be_vertical = p0_is_gnd || p1_is_gnd || kind == SymbolKind::Capacitor;

        if should_be_vertical {
            let (bw, bh) = (32.0, 44.0);
            let cx = bw / 2.0;
            let (top_pin, bot_pin) = if p0_is_gnd && !p1_is_gnd {
                (p1, p0)
            } else {
                (p0, p1)
            };
            let local_pins = vec![
                LocalPin {
                    name: top_pin.name.clone(),
                    number: top_pin.number.clone(),
                    side: PinSide::Top,
                    body_pt: Point::new(cx, 0.0),
                    tip_pt: Point::new(cx, -PIN_LEN),
                    connected: top_pin.connected,
                    is_no_connect: top_pin.is_no_connect,
                },
                LocalPin {
                    name: bot_pin.name.clone(),
                    number: bot_pin.number.clone(),
                    side: PinSide::Bottom,
                    body_pt: Point::new(cx, bh),
                    tip_pt: Point::new(cx, bh + PIN_LEN),
                    connected: bot_pin.connected,
                    is_no_connect: bot_pin.is_no_connect,
                },
            ];
            return vec![SymbolTemplate {
                refdes: refdes.to_string(),
                value: part.val.clone(),
                role: part.role.clone(),
                kind,
                orientation: Orientation::Vertical,
                body_width: bw,
                body_height: bh,
                unit_id: None,
                unit_title: None,
                local_pins,
            }];
        } else {
            let (bw, bh) = (56.0, 28.0);
            let cy = bh / 2.0;
            let local_pins = vec![
                LocalPin {
                    name: p0.name.clone(),
                    number: p0.number.clone(),
                    side: PinSide::Left,
                    body_pt: Point::new(0.0, cy),
                    tip_pt: Point::new(-PIN_LEN, cy),
                    connected: p0.connected,
                    is_no_connect: p0.is_no_connect,
                },
                LocalPin {
                    name: p1.name.clone(),
                    number: p1.number.clone(),
                    side: PinSide::Right,
                    body_pt: Point::new(bw, cy),
                    tip_pt: Point::new(bw + PIN_LEN, cy),
                    connected: p1.connected,
                    is_no_connect: p1.is_no_connect,
                },
            ];
            return vec![SymbolTemplate {
                refdes: refdes.to_string(),
                value: part.val.clone(),
                role: part.role.clone(),
                kind,
                orientation: Orientation::Horizontal,
                body_width: bw,
                body_height: bh,
                unit_id: None,
                unit_title: None,
                local_pins,
            }];
        }
    }

    let mut templates: Vec<SymbolTemplate> = Vec::new();

    if options.split_multi_unit {
        if let Some(rp) = resolved_part {
            if rp.unit_count > 1 {
                let mut groups: BTreeMap<u32, Vec<ResolvedTemplatePin>> = BTreeMap::new();
                for p in &all_pins {
                    groups.entry(p.unit).or_default().push(p.clone());
                }

                let mut idx = 0;
                for (_u, unit_pins) in groups {
                    if unit_pins.is_empty() {
                        continue;
                    }
                    let suffix = unit_suffix(idx);
                    let unit_id = Some(format!("{refdes}{suffix}"));
                    let unit_title = unit_pins
                        .iter()
                        .find_map(|p| p.unit_title.clone())
                        .or_else(|| Some(format!("Unit {suffix}")));

                    let template = build_box_template(
                        refdes,
                        part,
                        kind,
                        BoxMeta {
                            role: part.role.clone(),
                            unit_id,
                            unit_title,
                            folded_count,
                            is_first_unit: idx == 0,
                        },
                        &unit_pins,
                        pin_rail_map,
                        pin_side_hints,
                    );
                    templates.push(template);
                    idx += 1;
                }
                return templates;
            }
        }

        if all_pins.len() > 28 {
            let power_system: Vec<ResolvedTemplatePin> = all_pins
                .iter()
                .filter(|p| is_power_system_pin(p))
                .cloned()
                .collect();
            let remaining: Vec<ResolvedTemplatePin> = all_pins
                .iter()
                .filter(|p| !is_power_system_pin(p))
                .cloned()
                .collect();

            let mut banks: Vec<(String, Vec<ResolvedTemplatePin>)> = Vec::new();

            for (ps_idx, chunk) in power_system.chunks(24).enumerate() {
                let title = if ps_idx == 0 {
                    "Power & System".to_string()
                } else {
                    format!("Power & System {}", ps_idx + 1)
                };
                banks.push((title, chunk.to_vec()));
            }

            for (bank_idx, chunk) in (1..).zip(remaining.chunks(24)) {
                let title = format!("Bank {bank_idx}");
                banks.push((title, chunk.to_vec()));
            }

            let mut idx = 0;
            for (title, bank_pins) in banks {
                if bank_pins.is_empty() {
                    continue;
                }
                let suffix = unit_suffix(idx);
                let unit_id = Some(format!("{refdes}{suffix}"));
                let unit_title = Some(title);

                let template = build_box_template(
                    refdes,
                    part,
                    kind,
                    BoxMeta {
                        role: part.role.clone(),
                        unit_id,
                        unit_title,
                        folded_count,
                        is_first_unit: idx == 0,
                    },
                    &bank_pins,
                    pin_rail_map,
                    pin_side_hints,
                );
                templates.push(template);
                idx += 1;
            }
            return templates;
        }
    }

    // Case C: single symbol
    let template = build_box_template(
        refdes,
        part,
        kind,
        BoxMeta {
            role: part.role.clone(),
            unit_id: None,
            unit_title: None,
            folded_count,
            is_first_unit: true,
        },
        &all_pins,
        pin_rail_map,
        pin_side_hints,
    );
    templates.push(template);

    templates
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
    build_symbol_templates(
        refdes,
        part,
        netlist,
        pin_rail_map,
        pin_side_hints,
        None,
        &LayoutOptions::default(),
    )
    .into_iter()
    .next()
    .expect("at least one symbol template")
}
