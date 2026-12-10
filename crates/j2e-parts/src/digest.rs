use std::fmt::Write;

use crate::model::{PinElecType, ResolvedPart};

/// Generate a compact (~15 line) semantic AI Digest Card for LLM consumption.
pub fn ai_digest(part: &ResolvedPart) -> String {
    let mut out = String::new();
    let _ = writeln!(out, "PART: {} (kicad: {})", part.canonical_uri, part.kicad_lib_id);
    if part.mpn.is_some() || part.lcsc.is_some() {
        let _ = writeln!(
            out,
            "ID: mpn={} lcsc={}",
            part.mpn.as_deref().unwrap_or("-"),
            part.lcsc.as_deref().unwrap_or("-")
        );
    }
    if let Some(fp) = &part.default_footprint {
        let _ = writeln!(out, "FOOTPRINT: {fp}");
    }
    let _ = writeln!(out, "PINS: {} | UNITS: {}", part.pins.len(), part.unit_count);

    let mut power_in = Vec::new();
    let mut power_out = Vec::new();
    let mut inputs = Vec::new();
    let mut outputs = Vec::new();
    let mut io = Vec::new();
    let mut passive = Vec::new();

    for p in &part.pins {
        let label = if p.name == p.number {
            p.name.clone()
        } else {
            format!("{}({})", p.name, p.number)
        };
        match p.elec_type {
            PinElecType::PowerIn => power_in.push(label),
            PinElecType::PowerOut => power_out.push(label),
            PinElecType::Input => inputs.push(label),
            PinElecType::Output | PinElecType::OpenCollector | PinElecType::OpenEmitter | PinElecType::TriState => {
                outputs.push(label)
            }
            PinElecType::Bidirectional => io.push(label),
            PinElecType::Passive | PinElecType::Free | PinElecType::Unspecified | PinElecType::NoConnect => {
                passive.push(label)
            }
        }
    }

    for (tag, list) in [
        ("PWR_IN", power_in),
        ("PWR_OUT", power_out),
        ("IN", inputs),
        ("OUT", outputs),
        ("IO", io),
        ("PASSIVE", passive),
    ] {
        if !list.is_empty() {
            let preview = if list.len() > 12 {
                format!("{} ... (+{} more)", list[..12].join(", "), list.len() - 12)
            } else {
                list.join(", ")
            };
            let _ = writeln!(out, "  {tag}: {preview}");
        }
    }

    out.trim_end().to_string()
}
