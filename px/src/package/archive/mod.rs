//! Archive reader for `.px` packages (M3.2).

use crate::error::PxError;
use crate::package::meta::PackageMeta;
use std::io::Read;

pub mod entry;
pub mod integrity;
pub mod reader;
pub mod validate;

// Resource limits.
pub const MAX_COMPRESSED_SIZE: u64 = 512 * 1024 * 1024; // 512 MiB
pub const MAX_DECOMPRESSED_SIZE: u64 = 256 * 1024 * 1024; // 256 MiB
pub const MAX_ENTRIES: usize = 100_000;
pub const MAX_META_SIZE: usize = 1024 * 1024; // 1 MiB
pub const MAX_FILE_SIZE: u64 = 256 * 1024 * 1024; // 256 MiB
pub const MAX_COMPRESSION_RATIO: u64 = 100;

/// A validated file entry inside a .px archive.
#[derive(Debug, Clone)]
pub struct ArchivedFile {
    pub tar_path: String,
    pub install_path: String,
    pub size: u64,
    pub mode: Option<u32>,
    pub sha256: Option<String>,
    pub verified: bool,
}

/// Result of reading a .px archive.
///
/// Note: file *contents* are hashed during reading but are NOT retained in
/// memory (streaming). For installation (M3.6), the installer must re-read
/// the source `.px` file or extract into a staging directory. This keeps
/// memory usage bounded for large packages.
#[derive(Debug)]
pub struct PackageArchive {
    pub meta: PackageMeta,
    pub files: Vec<ArchivedFile>,
    pub directories: Vec<String>,
    pub total_decompressed: u64,
    pub total_compressed: u64,
}

impl PackageArchive {
    pub fn from_path(path: &std::path::Path) -> Result<Self, PxError> {
        let file = std::fs::File::open(path)?;
        let compressed_size = file.metadata()?.len();
        if compressed_size > MAX_COMPRESSED_SIZE {
            return Err(PxError::SizeLimitExceeded(
                "compressed archive too large".into(),
            ));
        }
        Self::from_reader_with_compressed_size(file, compressed_size)
    }

    pub fn from_reader<R: Read>(reader: R) -> Result<Self, PxError> {
        // Unknown compressed size; use 0 (ratio check skipped for unknown).
        Self::from_reader_with_compressed_size(reader, 0)
    }

    fn from_reader_with_compressed_size<R: Read>(
        reader: R,
        compressed_size: u64,
    ) -> Result<Self, PxError> {
        reader::read_archive(reader, compressed_size)
    }
}
