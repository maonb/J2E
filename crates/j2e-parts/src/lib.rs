pub mod defaults;
pub mod digest;
pub mod error;
pub mod kicad_sym;
pub mod mao_part;
pub mod model;
pub mod resolver;
pub mod sexpr;

pub use defaults::resolve_smart_default;
pub use digest::ai_digest;
pub use error::PartsError;
pub use kicad_sym::{discover_kicad_symbol_dirs, load_kicad_symbol, parse_kicad_sym_str};
pub use mao_part::{load_mao_part_file, parse_mao_part_str};
pub use model::{
    NormalizedFootprint, PadGeometry, PinElecType, PinInfo, ResolvedPart, ResolvedPin,
};
pub use resolver::PartResolver;
