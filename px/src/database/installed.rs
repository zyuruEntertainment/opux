//! Installed package metadata CRUD (M3.4.4).

use crate::database::types::{InstalledPackage, InstalledPackageRecord};
use crate::database::InstalledDb;
use crate::error::PxError;
use rusqlite::{params, OptionalExtension, Row};

const SELECT_COLUMNS: &str =
    "id, name, version, epoch, release, arch, description, url, license, sha256, install_date";

fn row_to_package(row: &Row<'_>) -> rusqlite::Result<InstalledPackage> {
    Ok(InstalledPackage {
        id: row.get(0)?,
        name: row.get(1)?,
        version: row.get(2)?,
        epoch: row.get::<_, i64>(3)? as u32,
        release: row.get::<_, i64>(4)? as u32,
        arch: row.get(5)?,
        description: row.get(6)?,
        url: row.get(7)?,
        license: row.get(8)?,
        sha256: row.get(9)?,
        install_date: row.get(10)?,
    })
}

fn map_write_error(err: rusqlite::Error, name: &str) -> PxError {
    if err
        .to_string()
        .contains("UNIQUE constraint failed: installed_packages.name")
    {
        PxError::DuplicateInstalledPackage(name.to_string())
    } else {
        PxError::InvalidInstalledDb(err.to_string())
    }
}

impl InstalledDb {
    /// Insert a new installed package record.
    pub fn insert_package(&self, pkg: &InstalledPackageRecord) -> Result<i64, PxError> {
        let conn = self.connection();
        conn.execute(
            "INSERT INTO installed_packages \
             (name, version, epoch, release, arch, description, url, license, sha256, install_date) \
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
            params![
                pkg.name,
                pkg.version,
                pkg.epoch as i64,
                pkg.release as i64,
                pkg.arch,
                pkg.description,
                pkg.url,
                pkg.license,
                pkg.sha256,
                pkg.install_date,
            ],
        )
        .map_err(|e| map_write_error(e, &pkg.name))?;
        Ok(conn.last_insert_rowid())
    }

    /// Retrieve an installed package by its database ID.
    pub fn get_package_by_id(&self, id: i64) -> Result<Option<InstalledPackage>, PxError> {
        let conn = self.connection();
        let sql = format!(
            "SELECT {} FROM installed_packages WHERE id = ?1",
            SELECT_COLUMNS
        );
        let mut stmt = conn
            .prepare(&sql)
            .map_err(|e| PxError::InvalidInstalledDb(e.to_string()))?;
        stmt.query_row(params![id], row_to_package)
            .optional()
            .map_err(|e| PxError::InvalidInstalledDb(e.to_string()))
    }

    /// Retrieve an installed package by name.
    pub fn get_package(&self, name: &str) -> Result<Option<InstalledPackage>, PxError> {
        let conn = self.connection();
        let sql = format!(
            "SELECT {} FROM installed_packages WHERE name = ?1",
            SELECT_COLUMNS
        );
        let mut stmt = conn
            .prepare(&sql)
            .map_err(|e| PxError::InvalidInstalledDb(e.to_string()))?;
        stmt.query_row(params![name], row_to_package)
            .optional()
            .map_err(|e| PxError::InvalidInstalledDb(e.to_string()))
    }

    /// List all installed packages ordered by name.
    pub fn list_packages(&self) -> Result<Vec<InstalledPackage>, PxError> {
        let conn = self.connection();
        let sql = format!(
            "SELECT {} FROM installed_packages ORDER BY name",
            SELECT_COLUMNS
        );
        let mut stmt = conn
            .prepare(&sql)
            .map_err(|e| PxError::InvalidInstalledDb(e.to_string()))?;
        let rows = stmt
            .query_map([], row_to_package)
            .map_err(|e| PxError::InvalidInstalledDb(e.to_string()))?;
        let mut out = Vec::new();
        for row in rows {
            out.push(row.map_err(|e| PxError::InvalidInstalledDb(e.to_string()))?);
        }
        Ok(out)
    }

    /// Update mutable metadata of an installed package, identified by name.
    /// The package name itself is the identity and is not changed.
    pub fn update_package(&self, pkg: &InstalledPackageRecord) -> Result<(), PxError> {
        let conn = self.connection();
        let changed = conn
            .execute(
                "UPDATE installed_packages SET version = ?2, epoch = ?3, release = ?4, \
                 arch = ?5, description = ?6, url = ?7, license = ?8, sha256 = ?9, \
                 install_date = ?10 WHERE name = ?1",
                params![
                    pkg.name,
                    pkg.version,
                    pkg.epoch as i64,
                    pkg.release as i64,
                    pkg.arch,
                    pkg.description,
                    pkg.url,
                    pkg.license,
                    pkg.sha256,
                    pkg.install_date,
                ],
            )
            .map_err(|e| map_write_error(e, &pkg.name))?;
        if changed == 0 {
            return Err(PxError::InstalledValidation(format!(
                "package not found: {}",
                pkg.name
            )));
        }
        Ok(())
    }

