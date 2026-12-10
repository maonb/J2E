use indexmap::IndexMap;
use serde::{Deserialize, Serialize};

pub use j2e_core::ast::{PinElecType, PinInfo};

/// Resolved physical & semantic pin on a component symbol.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ResolvedPin {
    /// Physical pad/pin number on the package (e.g. "1", "8", "A4", "EP").
    pub number: String,
    /// Primary semantic function name used in `.mao` (e.g. "VIN", "PH", "PA9").
    pub name: String,
    /// Optional alternate function aliases (e.g. ["USART1_TX", "TIM1_CH2"]).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub alt_names: Vec<String>,
    pub elec_type: PinElecType,
    /// 1-based functional unit/bank index (`1` for single-unit; `1..=N` for multi-unit ICs).
    pub unit: u32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub unit_title: Option<String>,
    /// Optional logical pin-swap group for future AI PCB routing optimization.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub swap_group: Option<String>,
    /// Optional side hint (`left`, `right`, `top`, `bottom`) from `.mao.part` or native symbol.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub preferred_side: Option<String>,
}

impl ResolvedPin {
    /// Returns true if `query` matches this pin's semantic name, physical number, or any alias.
    pub fn matches(&self, query: &str) -> bool {
        self.name == query
            || self.number == query
            || self.alt_names.iter().any(|alt| alt == query)
    }

    pub fn to_pin_info(&self) -> PinInfo {
        PinInfo {
            number: self.number.clone(),
            name: self.name.clone(),
            alt_names: self.alt_names.clone(),
            elec_type: self.elec_type,
        }
    }
}

/// Physical pad geometry extracted from a footprint relative to component origin.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PadGeometry {
    pub number: String,
    pub dx_mm: f64,
    pub dy_mm: f64,
    pub width_mm: f64,
    pub height_mm: f64,
    pub is_smd: bool,
    pub is_thermal_pad: bool,
}

/// Normalized footprint metadata for physical DRC and AI PCB placement/routing.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct NormalizedFootprint {
    pub footprint_id: String,
    pub courtyard_w_mm: f64,
    pub courtyard_h_mm: f64,
    pub pads: IndexMap<String, PadGeometry>,
}

/// Fully resolved component symbol & physical metadata from `.kicad_sym`, `.mao.part`, or defaults.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ResolvedPart {
    pub canonical_uri: String,
    pub kicad_lib_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mpn: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lcsc: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub datasheet: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub default_footprint: Option<String>,
    pub unit_count: u32,
    pub pins: Vec<ResolvedPin>,
    /// Raw KiCad `(symbol ...)` S-expression text ready for lossless embedding into `.kicad_sch`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub raw_kicad_symbol_sexpr: Option<String>,
    /// Normalized physical pad coordinates for future AI PCB placement/routing.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub footprint_geom: Option<NormalizedFootprint>,
}

impl ResolvedPart {
    /// Convert pins into lightweight `PinInfo` records for `j2e-core` ERC checks.
    pub fn to_erc_pin_infos(&self) -> Vec<PinInfo> {
        self.pins.iter().map(ResolvedPin::to_pin_info).collect()
    }

    /// Look up a pin by semantic name, physical number, or alias.
    pub fn find_pin(&self, query: &str) -> Option<&ResolvedPin> {
        self.pins.iter().find(|p| p.matches(query))
    }
}
