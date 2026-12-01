use crate::error::PxError;
use crate::repository::database::RepositoryDb;

use std::fs;
use std::path::Path;

pub struct SyncResult {
    pub packages: usize,
    pub schema_version: i64,
}

pub fn sync(source_url: &str, cache_path: &Path) -> Result<SyncResult, PxError> {
    // Resolve source.
    let source = crate::repository::source::RepoSource::from_url(source_url)?;

    // Open & validate source DB (read-only).
    let src_db = RepositoryDb::open_readonly(&source.db_path)?;
    src_db.validate()?;
    let _src_packages = src_db.package_count()?;
    let _src_schema = src_db.schema_version()?;

    // Ensure cache parent dir.
    if let Some(parent) = cache_path.parent() {
        fs::create_dir_all(parent).map_err(PxError::Io)?;
    }

    // Temp file in same dir as cache.
    let parent = cache_path.parent().unwrap_or_else(|| Path::new("."));
    let tmp_path = parent.join(format!("repo.db.tmp.{}", std::process::id()));

    // Copy source to temp.
    fs::copy(&source.db_path, &tmp_path).map_err(|e| PxError::SyncFailed(e.to_string()))?;

    // Validate temp.
    let tmp_db = RepositoryDb::open_readonly(&tmp_path)?;
    tmp_db.validate()?;
    let tmp_packages = tmp_db.package_count()?;
    let tmp_schema = tmp_db.schema_version()?;
    drop(tmp_db);

    // Atomic rename.
    // On Unix, rename overwrites. Ensure same filesystem (same parent) → atomic.
    fs::rename(&tmp_path, cache_path).map_err(|e| {
        let _ = fs::remove_file(&tmp_path);
        PxError::SyncFailed(e.to_string())
    })?;

    Ok(SyncResult {
        packages: tmp_packages,
        schema_version: tmp_schema,
    })
}