    /// Delete an installed package by name. Dependent rows are removed by FK cascade.
    pub fn delete_package(&self, name: &str) -> Result<(), PxError> {
        let conn = self.connection();
        let changed = conn
            .execute(
                "DELETE FROM installed_packages WHERE name = ?1",
                params![name],
            )
            .map_err(|e| PxError::InvalidInstalledDb(e.to_string()))?;
        if changed == 0 {
            return Err(PxError::InstalledValidation(format!(
                "package not found: {}",
                name
            )));
        }
        Ok(())
    }

    /// Count installed packages.
    pub fn package_count(&self) -> Result<usize, PxError> {
        let count: i64 = self
            .connection()
            .query_row("SELECT COUNT(*) FROM installed_packages", [], |r| r.get(0))
            .map_err(|e| PxError::InvalidInstalledDb(e.to_string()))?;
        Ok(count as usize)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn record(name: &str, version: &str) -> InstalledPackageRecord {
        InstalledPackageRecord {
            name: name.to_string(),
            version: version.to_string(),
            epoch: 0,
            release: 1,
            arch: "x86_64".to_string(),
            description: None,
            url: None,
            license: None,
            sha256: "a".repeat(64),
            install_date: "0".to_string(),
        }
    }

    fn db() -> InstalledDb {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("installed.db");
        let database = InstalledDb::open_or_create(&path).unwrap();
        std::mem::forget(dir);
        database
    }

    #[test]
    fn insert_and_get_by_name() {
        let database = db();
        let id = database.insert_package(&record("hello", "1.0.0")).unwrap();
        assert!(id > 0);
        let pkg = database.get_package("hello").unwrap().unwrap();
        assert_eq!(pkg.name, "hello");
        assert_eq!(pkg.version, "1.0.0");
        assert_eq!(pkg.id, id);
    }

    #[test]
    fn get_by_id() {
        let database = db();
        let id = database.insert_package(&record("hello", "1.0.0")).unwrap();
        let pkg = database.get_package_by_id(id).unwrap().unwrap();
        assert_eq!(pkg.name, "hello");
        assert!(database.get_package_by_id(999).unwrap().is_none());
    }

    #[test]
    fn list_and_empty_list() {
        let database = db();
        assert!(database.list_packages().unwrap().is_empty());
        database.insert_package(&record("zeta", "1.0.0")).unwrap();
        database.insert_package(&record("alpha", "1.0.0")).unwrap();
        let list = database.list_packages().unwrap();
        assert_eq!(list.len(), 2);
        assert_eq!(list[0].name, "alpha");
        assert_eq!(database.package_count().unwrap(), 2);
    }

    #[test]
    fn duplicate_name_rejected() {
        let database = db();
        database.insert_package(&record("hello", "1.0.0")).unwrap();
        assert!(matches!(
            database.insert_package(&record("hello", "2.0.0")),
            Err(PxError::DuplicateInstalledPackage(_))
        ));
        assert_eq!(database.package_count().unwrap(), 1);
    }

    #[test]
    fn missing_records_handled() {
        let database = db();
        assert!(database.get_package("missing").unwrap().is_none());
        assert!(matches!(
            database.delete_package("missing"),
            Err(PxError::InstalledValidation(_))
        ));
        assert!(matches!(
            database.update_package(&record("missing", "1.0.0")),
            Err(PxError::InstalledValidation(_))
        ));
    }

    #[test]
    fn update_supported_metadata() {
        let database = db();
        database.insert_package(&record("hello", "1.0.0")).unwrap();
        let mut updated = record("hello", "2.0.0");
        updated.epoch = 1;
        updated.release = 2;
        database.update_package(&updated).unwrap();
        let pkg = database.get_package("hello").unwrap().unwrap();
        assert_eq!(pkg.version, "2.0.0");
        assert_eq!(pkg.epoch, 1);
        assert_eq!(pkg.release, 2);
    }

    #[test]
    fn delete_package() {
        let database = db();
        database.insert_package(&record("hello", "1.0.0")).unwrap();
        database.insert_package(&record("other", "1.0.0")).unwrap();
        database.delete_package("hello").unwrap();
        assert!(database.get_package("hello").unwrap().is_none());
        assert_eq!(database.package_count().unwrap(), 1);
        assert!(database.get_package("other").unwrap().is_some());
    }

    #[test]
    fn failed_operation_keeps_data_consistent() {
        let database = db();
        database.insert_package(&record("hello", "1.0.0")).unwrap();
        let before = database.get_package("hello").unwrap().unwrap();
        assert!(database.insert_package(&record("hello", "9.9.9")).is_err());
        let after = database.get_package("hello").unwrap().unwrap();
        assert_eq!(before, after);
    }

    #[test]
    fn parameterized_input_handled_safely() {
        let database = db();
        let unusual = record("lib-test+quote'name", "1.0.0");
        database.insert_package(&unusual).unwrap();
        let found = database
            .get_package("lib-test+quote'name")
            .unwrap()
            .unwrap();
        assert_eq!(found.name, unusual.name);
    }
}
