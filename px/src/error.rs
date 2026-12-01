use thiserror::Error;

#[derive(Debug, Error)]
pub enum PxError {
    #[error("invalid metadata: {0}")]
    InvalidMetadata(String),
    #[error("invalid version: {0}")]
    InvalidVersion(String),
    #[error("io error: {0}")]
    Io(#[from] std::io::Error),
    #[error("toml parse error: {0}")]
    Toml(#[from] toml::de::Error),
    #[error("semver error: {0}")]
    Semver(#[from] semver::Error),
}
