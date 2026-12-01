use crate::error::PxError;
use crate::package::meta::PackageMeta;
use crate::repository::schema::{create_schema, REPO_SCHEMA_VERSION};
use rusqlite::{Connection, OpenFlags};
use std::path::Path;

pub struct RepositoryDb {
    conn: Connection,
}

impl RepositoryDb {
    /// Open an existing repository database in read-only mode.
    pub fn open_readonly(path: &Path) -> Result<Self, PxError> {
        if !path.exists() {
            return Err(PxError::RepoDbMissing(path.display().to_string()));
        }
        let conn = Connection::open_with_flags(
            path,
            OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX,
        )
        .map_err(|e| PxError::InvalidRepoDb(e.to_string()))?;
        conn.busy_timeout(std::time::Duration::from_secs(5))
            .map_err(|e| PxError::InvalidRepoDb(e.to_string()))?;
        let db = Self { conn };
        db.validate()?;
        Ok(db)
    }

    /// Create/open a writable repository database, creating schema if needed.
    pub fn open_or_create(path: &Path) -> Result<Self, PxError> {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).map_err(PxError::Io)?;
        }
        let conn = Connection::open(path).map_err(|e| PxError::InvalidRepoDb(e.to_string()))?;
        conn.busy_timeout(std::time::Duration::from_secs(5))
            .map_err(|e| PxError::InvalidRepoDb(e.to_string()))?;
        conn.pragma_update(None, "foreign_keys", "ON")
            .map_err(|e| PxError::InvalidRepoDb(e.to_string()))?;
        create_schema(&conn).map_err(|e| PxError::InvalidRepoDb(e.to_string()))?;
        let db = Self { conn };
        // Ensure repo_meta row exists with current schema version.
        db.ensure_repo_meta()?;
        Ok(db)
    }

    fn ensure_repo_meta(&self) -> Result<(), PxError> {
        let count: i64 = self
            .conn
            .query_row("SELECT COUNT(*) FROM repo_meta", [], |r| r.get(0))
            .map_err(|e| PxError::InvalidRepoDb(e.to_string()))?;
        if count == 0 {
            self.conn
                .execute(
                    "INSERT INTO repo_meta (id, schema_version, repo_id, repo_name, generated_at, px_min_version) VALUES (1, ?1, ?2, ?3, ?4, ?5)",
                    rusqlite::params![
                        REPO_SCHEMA_VERSION,
                        "opux-repo",
                        "opux",
                        chrono_now(),
                        "0.1.0"
                    ],
                )
                .map_err(|e| PxError::InvalidRepoDb(e.to_string()))?;
        }
        Ok(())
    }

    pub fn validate(&self) -> Result<(), PxError> {
        // integrity check
        let integrity: String = self
            .conn
            .query_row("PRAGMA integrity_check", [], |r| r.get(0))
            .map_err(|e| PxError::InvalidRepoDb(e.to_string()))?;
        if integrity != "ok" {
            return Err(PxError::InvalidRepoDb(format!(
                "integrity_check: {}",
                integrity
            )));
        }
        // foreign keys
        // foreign_key_check returns rows; count them.
        let mut stmt = self
            .conn
            .prepare("PRAGMA foreign_key_check")
            .map_err(|e| PxError::InvalidRepoDb(e.to_string()))?;
        let rows = stmt
            .query_map([], |_| Ok(()))
            .map_err(|e| PxError::InvalidRepoDb(e.to_string()))?;
        let mut fk_count = 0;
        for _ in rows {
            fk_count += 1;
        }
        if fk_count > 0 {
            return Err(PxError::InvalidRepoDb("foreign key violations".into()));
        }
        // schema version
        let sv: i64 = self
            .conn
            .query_row(
                "SELECT schema_version FROM repo_meta WHERE id = 1",
                [],
                |r| r.get(0),
            )
            .map_err(|e| PxError::InvalidRepoDb(e.to_string()))?;
        if sv > REPO_SCHEMA_VERSION {
            return Err(PxError::UnsupportedSchemaVersion(sv));
        }
        if sv < REPO_SCHEMA_VERSION {
            return Err(PxError::OutdatedSchemaVersion(sv));
        }
        // required tables
        for t in crate::repository::schema::REQUIRED_TABLES {
            let exists: i64 = self
                .conn
                .query_row(
                    "SELECT COUNT(*) FROM sqlite_master WHERE type='table' AND name=?1",
                    rusqlite::params![t],
                    |r| r.get(0),
                )
                .map_err(|e| PxError::InvalidRepoDb(e.to_string()))?;
            if exists == 0 {
                return Err(PxError::InvalidRepoDb(format!("missing table: {}", t)));
            }
        }
        Ok(())
    }

    pub fn schema_version(&self) -> Result<i64, PxError> {
        self.conn
            .query_row(
                "SELECT schema_version FROM repo_meta WHERE id = 1",
                [],
                |r| r.get(0),
            )
            .map_err(|e| PxError::InvalidRepoDb(e.to_string()))
    }

    pub fn package_count(&self) -> Result<usize, PxError> {
        let n: i64 = self
            .conn
            .query_row("SELECT COUNT(*) FROM packages", [], |r| r.get(0))
            .map_err(|e| PxError::InvalidRepoDb(e.to_string()))?;
        Ok(n as usize)
    }

    pub fn insert_package(
        &self,
        meta: &PackageMeta,
        filename: &str,
        size: u64,
        sha256: &str,
        repo_url: &str,
    ) -> Result<(), PxError> {
        self.conn
            .execute(
                "INSERT OR REPLACE INTO packages (name, version, epoch, release, arch, description, url, license, sha256, filename, size, repo_url) VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12)",
                rusqlite::params![
                    meta.name,
                    meta.version,
                    meta.epoch as i64,
                    meta.release as i64,
                    meta.arch,
                    meta.description,
                    meta.url,
                    meta.license,
                    // package sha256: use first file's sha or empty; for index, package-level sha256 should be the .px file sha.
                    // M3.3 stores package file sha256 passed separately; here we store a placeholder from meta if available.
                    sha256,
                    filename,
                    size as i64,
                    repo_url
                ],
            )
            .map_err(|e| PxError::InvalidRepoDb(e.to_string()))?;
        // Insert deps
        let pkg_id: i64 = self
            .conn
            .query_row(
                "SELECT id FROM packages WHERE name=?1 AND version=?2 AND epoch=?3 AND release=?4 AND arch=?5",
                rusqlite::params![meta.name, meta.version, meta.epoch as i64, meta.release as i64, meta.arch],
                |r| r.get(0),
            )
            .map_err(|e| PxError::InvalidRepoDb(e.to_string()))?;
        for dep in &meta.depends {
            // parse constraint
            let (dep_name, constraint) = split_constraint(dep);
            self.conn
                .execute(
                    "INSERT INTO package_deps (package_id, dep_name, version_constraint) VALUES (?1,?2,?3)",
                    rusqlite::params![pkg_id, dep_name, constraint],
                )
                .map_err(|e| PxError::InvalidRepoDb(e.to_string()))?;
        }
        for p in &meta.provides {
            self.conn
                .execute(
                    "INSERT INTO package_provides (package_id, provide_name, version) VALUES (?1,?2,?3)",
                    rusqlite::params![pkg_id, p, meta.version],
                )
                .map_err(|e| PxError::InvalidRepoDb(e.to_string()))?;
        }
        for c in &meta.conflicts {
            self.conn
                .execute(
                    "INSERT INTO package_conflicts (package_id, conflict_name, version_constraint) VALUES (?1,?2,?3)",
                    rusqlite::params![pkg_id, c, None::<String>],
                )
                .map_err(|e| PxError::InvalidRepoDb(e.to_string()))?;
        }
        for r in &meta.replaces {
            self.conn
                .execute(
                    "INSERT INTO package_replaces (package_id, replace_name, version_constraint) VALUES (?1,?2,?3)",
                    rusqlite::params![pkg_id, r, None::<String>],
                )
                .map_err(|e| PxError::InvalidRepoDb(e.to_string()))?;
        }
        Ok(())
    }

    pub fn list_packages(&self) -> Result<Vec<(String, String)>, PxError> {
        let mut stmt = self
            .conn
            .prepare("SELECT name, version FROM packages ORDER BY name, version")
            .map_err(|e| PxError::InvalidRepoDb(e.to_string()))?;
        let rows = stmt
            .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))
            .map_err(|e| PxError::InvalidRepoDb(e.to_string()))?;
        let mut out = Vec::new();
        for row in rows {
            out.push(row.map_err(|e| PxError::InvalidRepoDb(e.to_string()))?);
        }
        Ok(out)
    }

    pub fn connection(&self) -> &Connection {
        &self.conn
    }
}

fn split_constraint(dep: &str) -> (String, Option<String>) {
    // Split on first operator.
    let ops = [">=", "<=", ">", "<", "="];
    for op in ops {
        if let Some(pos) = dep.find(op) {
            let name = dep[..pos].trim().to_string();
            let constraint = format!("{}{}", op, dep[pos + op.len()..].trim());
            return (name, Some(constraint));
        }
    }
    (dep.trim().to_string(), None)
}

fn chrono_now() -> String {
    // Simple ISO-ish timestamp without chrono dep.
    use std::time::{SystemTime, UNIX_EPOCH};
    let secs = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    format!("{}", secs)
}
