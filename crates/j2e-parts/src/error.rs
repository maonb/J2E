use thiserror::Error;

/// Errors produced by component resolution, `.kicad_sym` parsing, and `.mao.part` compilation.
#[derive(Debug, Error)]
pub enum PartsError {
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),

    #[error("Failed to parse .mao.part YAML: {0}")]
    YamlParse(#[from] serde_yaml::Error),

    #[error("Unsupported .mao.part version '{found}', expected '0.1'")]
    UnsupportedVersion { found: String },

    #[error("Zero-XY violation in .mao.part: forbidden coordinate/layout key '{key}'")]
    ZeroXyViolation { key: String },

    #[error("Duplicate physical pin/pad number '{num}' in .mao.part (mark `shared: true` if intentional)")]
    DuplicatePinNumber { num: String },

    #[error("S-expression parse error at byte {pos}: {message}")]
    SExprParse { pos: usize, message: String },

    #[error("Component or symbol '{0}' not found")]
    NotFound(String),

    #[error("Invalid component URI '{0}'")]
    InvalidUri(String),
}
