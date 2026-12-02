use crate::error::PxError;
use crate::repository::database::RepositoryDb;
use rusqlite::backup::Backup;
use rusqlite::{Connection, OpenFlags};
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

pub struct SyncResult {
    pub packages: usize,
    pub schema_version: i64,
}

fn unique_temp_path(cache_path: &Path) -> PathBuf {
    let parent = cache_path.parent().unwrap_or_else(|| Path::new("."));
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    parent.join(format!(
        ".{}.px-repo-sync-{}-{}",
        cache_path
            .file_name()
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or_else(|| "repo.db".into()),
        std::process::id(),
        nanos
    ))
}

fn cleanup_temp(path: &Path) {
    // Only remove our own temp files; never touch the active cache.
    let name = path
        .file_name()
        .map(|n| n.to_string_lossy().to_string())
        .unwrap_or_default();
    if name.contains(".px-repo-sync-") {
        let _ = std::fs::remove_file(path);
    }
}

pub fn sync(source_url: &str, cache_path: &Path) -> Result<SyncResult, PxError> {
    let source = crate::repository::source::RepoSource::from_url(source_url)?;

    // Validate source before backup.
    let src_db = RepositoryDb::open_readonly(&source.db_path)?;
    src_db.validate()?;
    drop(src_db);

    // Capture source metadata for change detection.
    let before_meta = std::fs::metadata(&source.db_path).map_err(PxError::Io)?;
    let before_len = before_meta.len();
    let before_modified = before_meta.modified().ok();

    // Ensure cache parent exists.
    if let Some(parent) = cache_path.parent() {
        std::fs::create_dir_all(parent).map_err(PxError::Io)?;
    }

    let tmp_path = unique_temp_path(cache_path);

    // SQLite-consistent backup from source to temp database.
    let open_src = Connection::open_with_flags(
        &source.db_path,
        OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX,
    )
    .map_err(|e| PxError::SyncFailed(e.to_string()))?;
    let mut dst = Connection::open(&tmp_path).map_err(|e| PxError::SyncFailed(e.to_string()))?;
    dst.busy_timeout(Duration::from_secs(5))
        .map_err(|e| PxError::SyncFailed(e.to_string()))?;

    let backup_result = (|| -> Result<(), PxError> {
        let backup =
            Backup::new(&open_src, &mut dst).map_err(|e| PxError::SyncFailed(e.to_string()))?;
        backup
            .run_to_completion(100, Duration::from_millis(10), None)
            .map_err(|e| PxError::SyncFailed(e.to_string()))?;
        Ok(())
    })();

    drop(dst);
    drop(open_src);

    if let Err(e) = backup_result {
        cleanup_temp(&tmp_path);
        return Err(e);
    }

    // Detect source change during backup.
    let after_meta = std::fs::metadata(&source.db_path).map_err(PxError::Io)?;
    if after_meta.len() != before_len || after_meta.modified().ok() != before_modified {
        cleanup_temp(&tmp_path);
        return Err(PxError::SyncFailed(
            "source database changed during sync".into(),
        ));
    }

    // Validate temporary database.
    let tmp_db = match RepositoryDb::open_readonly(&tmp_path) {
        Ok(db) => db,
        Err(e) => {
            cleanup_temp(&tmp_path);
            return Err(e);
        }
    };
    let validation = tmp_db.validate().and_then(|_| {
        let packages = tmp_db.package_count()?;
        let schema = tmp_db.schema_version()?;
        Ok((packages, schema))
    });
    drop(tmp_db);

    let (packages, schema) = match validation {
        Ok(v) => v,
        Err(e) => {
            cleanup_temp(&tmp_path);
            return Err(e);
        }
    };

    // Atomic replacement.
    if let Err(e) = std::fs::rename(&tmp_path, cache_path) {
        cleanup_temp(&tmp_path);
        return Err(PxError::SyncFailed(e.to_string()));
    }
    // After successful rename, tmp no longer exists; nothing to clean.

    Ok(SyncResult {
        packages,
        schema_version: schema,
    })
}
