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
    // Archive errors (M3.2)
    #[error("invalid archive format: {0}")]
    InvalidArchive(String),
    #[error("archive error: {0}")]
    Archive(String),
    #[error("decompression error: {0}")]
    Decompression(String),
    #[error("missing META.toml")]
    MissingMetadata,
    #[error("duplicate META.toml")]
    DuplicateMetadata,
    #[error("missing data/ directory")]
    MissingDataDir,
    #[error("path traversal detected: {0}")]
    PathTraversal(String),
    #[error("unsupported entry type: {0}")]
    UnsupportedEntryType(String),
    #[error("size limit exceeded: {0}")]
    SizeLimitExceeded(String),
    #[error("metadata too large")]
    MetadataTooLarge,
    #[error("file checksum mismatch: {0}")]
    ChecksumMismatch(String),
    #[error("missing file in archive: {0}")]
    MissingFile(String),
    #[error("unexpected file in archive: {0}")]
    UnexpectedFile(String),
    #[error("corrupted archive: {0}")]
    CorruptedArchive(String),
}
