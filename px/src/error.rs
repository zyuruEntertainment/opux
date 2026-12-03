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
    // Repository / sync errors (M3.3)
    #[error("unsupported url scheme: {0}")]
    UnsupportedScheme(String),
    #[error("invalid repository url: {0}")]
    InvalidRepoUrl(String),
    #[error("repository not found: {0}")]
    RepoNotFound(String),
    #[error("repository database missing: {0}")]
    RepoDbMissing(String),
    #[error("invalid repository database: {0}")]
    InvalidRepoDb(String),
    #[error("unsupported schema version: {0}")]
    UnsupportedSchemaVersion(i64),
    #[error("outdated schema version: {0}")]
    OutdatedSchemaVersion(i64),
    #[error("repository validation failed: {0}")]
    RepoValidation(String),
    #[error("sync failed: {0}")]
    SyncFailed(String),
    // Installed database errors (M3.4)
    #[error("installed database missing: {0}")]
    InstalledDbMissing(String),
    #[error("invalid installed database: {0}")]
    InvalidInstalledDb(String),
    #[error("installed database validation failed: {0}")]
    InstalledValidation(String),
    #[error("duplicate installed package: {0}")]
    DuplicateInstalledPackage(String),
    #[error("duplicate file owner: {0}")]
    DuplicateFileOwner(String),
    #[error("installed schema mismatch: expected {expected}, found {found}")]
    InstalledSchemaMismatch { expected: i64, found: i64 },
}

impl PxError {
    /// Centralized exit-code mapping for CLI error categories.
    pub fn exit_code(&self) -> i32 {
        match self {
            PxError::UnsupportedScheme(_) => 4,
            PxError::InvalidRepoUrl(_)
            | PxError::RepoNotFound(_)
            | PxError::RepoDbMissing(_)
            | PxError::InstalledDbMissing(_) => 5,
            PxError::InvalidRepoDb(_)
            | PxError::UnsupportedSchemaVersion(_)
            | PxError::OutdatedSchemaVersion(_)
            | PxError::RepoValidation(_)
            | PxError::InvalidInstalledDb(_)
            | PxError::InstalledValidation(_)
            | PxError::DuplicateInstalledPackage(_)
            | PxError::DuplicateFileOwner(_)
            | PxError::InstalledSchemaMismatch { .. } => 6,
            PxError::Io(_) | PxError::SyncFailed(_) => 7,
            _ => 1,
        }
    }
}
