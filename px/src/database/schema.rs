use crate::database::INSTALLED_SCHEMA_VERSION;
use rusqlite::Connection;

pub const CREATE_INSTALLED_PACKAGES: &str = r#"
CREATE TABLE IF NOT EXISTS installed_packages (
    id INTEGER PRIMARY KEY,
    name TEXT NOT NULL UNIQUE CHECK (length(name) > 0),
    version TEXT NOT NULL CHECK (length(version) > 0),
    epoch INTEGER NOT NULL DEFAULT 0 CHECK (epoch >= 0),
    release INTEGER NOT NULL DEFAULT 1 CHECK (release >= 1),
    arch TEXT NOT NULL CHECK (length(arch) > 0),
    description TEXT,
    url TEXT,
    license TEXT,
    sha256 TEXT NOT NULL CHECK (length(sha256) = 64 AND sha256 NOT GLOB '*[^0-9a-fA-F]*'),
    install_date TEXT NOT NULL CHECK (length(install_date) > 0)
);
"#;

pub const CREATE_INSTALLED_FILES: &str = r#"
CREATE TABLE IF NOT EXISTS installed_files (
    id INTEGER PRIMARY KEY,
    package_id INTEGER NOT NULL REFERENCES installed_packages(id) ON DELETE CASCADE,
    path TEXT NOT NULL UNIQUE CHECK (path GLOB '/*' AND path NOT GLOB '*..*'),
    sha256 TEXT NOT NULL CHECK (length(sha256) = 64 AND sha256 NOT GLOB '*[^0-9a-fA-F]*'),
    mode TEXT NOT NULL CHECK (length(mode) > 0),
    size INTEGER NOT NULL CHECK (size >= 0),
    is_dir INTEGER NOT NULL DEFAULT 0 CHECK (is_dir IN (0,1))
);
"#;

pub const CREATE_INSTALLED_DEPS: &str = r#"
CREATE TABLE IF NOT EXISTS installed_deps (
    package_id INTEGER NOT NULL REFERENCES installed_packages(id) ON DELETE CASCADE,
    dep_name TEXT NOT NULL CHECK (length(dep_name) > 0),
    version_constraint TEXT,
    UNIQUE(package_id, dep_name)
);
"#;

pub const CREATE_TRANSACTIONS: &str = r#"
CREATE TABLE IF NOT EXISTS transactions (
    id INTEGER PRIMARY KEY,
    timestamp TEXT NOT NULL CHECK (length(timestamp) > 0),
    type TEXT NOT NULL CHECK (type IN ('install','remove','upgrade')),
    status TEXT NOT NULL CHECK (status IN ('pending','committed','rolled_back','failed')),
    packages TEXT NOT NULL CHECK (length(packages) > 0)
);
"#;

pub const CREATE_TRANSACTION_FILES: &str = r#"
CREATE TABLE IF NOT EXISTS transaction_files (
    id INTEGER PRIMARY KEY,
    transaction_id INTEGER NOT NULL REFERENCES transactions(id) ON DELETE CASCADE,
    path TEXT NOT NULL CHECK (length(path) > 0),
    action TEXT NOT NULL CHECK (action IN ('added','modified','removed')),
    backup_path TEXT,
    UNIQUE(transaction_id, path, action)
);
"#;

pub const CREATE_INDEXES: &str = r#"
CREATE INDEX IF NOT EXISTS idx_installed_files_package ON installed_files(package_id);
CREATE INDEX IF NOT EXISTS idx_installed_deps_name ON installed_deps(dep_name);
CREATE INDEX IF NOT EXISTS idx_transactions_status ON transactions(status);
CREATE INDEX IF NOT EXISTS idx_transaction_files_tx ON transaction_files(transaction_id);
"#;

pub const INSTALLED_REQUIRED_INDEXES: &[&str] = &[
    "idx_installed_files_package",
    "idx_installed_deps_name",
    "idx_transactions_status",
    "idx_transaction_files_tx",
];

pub const INSTALLED_REQUIRED_TABLES: &[&str] = &[
    "installed_packages",
    "installed_files",
    "installed_deps",
    "transactions",
    "transaction_files",
];

