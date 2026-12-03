//! Installed dependency record CRUD (M3.4.5).

use crate::database::types::DependencyRecord;
use crate::database::InstalledDb;
use crate::error::PxError;
use rusqlite::{params, Row};

fn row_to_dep(row: &Row<'_>) -> rusqlite::Result<DependencyRecord> {
    Ok(DependencyRecord {
        package_id: row.get(0)?,
        dep_name: row.get(1)?,
        version_constraint: row.get(2)?,
    })
}

impl InstalledDb {
    /// Insert a dependency record for an installed package.
    pub fn insert_dep(
        &self,
        package_id: i64,
        dep_name: &str,
        version_constraint: Option<&str>,
    ) -> Result<(), PxError> {
        let conn = self.connection();
        let exists: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM installed_packages WHERE id=?1",
                [package_id],
                |r| r.get(0),
            )
            .map_err(|e| PxError::InvalidInstalledDb(e.to_string()))?;
        if exists == 0 {
            return Err(PxError::InstalledValidation(format!(
                "unknown package_id: {}",
                package_id
            )));
        }
        conn.execute(
            "INSERT INTO installed_deps (package_id, dep_name, version_constraint) VALUES (?1,?2,?3)",
            params![package_id, dep_name, version_constraint],
        )
        .map_err(|e| {
            if e.to_string().contains("UNIQUE constraint failed: installed_deps") {
                PxError::InstalledValidation(format!(
                    "duplicate dependency: {} -> {}",
                    package_id, dep_name
                ))
            } else {
                PxError::InvalidInstalledDb(e.to_string())
            }
        })?;
        Ok(())
    }

    /// Retrieve dependencies declared by a package.
    pub fn list_deps(&self, package_id: i64) -> Result<Vec<DependencyRecord>, PxError> {
        let conn = self.connection();
        let mut stmt = conn
            .prepare(
                "SELECT package_id, dep_name, version_constraint FROM installed_deps \
                 WHERE package_id = ?1 ORDER BY dep_name",
            )
            .map_err(|e| PxError::InvalidInstalledDb(e.to_string()))?;
        let rows = stmt
            .query_map(params![package_id], row_to_dep)
            .map_err(|e| PxError::InvalidInstalledDb(e.to_string()))?;
        let mut out = Vec::new();
        for row in rows {
            out.push(row.map_err(|e| PxError::InvalidInstalledDb(e.to_string()))?);
        }
        Ok(out)
    }

    /// List all dependency records.
    pub fn list_all_deps(&self) -> Result<Vec<DependencyRecord>, PxError> {
        let conn = self.connection();
        let mut stmt = conn
            .prepare("SELECT package_id, dep_name, version_constraint FROM installed_deps ORDER BY package_id, dep_name")
            .map_err(|e| PxError::InvalidInstalledDb(e.to_string()))?;
        let rows = stmt
            .query_map([], row_to_dep)
            .map_err(|e| PxError::InvalidInstalledDb(e.to_string()))?;
        let mut out = Vec::new();
        for row in rows {
            out.push(row.map_err(|e| PxError::InvalidInstalledDb(e.to_string()))?);
        }
        Ok(out)
    }

    /// Check whether a package declares a specific dependency.
    pub fn has_dep(&self, package_id: i64, dep_name: &str) -> Result<bool, PxError> {
        let count: i64 = self
            .connection()
            .query_row(
                "SELECT COUNT(*) FROM installed_deps WHERE package_id = ?1 AND dep_name = ?2",
                params![package_id, dep_name],
                |r| r.get(0),
            )
            .map_err(|e| PxError::InvalidInstalledDb(e.to_string()))?;
        Ok(count > 0)
    }

    /// Delete all dependency records for a package.
    pub fn remove_deps(&self, package_id: i64) -> Result<usize, PxError> {
        let changed = self
            .connection()
            .execute(
                "DELETE FROM installed_deps WHERE package_id = ?1",
                params![package_id],
            )
            .map_err(|e| PxError::InvalidInstalledDb(e.to_string()))?;
        Ok(changed)
    }

    /// Count dependency records.
    pub fn dep_count(&self) -> Result<usize, PxError> {
        let count: i64 = self
            .connection()
            .query_row("SELECT COUNT(*) FROM installed_deps", [], |r| r.get(0))
            .map_err(|e| PxError::InvalidInstalledDb(e.to_string()))?;
        Ok(count as usize)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::database::types::InstalledPackageRecord;

    fn db() -> InstalledDb {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("installed.db");
        let database = InstalledDb::open_or_create(&path).unwrap();
        std::mem::forget(dir);
        database
    }

    fn pkg(database: &InstalledDb, name: &str) -> i64 {
        database
            .insert_package(&InstalledPackageRecord {
                name: name.to_string(),
                version: "1.0.0".to_string(),
                epoch: 0,
                release: 1,
                arch: "x86_64".to_string(),
                description: None,
                url: None,
                license: None,
                sha256: "a".repeat(64),
                install_date: "0".to_string(),
            })
            .unwrap()
    }

    #[test]
    fn insert_and_query_deps() {
        let database = db();
        let pid = pkg(&database, "hello");
        database.insert_dep(pid, "libc", Some(">=2.0")).unwrap();
        database.insert_dep(pid, "zlib", None).unwrap();
        let deps = database.list_deps(pid).unwrap();
        assert_eq!(deps.len(), 2);
        assert_eq!(database.list_all_deps().unwrap().len(), 2);
        assert_eq!(database.dep_count().unwrap(), 2);
        assert!(database.has_dep(pid, "libc").unwrap());
        assert!(!database.has_dep(pid, "missing").unwrap());
    }

    #[test]
    fn empty_results() {
        let database = db();
        let pid = pkg(&database, "hello");
        assert!(database.list_deps(pid).unwrap().is_empty());
        assert!(database.list_all_deps().unwrap().is_empty());
        assert_eq!(database.dep_count().unwrap(), 0);
    }

    #[test]
    fn duplicate_dep_rejected() {
        let database = db();
        let pid = pkg(&database, "hello");
        database.insert_dep(pid, "libc", None).unwrap();
        assert!(matches!(
            database.insert_dep(pid, "libc", Some(">=1")),
            Err(PxError::InstalledValidation(_))
        ));
        assert_eq!(database.dep_count().unwrap(), 1);
    }

    #[test]
    fn invalid_package_reference_rejected() {
        let database = db();
        assert!(matches!(
            database.insert_dep(999, "libc", None),
            Err(PxError::InstalledValidation(_))
        ));
        assert_eq!(database.dep_count().unwrap(), 0);
    }

    #[test]
    fn remove_deps() {
        let database = db();
        let pid = pkg(&database, "hello");
        database.insert_dep(pid, "libc", None).unwrap();
        database.insert_dep(pid, "zlib", None).unwrap();
        assert_eq!(database.remove_deps(pid).unwrap(), 2);
        assert_eq!(database.dep_count().unwrap(), 0);
    }

    #[test]
    fn package_delete_cascades_deps() {
        let database = db();
        let pid = pkg(&database, "hello");
        database.insert_dep(pid, "libc", None).unwrap();
        database.delete_package("hello").unwrap();
        assert_eq!(database.dep_count().unwrap(), 0);
    }

    #[test]
    fn failed_write_preserves_data() {
        let database = db();
        let pid = pkg(&database, "hello");
        database.insert_dep(pid, "libc", None).unwrap();
        assert!(database.insert_dep(pid, "libc", None).is_err());
        let deps = database.list_deps(pid).unwrap();
        assert_eq!(deps.len(), 1);
        assert_eq!(deps[0].dep_name, "libc");
    }
}
