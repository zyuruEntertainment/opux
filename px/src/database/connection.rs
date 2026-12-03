use crate::config::Config;
use crate::database::schema::create_schema;
use crate::error::PxError;
use rusqlite::Connection;
use std::path::{Path, PathBuf};
use std::time::Duration;

/// Read the schema version from SQLite's built-in `user_version` pragma.
fn read_user_version(conn: &Connection) -> Result<i64, PxError> {
    conn.query_row("PRAGMA user_version", [], |r| r.get(0))
        .map_err(|e| PxError::InvalidInstalledDb(e.to_string()))
}

/// An open connection to the installed-package database.
pub struct InstalledDb {
    conn: Connection,
    path: PathBuf,
}

impl InstalledDb {
    /// Open an existing installed database. Never creates or modifies the file.
    pub fn open(path: &Path) -> Result<Self, PxError> {
        if !path.exists() {
            return Err(PxError::InstalledDbMissing(path.display().to_string()));
        }
        let conn =
            Connection::open(path).map_err(|e| PxError::InvalidInstalledDb(e.to_string()))?;
        Self::apply_pragmas(&conn)?;

        // A successful connection is not proof of a valid database.
        crate::database::validate::validate(&conn)?;

        Ok(Self {
            conn,
            path: path.to_path_buf(),
        })
    }

    /// Open the database at `path`, creating and initializing it only if absent.
    /// An existing database is opened as-is — never recreated or overwritten.
    pub fn open_or_create(path: &Path) -> Result<Self, PxError> {
        if path.exists() {
            return Self::open(path);
        }
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).map_err(PxError::Io)?;
        }
        let conn =
            Connection::open(path).map_err(|e| PxError::InvalidInstalledDb(e.to_string()))?;
        Self::apply_pragmas(&conn)?;
        create_schema(&conn).map_err(|e| PxError::InvalidInstalledDb(e.to_string()))?;

        Ok(Self {
            conn,
            path: path.to_path_buf(),
        })
    }

    /// Open a new connection to the same database file (persistence check).
    pub fn reopen(&self) -> Result<Self, PxError> {
        Self::open(&self.path)
    }

    /// Open using the installed database path from `Config` (`PX_DB_PATH` override).
    pub fn from_config(config: &Config) -> Result<Self, PxError> {
        Self::open_or_create(Path::new(&config.db_path))
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    pub fn schema_version(&self) -> Result<i64, PxError> {
        read_user_version(&self.conn)
    }

    /// Run full read-only validation on this connection.
    pub fn validate(&self) -> Result<(), PxError> {
        crate::database::validate::validate(&self.conn)
    }

    /// Internal access for database operation modules.
    pub(crate) fn connection(&self) -> &Connection {
        &self.conn
    }

    /// Apply PRAGMAs to every newly opened connection.
    fn apply_pragmas(conn: &Connection) -> Result<(), PxError> {
        conn.busy_timeout(Duration::from_secs(5))
            .map_err(|e| PxError::InvalidInstalledDb(e.to_string()))?;
        conn.pragma_update(None, "foreign_keys", "ON")
            .map_err(|e| PxError::InvalidInstalledDb(e.to_string()))?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::database::INSTALLED_SCHEMA_VERSION;

    #[test]
    fn open_or_create_new_database() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("nested").join("installed.db");
        let db = InstalledDb::open_or_create(&path).unwrap();
        assert!(path.exists());
        assert_eq!(db.path(), path);
        assert_eq!(db.schema_version().unwrap(), INSTALLED_SCHEMA_VERSION);
    }

    #[test]
    fn foreign_keys_enabled_on_every_connection() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("installed.db");
        let db = InstalledDb::open_or_create(&path).unwrap();
        let enabled: i64 = db
            .conn
            .query_row("PRAGMA foreign_keys", [], |r| r.get(0))
            .unwrap();
        assert_eq!(enabled, 1);

        let reopened = db.reopen().unwrap();
        let enabled2: i64 = reopened
            .conn
            .query_row("PRAGMA foreign_keys", [], |r| r.get(0))
            .unwrap();
        assert_eq!(enabled2, 1);
    }

    #[test]
    fn reopen_preserves_existing_data() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("installed.db");
        let db = InstalledDb::open_or_create(&path).unwrap();
        db.conn
            .execute(
                "INSERT INTO installed_packages (name, version, epoch, release, arch, sha256, install_date) VALUES ('hello','1.0.0',0,1,'x86_64',?1,'0')",
                ["a".repeat(64)],
            )
            .unwrap();
        drop(db);

        let reopened = InstalledDb::open(&path).unwrap();
        let count: i64 = reopened
            .conn
            .query_row("SELECT COUNT(*) FROM installed_packages", [], |r| r.get(0))
            .unwrap();
        assert_eq!(count, 1);
    }

    #[test]
    fn open_missing_database_returns_specific_error() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("missing.db");
        assert!(matches!(
            InstalledDb::open(&path),
            Err(PxError::InstalledDbMissing(_))
        ));
    }

    #[test]
    fn incompatible_schema_version_rejected_without_modifying_file() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("installed.db");
        {
            let conn = Connection::open(&path).unwrap();
            create_schema(&conn).unwrap();
            conn.pragma_update(None, "user_version", 2_i64).unwrap();
        }
        let bytes_before = std::fs::read(&path).unwrap();

        assert!(matches!(
            InstalledDb::open(&path),
            Err(PxError::InstalledSchemaMismatch {
                expected: 1,
                found: 2
            })
        ));

        let bytes_after = std::fs::read(&path).unwrap();
        assert_eq!(
            bytes_before, bytes_after,
            "database was modified on mismatch"
        );
    }

    #[test]
    fn corrupted_database_is_not_deleted() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("corrupt.db");
        std::fs::write(&path, b"not a sqlite database").unwrap();

        assert!(matches!(
            InstalledDb::open(&path),
            Err(PxError::InvalidInstalledDb(_))
        ));
        assert!(path.exists());
        assert_eq!(
            std::fs::read(&path).unwrap(),
            b"not a sqlite database".to_vec()
        );
    }

    #[test]
    fn open_or_create_does_not_overwrite_existing_database() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("installed.db");
        let db = InstalledDb::open_or_create(&path).unwrap();
        db.conn
            .execute(
                "INSERT INTO installed_packages (name, version, epoch, release, arch, sha256, install_date) VALUES ('keep','1.0.0',0,1,'x86_64',?1,'0')",
                ["a".repeat(64)],
            )
            .unwrap();
        drop(db);

        let again = InstalledDb::open_or_create(&path).unwrap();
        let name: String = again
            .conn
            .query_row("SELECT name FROM installed_packages LIMIT 1", [], |r| {
                r.get(0)
            })
            .unwrap();
        assert_eq!(name, "keep");
    }

    #[test]
    fn from_config_uses_configured_db_path() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("custom.db");
        let config = Config {
            db_path: path.to_string_lossy().to_string(),
            ..Config::default()
        };
        let db = InstalledDb::from_config(&config).unwrap();
        assert_eq!(db.path(), path);
    }

    #[test]
    fn px_db_path_env_override() {
        // Serialized: no other test in this binary reads Config::from_env().
        static LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());
        let _guard = LOCK.lock().unwrap();

        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("env.db");
        std::env::set_var("PX_DB_PATH", &path);
        let config = Config::from_env();
        std::env::remove_var("PX_DB_PATH");

        assert_eq!(config.db_path, path.to_string_lossy());
        let db = InstalledDb::from_config(&config).unwrap();
        assert_eq!(db.path(), path);
    }
}
