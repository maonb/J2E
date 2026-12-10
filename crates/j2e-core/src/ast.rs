use indexmap::IndexMap;
use serde::{Deserialize, Serialize};

/// Top-level `.mao` document deserialized from YAML.
/// INVARIANT: Never stores schematic `(x, y)` geometry — only semantic connectivity and stable UIDs.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MaoDocument {
    pub mao: String,
    pub project: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sheet_uid: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    #[serde(default)]
    pub rails: IndexMap<String, RailDef>,
    #[serde(default)]
    pub parts: IndexMap<String, PartDef>,
    #[serde(default)]
    pub nets: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub constraints: Vec<ConstraintDef>,
}

/// Power or reference rail declaration.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct RailDef {
    #[serde(default)]
    pub voltage: Option<String>,
    #[serde(default)]
    pub tolerance: Option<String>,
    #[serde(default)]
    pub max_current: Option<String>,
    #[serde(default)]
    pub reference: bool,
}

/// Electrical type of a component pin (aligned with KiCad & `.mao.part`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PinElecType {
    Input,
    Output,
    Bidirectional,
    TriState,
    Passive,
    Free,
    Unspecified,
    PowerIn,
    PowerOut,
    OpenCollector,
    OpenEmitter,
    NoConnect,
}

/// Lightweight pin metadata passed into `j2e-core` ERC when resolving `lib:` parts.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PinInfo {
    pub number: String,
    pub name: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub alt_names: Vec<String>,
    pub elec_type: PinElecType,
}

impl PinInfo {
    /// Returns true if `query` matches this pin's semantic name, physical number, or any alias.
    pub fn matches(&self, query: &str) -> bool {
        self.name == query
            || self.number == query
            || self.alt_names.iter().any(|alt| alt == query)
    }
}

/// Component declaration inside `parts:`.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct PartDef {
    /// Stable unique identifier for cross-sheet linking, multi-board refs, and KiCad UUID sync.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub uid: Option<String>,
    #[serde(rename = "type", default, skip_serializing_if = "Option::is_none")]
    pub part_type: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lib: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub val: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pkg: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub role: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub pins: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub no_connect: Vec<String>,
    #[serde(default, skip_serializing_if = "IndexMap::is_empty")]
    pub attrs: IndexMap<String, String>,
}

/// Electrical or physical design constraint.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ConstraintDef {
    #[serde(rename = "type")]
    pub kind: String,
    pub target: String,
    #[serde(default)]
    pub params: IndexMap<String, String>,
}

/// A parsed wiring statement from `nets:`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WireStatement {
    pub index: usize,
    pub raw: String,
    pub first: Endpoint,
    pub hops: Vec<WireHop>,
}

/// A single operator + target endpoint in a chained wiring statement.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WireHop {
    pub op: WireOp,
    pub target: Endpoint,
}

/// Wiring operator connecting two endpoints.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum WireOp {
    /// Single net connection (`-->` or `--[NET, k:v]-->`).
    Single {
        name: Option<String>,
        attrs: IndexMap<String, String>,
    },
    /// Parallel bus connection (`==[BUS, k:v]==>` or `==>`).
    Bus {
        name: Option<String>,
        attrs: IndexMap<String, String>,
    },
}

/// Endpoint of a wire segment.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum Endpoint {
    /// Single component pin, e.g. `U1.TX` or `R1.1`.
    Pin { part: String, pin: String },
    /// Multiple pins on the same component shorted together, e.g. `U1.{GND1, GND2, EPAD}`.
    PinGroup { part: String, pins: Vec<String> },
    /// Inclusive bus pin range, e.g. `U1.D[0..7]`.
    BusRange {
        part: String,
        prefix: String,
        start: u32,
        end: u32,
    },
    /// Global power/reference rail, e.g. `rail(VCC_3V3)`.
    Rail(String),
}
