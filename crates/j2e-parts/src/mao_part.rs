use std::collections::HashSet;
use std::path::Path;

use indexmap::IndexMap;
use serde::Deserialize;

use crate::error::PartsError;
use crate::model::{PinElecType, ResolvedPart, ResolvedPin};

const FORBIDDEN_XY_KEYS: &[&str] = &[
    "x",
    "y",
    "pos",
    "position",
    "coords",
    "coordinates",
    "rotation",
    "angle",
    "bbox",
    "wire_points",
    "segments",
];

#[derive(Debug, Clone, Deserialize)]
struct MaoPartPinEntry {
    num: String,
    name: String,
    #[serde(rename = "type", default)]
    elec_type: Option<PinElecType>,
    #[serde(default)]
    shared: bool,
    #[serde(default)]
    alt: Vec<String>,
    #[serde(default)]
    swap: Option<String>,
    #[serde(default)]
    side: Option<String>,
}

#[derive(Debug, Clone, Default, Deserialize)]
struct MaoPartUnit {
    #[serde(default)]
    title: Option<String>,
    #[serde(default)]
    power_in: Vec<MaoPartPinEntry>,
    #[serde(default)]
    power_out: Vec<MaoPartPinEntry>,
    #[serde(default)]
    power_gnd: Vec<MaoPartPinEntry>,
    #[serde(default)]
    inputs: Vec<MaoPartPinEntry>,
    #[serde(default)]
    outputs: Vec<MaoPartPinEntry>,
    #[serde(default)]
    io: Vec<MaoPartPinEntry>,
    #[serde(default)]
    passive: Vec<MaoPartPinEntry>,
    #[serde(default)]
    nc: Vec<MaoPartPinEntry>,
}

#[derive(Debug, Clone, Deserialize)]
struct MaoPartDoc {
    mao_part: String,
    name: String,
    #[serde(default)]
    mpn: Option<String>,
    #[serde(default)]
    lcsc: Option<String>,
    #[serde(default)]
    footprint: Option<String>,
    #[serde(default)]
    datasheet: Option<String>,
    #[serde(default)]
    units: IndexMap<u32, MaoPartUnit>,
    #[serde(default)]
    pins: Option<MaoPartUnit>,
    #[serde(flatten)]
    root_unit: MaoPartUnit,
}

fn check_zero_xy_value(val: &serde_yaml::Value) -> Result<(), PartsError> {
    match val {
        serde_yaml::Value::Mapping(map) => {
            for (k, v) in map {
                if let Some(key_str) = k.as_str() {
                    let lower = key_str.to_ascii_lowercase();
                    if FORBIDDEN_XY_KEYS.contains(&lower.as_str()) {
                        return Err(PartsError::ZeroXyViolation {
                            key: key_str.to_string(),
                        });
                    }
                }
                check_zero_xy_value(v)?;
            }
        }
        serde_yaml::Value::Sequence(seq) => {
            for item in seq {
                check_zero_xy_value(item)?;
            }
        }
        _ => {}
    }
    Ok(())
}

fn push_group(
    out: &mut Vec<ResolvedPin>,
    seen_nums: &mut HashSet<String>,
    entries: Vec<MaoPartPinEntry>,
    default_elec_type: PinElecType,
    unit: u32,
    unit_title: Option<&str>,
    default_side: Option<&str>,
) -> Result<(), PartsError> {
    for entry in entries {
        if !entry.shared && !seen_nums.insert(entry.num.clone()) {
            return Err(PartsError::DuplicatePinNumber { num: entry.num });
        }
        out.push(ResolvedPin {
            number: entry.num,
            name: entry.name,
            alt_names: entry.alt,
            elec_type: entry.elec_type.unwrap_or(default_elec_type),
            unit,
            unit_title: unit_title.map(ToString::to_string),
            swap_group: entry.swap,
            preferred_side: entry.side.or_else(|| default_side.map(ToString::to_string)),
        });
    }
    Ok(())
}

fn append_unit_pins(
    out: &mut Vec<ResolvedPin>,
    seen_nums: &mut HashSet<String>,
    unit_idx: u32,
    unit: MaoPartUnit,
) -> Result<(), PartsError> {
    let title = unit.title.clone();
    let t = title.as_deref();
    push_group(out, seen_nums, unit.power_in, PinElecType::PowerIn, unit_idx, t, Some("top"))?;
    push_group(out, seen_nums, unit.power_out, PinElecType::PowerOut, unit_idx, t, Some("right"))?;
    push_group(out, seen_nums, unit.power_gnd, PinElecType::PowerIn, unit_idx, t, Some("bottom"))?;
    push_group(out, seen_nums, unit.inputs, PinElecType::Input, unit_idx, t, Some("left"))?;
    push_group(out, seen_nums, unit.outputs, PinElecType::Output, unit_idx, t, Some("right"))?;
    push_group(out, seen_nums, unit.io, PinElecType::Bidirectional, unit_idx, t, None)?;
    push_group(out, seen_nums, unit.passive, PinElecType::Passive, unit_idx, t, None)?;
    push_group(out, seen_nums, unit.nc, PinElecType::NoConnect, unit_idx, t, None)?;
    Ok(())
}

/// Parse and validate a `.mao.part` YAML string (enforcing Zero-XY invariants).
pub fn parse_mao_part_str(content: &str) -> Result<ResolvedPart, PartsError> {
    parse_mao_part_with_uri(content, None)
}

pub(crate) fn parse_mao_part_with_uri(
    content: &str,
    local_alias: Option<&str>,
) -> Result<ResolvedPart, PartsError> {
    let raw_val: serde_yaml::Value = serde_yaml::from_str(content)?;
    check_zero_xy_value(&raw_val)?;

    let doc: MaoPartDoc = serde_yaml::from_value(raw_val)?;
    if doc.mao_part != "0.1" {
        return Err(PartsError::UnsupportedVersion {
            found: doc.mao_part,
        });
    }

    let mut pins = Vec::new();
    let mut seen_nums = HashSet::new();
    let mut unit_count: u32 = 1;

    if doc.units.is_empty() {
        let single = doc.pins.unwrap_or(doc.root_unit);
        append_unit_pins(&mut pins, &mut seen_nums, 1, single)?;
    } else {
        unit_count = doc.units.len() as u32;
        for (idx, (unit_num, unit)) in doc.units.into_iter().enumerate() {
            let effective_unit = if unit_num == 0 { (idx + 1) as u32 } else { unit_num };
            unit_count = unit_count.max(effective_unit);
            append_unit_pins(&mut pins, &mut seen_nums, effective_unit, unit)?;
        }
    }

    let slug = local_alias.unwrap_or(&doc.name);
    Ok(ResolvedPart {
        canonical_uri: format!("local:{slug}"),
        kicad_lib_id: format!("j2e_project:{}", doc.name),
        mpn: doc.mpn,
        lcsc: doc.lcsc,
        datasheet: doc.datasheet,
        default_footprint: doc.footprint,
        unit_count: unit_count.max(1),
        pins,
        raw_kicad_symbol_sexpr: None,
        footprint_geom: None,
    })
}

/// Load and validate a `.mao.part` file from disk.
pub fn load_mao_part_file(path: &Path) -> Result<ResolvedPart, PartsError> {
    let content = std::fs::read_to_string(path)?;
    let alias = path
        .file_name()
        .and_then(|n| n.to_str())
        .and_then(|s| s.strip_suffix(".mao.part"));
    parse_mao_part_with_uri(&content, alias)
}
