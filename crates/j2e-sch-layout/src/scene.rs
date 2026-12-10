use serde::{Deserialize, Serialize};

/// 2D point in schematic canvas coordinates (pixels/world units, Y-down).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Point {
    pub x: f64,
    pub y: f64,
}

impl Point {
    pub const fn new(x: f64, y: f64) -> Self {
        Self { x, y }
    }
}

/// Axis-aligned bounding box in schematic coordinates.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Rect {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

impl Rect {
    pub fn right(&self) -> f64 {
        self.x + self.width
    }

    pub fn bottom(&self) -> f64 {
        self.y + self.height
    }

    pub fn center(&self) -> Point {
        Point::new(self.x + self.width / 2.0, self.y + self.height / 2.0)
    }

    pub fn overlaps(&self, other: &Rect) -> bool {
        self.x < other.right()
            && self.right() > other.x
            && self.y < other.bottom()
            && self.bottom() > other.y
    }
}

/// Visual symbol archetype for schematic rendering.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SymbolKind {
    Resistor,
    Capacitor,
    Inductor,
    Diode,
    Led,
    Mosfet,
    Connector,
    IcBox,
}

/// Orientation of a placed 2-pin or multi-pin symbol.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Orientation {
    Horizontal,
    Vertical,
}

/// Side of the symbol body where a pin exits.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PinSide {
    Left,
    Right,
    Top,
    Bottom,
}

/// A placed pin with both body-attachment point and outer tip point.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PlacedPin {
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub number: Option<String>,
    #[serde(default)]
    pub connected: bool,
    #[serde(default)]
    pub is_no_connect: bool,
    pub side: PinSide,
    pub body_pt: Point,
    pub tip_pt: Point,
}

/// A placed component symbol in the schematic scene.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PlacedSymbol {
    pub refdes: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub unit_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub unit_title: Option<String>,
    pub value: Option<String>,
    pub role: Option<String>,
    pub kind: SymbolKind,
    pub orientation: Orientation,
    pub bounds: Rect,
    pub pins: Vec<PlacedPin>,
}

impl PlacedSymbol {
    pub fn display_refdes(&self) -> &str {
        self.unit_id.as_deref().unwrap_or(&self.refdes)
    }

    pub fn override_key(&self) -> &str {
        self.unit_id.as_deref().unwrap_or(&self.refdes)
    }
}

/// An orthogonal wire polyline belonging to a net.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct WirePolyline {
    pub net: String,
    pub points: Vec<Point>,
    pub is_high_speed: bool,
    pub is_power: bool,
}

/// A solder/wire junction dot where 3+ wire segments meet.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Junction {
    pub net: String,
    pub pos: Point,
}

/// Power rail flag (`▲ VCC_3V3`) or ground symbol (`⏚ GND`) attached to a pin.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RailSymbol {
    pub rail_name: String,
    pub is_ground: bool,
    pub pos: Point,
    pub pin_tip: Point,
}

/// Text label for a signal net or net-flag stub.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct NetLabel {
    pub net: String,
    pub pos: Point,
    pub is_flag: bool,
    pub align_right: bool,
}

/// User-driven interactive placement & rotation override for a component (KiCad Move / Rotate).
#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
pub struct PartPlacementOverride {
    pub dx: f64,
    pub dy: f64,
    /// Number of 90-degree clockwise rotation steps (`0..=3`).
    pub rotation_steps: u8,
}

/// Complete, renderer-agnostic schematic layout ready for `j2e-studio` (Rune GPU) or SVG export.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SchematicScene {
    pub project: String,
    pub width: f64,
    pub height: f64,
    pub symbols: Vec<PlacedSymbol>,
    pub wires: Vec<WirePolyline>,
    pub junctions: Vec<Junction>,
    pub rail_symbols: Vec<RailSymbol>,
    pub labels: Vec<NetLabel>,
}
