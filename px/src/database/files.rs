//! Installed file record CRUD (M3.4.5).

use crate::database::types::{InstalledFile, InstalledFileRecord};
use crate::database::InstalledDb;
use crate::error::PxError;
use rusqlite::{params, OptionalExtension, Row};

const SELECT_COLUMNS: &str = "id, package_id, path, sha256, mode, size, is_dir";

fn row_to_file(row: &Row<'_>) -> rusqlite::Result<InstalledFile> {
    Ok(InstalledFile {
        id: row.get(0)?,
        package_id: row.get(1)?,
        path: row.get(2)?,
        sha256: row.get(3)?,
        mode: row.get(4)?,
        size: row.get::<_, i64>(5)? as u64,
        is_dir: row.get::<_, i64>(6)? != 0,
    })
}

impl InstalledDb {
    /// Insert an installed file record.
    pub fn insert_file(&self, file: &InstalledFileRecord) -> Result<i64, PxError> {
        let conn = self.connection();
        let exists: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM installed_packages WHERE id=?1",
                [file.package_id],
                |r| r.get(0),
            )
            .map_err(|e| PxError::InvalidInstalledDb(e.to_string()))?;
        if exists == 0 {
            return Err(PxError::InstalledValidation(format!(
                "unknown package_id: {}",
                file.package_id
            )));
        }
        let result = conn.execute(
            "INSERT INTO installed_files \
             (package_id, path, sha256, mode, size, is_dir) VALUES (?1,?2,?3,?4,?5,?6)",
            params![
                file.package_id,
                file.path,
                file.sha256,
                file.mode,
                file.size as i64,
                i64::from(file.is_dir),
            ],
        );
        match result {
            Ok(_) => Ok(conn.last_insert_rowid()),
            Err(e) => {
                if e.to_string()
                    .contains("UNIQUE constraint failed: installed_files.path")
                {
                    Err(PxError::DuplicateFileOwner(file.path.clone()))
                } else {
                    Err(PxError::InvalidInstalledDb(e.to_string()))
                }
            }
        }
    }

    /// Retrieve installed files owned by a package.
    pub fn list_files(&self, package_id: i64) -> Result<Vec<InstalledFile>, PxError> {
        let conn = self.connection();
        let sql = format!(
            "SELECT {} FROM installed_files WHERE package_id = ?1 ORDER BY path",
            SELECT_COLUMNS
        );
        let mut stmt = conn
            .prepare(&sql)
            .map_err(|e| PxError::InvalidInstalledDb(e.to_string()))?;
        let rows = stmt
            .query_map(params![package_id], row_to_file)
            .map_err(|e| PxError::InvalidInstalledDb(e.to_string()))?;
        let mut out = Vec::new();
        for row in rows {
            out.push(row.map_err(|e| PxError::InvalidInstalledDb(e.to_string()))?);
        }
        Ok(out)
    }

    /// Retrieve an installed file by its exact path.
    pub fn get_file_by_path(&self, path: &str) -> Result<Option<InstalledFile>, PxError> {
        let conn = self.connection();
        let sql = format!(
            "SELECT {} FROM installed_files WHERE path = ?1",
            SELECT_COLUMNS
        );
        let mut stmt = conn
            .prepare(&sql)
            .map_err(|e| PxError::InvalidInstalledDb(e.to_string()))?;
        stmt.query_row(params![path], row_to_file)
            .optional()
            .map_err(|e| PxError::InvalidInstalledDb(e.to_string()))
    }

    /// Retrieve an installed file by its database ID.
    pub fn get_file_by_id(&self, id: i64) -> Result<Option<InstalledFile>, PxError> {
        let conn = self.connection();
        let sql = format!(
            "SELECT {} FROM installed_files WHERE id = ?1",
            SELECT_COLUMNS
        );
        let mut stmt = conn
            .prepare(&sql)
            .map_err(|e| PxError::InvalidInstalledDb(e.to_string()))?;
        stmt.query_row(params![id], row_to_file)
            .optional()
            .map_err(|e| PxError::InvalidInstalledDb(e.to_string()))
    }

    /// List all installed files ordered by path.
    pub fn list_all_files(&self) -> Result<Vec<InstalledFile>, PxError> {
        let conn = self.connection();
        let sql = format!(
            "SELECT {} FROM installed_files ORDER BY path",
            SELECT_COLUMNS
        );
        let mut stmt = conn
            .prepare(&sql)
            .map_err(|e| PxError::InvalidInstalledDb(e.to_string()))?;
        let rows = stmt
            .query_map([], row_to_file)
            .map_err(|e| PxError::InvalidInstalledDb(e.to_string()))?;
        let mut out = Vec::new();
        for row in rows {
            out.push(row.map_err(|e| PxError::InvalidInstalledDb(e.to_string()))?);
        }
        Ok(out)
    }

    /// Find the package name that owns an installed path.
    pub fn find_file_owner(&self, path: &str) -> Result<Option<String>, PxError> {
        self.connection()
            .query_row(
                "SELECT p.name FROM installed_files f \
                 JOIN installed_packages p ON p.id = f.package_id WHERE f.path = ?1",
                params![path],
                |r| r.get(0),
            )
            .optional()
            .map_err(|e| PxError::InvalidInstalledDb(e.to_string()))
    }

    /// Delete an installed file record by path.
    pub fn delete_file_by_path(&self, path: &str) -> Result<(), PxError> {
        let changed = self
            .connection()
            .execute("DELETE FROM installed_files WHERE path = ?1", params![path])
            .map_err(|e| PxError::InvalidInstalledDb(e.to_string()))?;
        if changed == 0 {
            return Err(PxError::InstalledValidation(format!(
                "file not found: {}",
                path
            )));
        }
        Ok(())
    }

    /// Delete an installed file record by ID.
    pub fn delete_file_by_id(&self, id: i64) -> Result<(), PxError> {
        let changed = self
            .connection()
            .execute("DELETE FROM installed_files WHERE id = ?1", params![id])
            .map_err(|e| PxError::InvalidInstalledDb(e.to_string()))?;
        if changed == 0 {
            return Err(PxError::InstalledValidation(format!(
                "file record not found: {}",
                id
            )));
        }
        Ok(())
    }

    /// Remove all installed file records belonging to a package.
    pub fn remove_files(&self, package_id: i64) -> Result<usize, PxError> {
        let changed = self
            .connection()
            .execute(
                "DELETE FROM installed_files WHERE package_id = ?1",
                params![package_id],
            )
            .map_err(|e| PxError::InvalidInstalledDb(e.to_string()))?;
        Ok(changed)
    }

    /// Count installed file records.
    pub fn file_count(&self) -> Result<usize, PxError> {
        let count: i64 = self
            .connection()
            .query_row("SELECT COUNT(*) FROM installed_files", [], |r| r.get(0))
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

    fn file(pid: i64, path: &str) -> InstalledFileRecord {
        InstalledFileRecord {
            package_id: pid,
            path: path.to_string(),
            sha256: "a".repeat(64),
            mode: "0755".to_string(),
            size: 10,
            is_dir: false,
        }
    }

    #[test]
    fn insert_and_query_files() {
        let database = db();
        let pid = pkg(&database, "hello");
        let id = database.insert_file(&file(pid, "/usr/bin/hello")).unwrap();
        assert!(id > 0);
        assert_eq!(database.list_files(pid).unwrap().len(), 1);
        assert_eq!(database.list_all_files().unwrap().len(), 1);
        assert_eq!(database.file_count().unwrap(), 1);
        assert!(database
            .get_file_by_path("/usr/bin/hello")
            .unwrap()
            .is_some());
        assert!(database.get_file_by_id(id).unwrap().is_some());
        assert!(database.get_file_by_id(999).unwrap().is_none());
    }

    #[test]
    fn empty_results() {
        let database = db();
        let pid = pkg(&database, "hello");
        assert!(database.list_files(pid).unwrap().is_empty());
        assert!(database.list_all_files().unwrap().is_empty());
        assert_eq!(database.file_count().unwrap(), 0);
        assert!(database.find_file_owner("/none").unwrap().is_none());
    }

    #[test]
    fn duplicate_path_rejected() {
        let database = db();
        let pid = pkg(&database, "hello");
        database.insert_file(&file(pid, "/usr/bin/hello")).unwrap();
        assert!(matches!(
            database.insert_file(&file(pid, "/usr/bin/hello")),
            Err(PxError::DuplicateFileOwner(_))
        ));
        assert_eq!(database.file_count().unwrap(), 1);
    }

    #[test]
    fn invalid_package_reference_rejected() {
        let database = db();
        assert!(matches!(
            database.insert_file(&file(999, "/usr/bin/x")),
            Err(PxError::InstalledValidation(_))
        ));
        assert_eq!(database.file_count().unwrap(), 0);
    }

    #[test]
    fn delete_and_owner_lookup() {
        let database = db();
        let pid = pkg(&database, "hello");
        database.insert_file(&file(pid, "/usr/bin/hello")).unwrap();
        assert_eq!(
            database.find_file_owner("/usr/bin/hello").unwrap().unwrap(),
            "hello"
        );
        database.delete_file_by_path("/usr/bin/hello").unwrap();
        assert!(database
            .find_file_owner("/usr/bin/hello")
            .unwrap()
            .is_none());
    }

    #[test]
    fn delete_by_id_and_remove_files() {
        let database = db();
        let pid = pkg(&database, "hello");
        let id = database.insert_file(&file(pid, "/usr/bin/a")).unwrap();
        database.insert_file(&file(pid, "/usr/bin/b")).unwrap();
        database.delete_file_by_id(id).unwrap();
        assert_eq!(database.file_count().unwrap(), 1);
        assert_eq!(database.remove_files(pid).unwrap(), 1);
        assert_eq!(database.file_count().unwrap(), 0);
    }

    #[test]
    fn failed_write_preserves_data() {
        let database = db();
        let pid = pkg(&database, "hello");
        database.insert_file(&file(pid, "/usr/bin/a")).unwrap();
        assert!(database.insert_file(&file(pid, "/usr/bin/a")).is_err());
        assert_eq!(database.file_count().unwrap(), 1);
        assert!(database.get_file_by_path("/usr/bin/a").unwrap().is_some());
    }

    #[test]
    fn package_delete_cascades_files() {
        let database = db();
        let pid = pkg(&database, "hello");
        database.insert_file(&file(pid, "/usr/bin/a")).unwrap();
        database.delete_package("hello").unwrap();
        assert_eq!(database.file_count().unwrap(), 0);
    }
}
