use thiserror::Error;

#[derive(Debug, Error)]
pub enum J2eError {
    #[error("Failed to parse YAML document: {0}")]
    YamlParse(#[from] serde_yaml::Error),

    #[error("Unsupported .mao version '{found}', expected '0.1'")]
    UnsupportedVersion { found: String },

    #[error("Wiring syntax error in nets[{index}] ('{statement}'): {message}")]
    WiringSyntax {
        index: usize,
        statement: String,
        message: String,
    },

    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),
}