pub const INSTALLED_REQUIRED_COLUMNS: &[(&str, &[(&str, &str)])] = &[
    (
        "installed_packages",
        &[
            ("id", "INTEGER"),
            ("name", "TEXT"),
            ("version", "TEXT"),
            ("epoch", "INTEGER"),
            ("release", "INTEGER"),
            ("arch", "TEXT"),
            ("sha256", "TEXT"),
            ("install_date", "TEXT"),
        ],
    ),
    (
        "installed_files",
        &[
            ("id", "INTEGER"),
            ("package_id", "INTEGER"),
            ("path", "TEXT"),
            ("sha256", "TEXT"),
            ("mode", "TEXT"),
            ("size", "INTEGER"),
            ("is_dir", "INTEGER"),
        ],
    ),
    (
        "installed_deps",
        &[("package_id", "INTEGER"), ("dep_name", "TEXT")],
    ),
    (
        "transactions",
        &[
            ("id", "INTEGER"),
            ("timestamp", "TEXT"),
            ("type", "TEXT"),
            ("status", "TEXT"),
            ("packages", "TEXT"),
        ],
    ),
    (
        "transaction_files",
        &[
            ("id", "INTEGER"),
            ("transaction_id", "INTEGER"),
            ("path", "TEXT"),
            ("action", "TEXT"),
        ],
    ),
];

/// Create all five installed-database tables, indexes, and set the schema version.
pub fn create_schema(conn: &Connection) -> Result<(), rusqlite::Error> {
    conn.execute_batch(CREATE_INSTALLED_PACKAGES)?;
    conn.execute_batch(CREATE_INSTALLED_FILES)?;
    conn.execute_batch(CREATE_INSTALLED_DEPS)?;
    conn.execute_batch(CREATE_TRANSACTIONS)?;
    conn.execute_batch(CREATE_TRANSACTION_FILES)?;
    conn.execute_batch(CREATE_INDEXES)?;
    conn.pragma_update(None, "user_version", INSTALLED_SCHEMA_VERSION)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn create_schema_creates_tables_indexes_and_version() {
        let conn = Connection::open_in_memory().unwrap();
        create_schema(&conn).unwrap();

        for table in INSTALLED_REQUIRED_TABLES {
            let count: i64 = conn
                .query_row(
                    "SELECT COUNT(*) FROM sqlite_master WHERE type='table' AND name=?1",
                    rusqlite::params![table],
                    |r| r.get(0),
                )
                .unwrap();
            assert_eq!(count, 1, "missing table: {}", table);
        }

        for idx in [
            "idx_installed_files_package",
            "idx_installed_deps_name",
            "idx_transactions_status",
            "idx_transaction_files_tx",
        ] {
            let count: i64 = conn
                .query_row(
                    "SELECT COUNT(*) FROM sqlite_master WHERE type='index' AND name=?1",
                    rusqlite::params![idx],
                    |r| r.get(0),
                )
                .unwrap();
            assert_eq!(count, 1, "missing index: {}", idx);
        }

        let version: i64 = conn
            .query_row("PRAGMA user_version", [], |r| r.get(0))
            .unwrap();
        assert_eq!(version, INSTALLED_SCHEMA_VERSION);
    }

    #[test]
    fn schema_enforces_unique_package_and_file_owner() {
        let conn = Connection::open_in_memory().unwrap();
        create_schema(&conn).unwrap();
        conn.execute(
            "INSERT INTO installed_packages (name, version, epoch, release, arch, sha256, install_date) VALUES ('a','1.0.0',0,1,'x86_64',?1,'0')",
            ["a".repeat(64)],
        )
        .unwrap();
        assert!(conn
            .execute(
                "INSERT INTO installed_packages (name, version, epoch, release, arch, sha256, install_date) VALUES ('a','2.0.0',0,1,'x86_64',?1,'0')",
                ["b".repeat(64)],
            )
            .is_err());

        conn.execute(
            "INSERT INTO installed_files (package_id, path, sha256, mode, size, is_dir) VALUES (1,'/usr/bin/a',?1,'0755',10,0)",
            ["a".repeat(64)],
        )
        .unwrap();
        assert!(conn
            .execute(
                "INSERT INTO installed_files (package_id, path, sha256, mode, size, is_dir) VALUES (1,'/usr/bin/a',?1,'0755',10,0)",
                ["a".repeat(64)],
            )
            .is_err());
    }
}
