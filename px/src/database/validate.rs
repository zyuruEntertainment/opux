//! Read-only validation for the installed package database (M3.4.3).

use crate::database::schema::INSTALLED_REQUIRED_INDEXES;
use crate::database::{INSTALLED_REQUIRED_COLUMNS, INSTALLED_REQUIRED_TABLES};
use crate::error::PxError;
use crate::repository::validate::{
    validate_arch, validate_package_name, validate_sha256, validate_version,
};
use rusqlite::Connection;

/// Full validation of an installed database. Read-only: only SELECT/PRAGMA.
pub fn validate(conn: &Connection) -> Result<(), PxError> {
    validate_integrity(conn)?;
    validate_schema_version(conn)?;
    validate_columns(conn)?;
    validate_unique_indexes(conn)?;
    validate_package_rows(conn)?;
    validate_file_rows(conn)?;
    validate_dep_rows(conn)?;
    validate_transaction_rows(conn)?;
    validate_transaction_file_rows(conn)?;
    Ok(())
}

fn validate_integrity(conn: &Connection) -> Result<(), PxError> {
    let integrity: String = conn
        .query_row("PRAGMA integrity_check", [], |r| r.get(0))
        .map_err(|e| PxError::InvalidInstalledDb(e.to_string()))?;
    if integrity != "ok" {
        return Err(PxError::InstalledValidation(format!(
            "integrity_check: {}",
            integrity
        )));
    }
    let mut stmt = conn
        .prepare("PRAGMA foreign_key_check")
        .map_err(|e| PxError::InvalidInstalledDb(e.to_string()))?;
    let rows = stmt
        .query_map([], |_| Ok(()))
        .map_err(|e| PxError::InvalidInstalledDb(e.to_string()))?;
    let mut count = 0;
    for _ in rows {
        count += 1;
    }
    if count > 0 {
        return Err(PxError::InstalledValidation(
            "foreign key violations".into(),
        ));
    }
    Ok(())
}

fn validate_schema_version(conn: &Connection) -> Result<(), PxError> {
    let found: i64 = conn
        .query_row("PRAGMA user_version", [], |r| r.get(0))
        .map_err(|e| PxError::InvalidInstalledDb(e.to_string()))?;
    if found != crate::database::INSTALLED_SCHEMA_VERSION {
        return Err(PxError::InstalledSchemaMismatch {
            expected: crate::database::INSTALLED_SCHEMA_VERSION,
            found,
        });
    }
    Ok(())
}

/// Required tables, indexes, columns, declared types, and primary keys.
pub fn validate_columns(conn: &Connection) -> Result<(), PxError> {
    for table in INSTALLED_REQUIRED_TABLES {
        let exists: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM sqlite_master WHERE type='table' AND name=?1",
                rusqlite::params![table],
                |r| r.get(0),
            )
            .map_err(|e| PxError::InvalidInstalledDb(e.to_string()))?;
        if exists == 0 {
            return Err(PxError::InstalledValidation(format!(
                "missing table: {}",
                table
            )));
        }
    }

    for index in INSTALLED_REQUIRED_INDEXES {
        let exists: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM sqlite_master WHERE type='index' AND name=?1",
                rusqlite::params![index],
                |r| r.get(0),
            )
            .map_err(|e| PxError::InvalidInstalledDb(e.to_string()))?;
        if exists == 0 {
            return Err(PxError::InstalledValidation(format!(
                "missing index: {}",
                index
            )));
        }
    }

    for (table, cols) in INSTALLED_REQUIRED_COLUMNS {
        let mut stmt = conn
            .prepare(&format!("PRAGMA table_info({})", table))
            .map_err(|e| PxError::InvalidInstalledDb(e.to_string()))?;
        let mut found: Vec<(String, String, i64)> = Vec::new();
        let rows = stmt
            .query_map([], |r| {
                Ok((
                    r.get::<_, String>(1)?,
                    r.get::<_, String>(2)?,
                    r.get::<_, i64>(5)?,
                ))
            })
            .map_err(|e| PxError::InvalidInstalledDb(e.to_string()))?;
        for row in rows {
            found.push(row.map_err(|e| PxError::InvalidInstalledDb(e.to_string()))?);
        }
        for (name, typ) in *cols {
            match found.iter().find(|(n, _, _)| n == name) {
                None => {
                    return Err(PxError::InstalledValidation(format!(
                        "missing column {}.{}",
                        table, name
                    )))
                }
                Some((_, declared, pk)) => {
                    if !declared.to_ascii_uppercase().starts_with(typ) {
                        return Err(PxError::InstalledValidation(format!(
                            "incompatible column type {}.{}: expected {}, got {}",
                            table, name, typ, declared
                        )));
                    }
                    let needs_pk = matches!(
                        (*table, *name),
                        ("installed_packages", "id")
                            | ("installed_files", "id")
                            | ("transactions", "id")
                            | ("transaction_files", "id")
                    );
                    if needs_pk && *pk == 0 {
                        return Err(PxError::InstalledValidation(format!(
                            "{}.{} must be a primary key",
                            table, name
                        )));
                    }
                }
            }
        }
    }
    Ok(())
}

fn has_unique_index(conn: &Connection, table: &str, expected: &[&str]) -> Result<bool, PxError> {
    let mut stmt = conn
        .prepare(&format!("PRAGMA index_list({})", table))
        .map_err(|e| PxError::InvalidInstalledDb(e.to_string()))?;
    let rows = stmt
        .query_map([], |r| Ok((r.get::<_, String>(1)?, r.get::<_, i64>(2)?)))
        .map_err(|e| PxError::InvalidInstalledDb(e.to_string()))?;
    for row in rows {
        let (name, is_unique) = row.map_err(|e| PxError::InvalidInstalledDb(e.to_string()))?;
        if is_unique == 0 {
            continue;
        }
        let mut istmt = conn
            .prepare(&format!("PRAGMA index_info({})", name))
            .map_err(|e| PxError::InvalidInstalledDb(e.to_string()))?;
        let mut cols: Vec<String> = Vec::new();
        let irows = istmt
            .query_map([], |r| r.get::<_, String>(2))
            .map_err(|e| PxError::InvalidInstalledDb(e.to_string()))?;
        for r in irows {
            cols.push(r.map_err(|e| PxError::InvalidInstalledDb(e.to_string()))?);
        }
        if cols.len() == expected.len() && expected.iter().all(|e| cols.iter().any(|c| c == e)) {
            return Ok(true);
        }
    }
    Ok(false)
}

fn validate_unique_indexes(conn: &Connection) -> Result<(), PxError> {
    let checks: [(&str, &[&str]); 4] = [
        ("installed_packages", &["name"]),
        ("installed_files", &["path"]),
        ("installed_deps", &["package_id", "dep_name"]),
        ("transaction_files", &["transaction_id", "path", "action"]),
    ];
    for (table, cols) in checks {
        if !has_unique_index(conn, table, cols)? {
            return Err(PxError::InstalledValidation(format!(
                "missing unique index on {}({})",
                table,
                cols.join(", ")
            )));
        }
    }
    Ok(())
}

fn validate_package_rows(conn: &Connection) -> Result<(), PxError> {
    let mut stmt = conn
        .prepare(
            "SELECT id, name, version, epoch, release, arch, sha256, install_date \
             FROM installed_packages",
        )
        .map_err(|e| PxError::InvalidInstalledDb(e.to_string()))?;
    let rows = stmt
        .query_map([], |r| {
            Ok((
                r.get::<_, i64>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, String>(2)?,
                r.get::<_, i64>(3)?,
                r.get::<_, i64>(4)?,
                r.get::<_, String>(5)?,
                r.get::<_, String>(6)?,
                r.get::<_, String>(7)?,
            ))
        })
        .map_err(|e| PxError::InvalidInstalledDb(e.to_string()))?;
    for row in rows {
        let (id, name, version, epoch, release, arch, sha256, install_date) =
            row.map_err(|e| PxError::InvalidInstalledDb(e.to_string()))?;
        let ctx = format!("installed_packages.id={}", id);
        validate_package_name(&name)
            .map_err(|e| PxError::InstalledValidation(format!("{}: {}", ctx, e)))?;
        validate_version(&version)
            .map_err(|e| PxError::InstalledValidation(format!("{}: {}", ctx, e)))?;
        validate_arch(&arch)
            .map_err(|e| PxError::InstalledValidation(format!("{}: {}", ctx, e)))?;
        validate_sha256(&sha256)
            .map_err(|e| PxError::InstalledValidation(format!("{}: {}", ctx, e)))?;
        if epoch < 0 {
            return Err(PxError::InstalledValidation(format!(
                "{}: negative epoch",
                ctx
            )));
        }
        if release < 1 {
            return Err(PxError::InstalledValidation(format!(
                "{}: invalid release",
                ctx
            )));
        }
        if install_date.is_empty() {
            return Err(PxError::InstalledValidation(format!(
                "{}: empty install_date",
                ctx
            )));
        }
    }
    Ok(())
}

fn validate_installed_path(path: &str) -> Result<(), PxError> {
    if !path.starts_with('/') || path.contains("..") || path.contains('\0') || path.contains('\\') {
        return Err(PxError::InstalledValidation(format!(
            "unsafe installed path: {}",
            path
        )));
    }
    Ok(())
}

fn validate_file_rows(conn: &Connection) -> Result<(), PxError> {
    let mut stmt = conn
        .prepare("SELECT id, package_id, path, sha256, mode, size, is_dir FROM installed_files")
        .map_err(|e| PxError::InvalidInstalledDb(e.to_string()))?;
    let rows = stmt
        .query_map([], |r| {
            Ok((
                r.get::<_, i64>(0)?,
                r.get::<_, i64>(1)?,
                r.get::<_, String>(2)?,
                r.get::<_, String>(3)?,
                r.get::<_, String>(4)?,
                r.get::<_, i64>(5)?,
                r.get::<_, i64>(6)?,
            ))
        })
        .map_err(|e| PxError::InvalidInstalledDb(e.to_string()))?;
    for row in rows {
        let (id, package_id, path, sha256, mode, size, is_dir) =
            row.map_err(|e| PxError::InvalidInstalledDb(e.to_string()))?;
        let ctx = format!("installed_files.id={}", id);
        validate_installed_path(&path)
            .map_err(|e| PxError::InstalledValidation(format!("{}: {}", ctx, e)))?;
        validate_sha256(&sha256)
            .map_err(|e| PxError::InstalledValidation(format!("{}: {}", ctx, e)))?;
        if mode.is_empty() {
            return Err(PxError::InstalledValidation(format!("{}: empty mode", ctx)));
        }
        if size < 0 {
            return Err(PxError::InstalledValidation(format!(
                "{}: negative size",
                ctx
            )));
        }
        if !(0..=1).contains(&is_dir) {
            return Err(PxError::InstalledValidation(format!(
                "{}: invalid is_dir",
                ctx
            )));
        }
        let exists: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM installed_packages WHERE id=?1",
                [package_id],
                |r| r.get(0),
            )
            .map_err(|e| PxError::InvalidInstalledDb(e.to_string()))?;
        if exists == 0 {
            return Err(PxError::InstalledValidation(format!(
                "{}: unknown package_id {}",
                ctx, package_id
            )));
        }
    }
    Ok(())
}

fn validate_dep_rows(conn: &Connection) -> Result<(), PxError> {
    let mut stmt = conn
        .prepare("SELECT package_id, dep_name FROM installed_deps")
        .map_err(|e| PxError::InvalidInstalledDb(e.to_string()))?;
    let rows = stmt
        .query_map([], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?)))
        .map_err(|e| PxError::InvalidInstalledDb(e.to_string()))?;
    for row in rows {
        let (package_id, dep_name) = row.map_err(|e| PxError::InvalidInstalledDb(e.to_string()))?;
        validate_package_name(&dep_name)
            .map_err(|e| PxError::InstalledValidation(format!("installed_deps.dep_name: {}", e)))?;
        let exists: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM installed_packages WHERE id=?1",
                [package_id],
                |r| r.get(0),
            )
            .map_err(|e| PxError::InvalidInstalledDb(e.to_string()))?;
        if exists == 0 {
            return Err(PxError::InstalledValidation(format!(
                "installed_deps: unknown package_id {}",
                package_id
            )));
        }
    }
    Ok(())
}

/// Minimal JSON array-of-strings validator (no new dependency).
/// Supports escaped characters; does not fully validate Unicode escapes.
pub(crate) fn is_json_string_array(s: &str) -> bool {
    let b = s.as_bytes();
    let mut i = 0;
    let skip_ws = |i: &mut usize| {
        while *i < b.len() && b[*i].is_ascii_whitespace() {
            *i += 1;
        }
    };
    skip_ws(&mut i);
    if i >= b.len() || b[i] != b'[' {
        return false;
    }
    i += 1;
    skip_ws(&mut i);
    if i < b.len() && b[i] == b']' {
        i += 1;
        skip_ws(&mut i);
        return i == b.len();
    }
    loop {
        skip_ws(&mut i);
        if i >= b.len() || b[i] != b'"' {
            return false;
        }
        i += 1;
        loop {
            if i >= b.len() {
                return false;
            }
            if b[i] == b'\\' {
                i += 1;
                if i >= b.len() {
                    return false;
                }
                i += 1;
            } else if b[i] == b'"' {
                i += 1;
                break;
            } else {
                i += 1;
            }
        }
        skip_ws(&mut i);
        if i < b.len() && b[i] == b',' {
            i += 1;
            continue;
        }
        if i < b.len() && b[i] == b']' {
            i += 1;
            skip_ws(&mut i);
            return i == b.len();
        }
        return false;
    }
}

fn validate_transaction_rows(conn: &Connection) -> Result<(), PxError> {
    let mut stmt = conn
        .prepare("SELECT id, timestamp, type, status, packages FROM transactions")
        .map_err(|e| PxError::InvalidInstalledDb(e.to_string()))?;
    let rows = stmt
        .query_map([], |r| {
            Ok((
                r.get::<_, i64>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, String>(2)?,
                r.get::<_, String>(3)?,
                r.get::<_, String>(4)?,
            ))
        })
        .map_err(|e| PxError::InvalidInstalledDb(e.to_string()))?;
    for row in rows {
        let (id, timestamp, tx_type, status, packages) =
            row.map_err(|e| PxError::InvalidInstalledDb(e.to_string()))?;
        let ctx = format!("transactions.id={}", id);
        if timestamp.is_empty() {
            return Err(PxError::InstalledValidation(format!(
                "{}: empty timestamp",
                ctx
            )));
        }
        if !matches!(tx_type.as_str(), "install" | "remove" | "upgrade") {
            return Err(PxError::InstalledValidation(format!(
                "{}: invalid type {}",
                ctx, tx_type
            )));
        }
        if !matches!(
            status.as_str(),
            "pending" | "committed" | "rolled_back" | "failed"
        ) {
            return Err(PxError::InstalledValidation(format!(
                "{}: invalid status {}",
                ctx, status
            )));
        }
        if !is_json_string_array(&packages) {
            return Err(PxError::InstalledValidation(format!(
                "{}: packages is not a JSON array of strings",
                ctx
            )));
        }
    }
    Ok(())
}

fn validate_transaction_file_rows(conn: &Connection) -> Result<(), PxError> {
    let mut stmt = conn
        .prepare("SELECT id, transaction_id, path, action FROM transaction_files")
        .map_err(|e| PxError::InvalidInstalledDb(e.to_string()))?;
    let rows = stmt
        .query_map([], |r| {
            Ok((
                r.get::<_, i64>(0)?,
                r.get::<_, i64>(1)?,
                r.get::<_, String>(2)?,
                r.get::<_, String>(3)?,
            ))
        })
        .map_err(|e| PxError::InvalidInstalledDb(e.to_string()))?;
    for row in rows {
        let (id, transaction_id, path, action) =
            row.map_err(|e| PxError::InvalidInstalledDb(e.to_string()))?;
        let ctx = format!("transaction_files.id={}", id);
        if path.is_empty() {
            return Err(PxError::InstalledValidation(format!("{}: empty path", ctx)));
        }
        if !matches!(action.as_str(), "added" | "modified" | "removed") {
            return Err(PxError::InstalledValidation(format!(
                "{}: invalid action {}",
                ctx, action
            )));
        }
        let exists: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM transactions WHERE id=?1",
                [transaction_id],
                |r| r.get(0),
            )
            .map_err(|e| PxError::InvalidInstalledDb(e.to_string()))?;
        if exists == 0 {
            return Err(PxError::InstalledValidation(format!(
                "{}: unknown transaction_id {}",
                ctx, transaction_id
            )));
        }
    }
    Ok(())
}
#[cfg(test)]
mod tests {
    use super::*;
    use crate::database::schema::create_schema;

    fn valid_db() -> Connection {
        let conn = Connection::open_in_memory().unwrap();
        create_schema(&conn).unwrap();
        conn
    }

    fn insert_pkg(conn: &Connection, id: i64, name: &str) {
        conn.execute(
            "INSERT INTO installed_packages (id, name, version, epoch, release, arch, sha256, install_date) VALUES (?1,?2,'1.0.0',0,1,'x86_64',?3,'0')",
            rusqlite::params![id, name, "a".repeat(64)],
        )
        .unwrap();
    }

    #[test]
    fn valid_database_passes() {
        let conn = valid_db();
        insert_pkg(&conn, 1, "hello");
        conn.execute(
            "INSERT INTO installed_files (package_id, path, sha256, mode, size, is_dir) VALUES (1,'/usr/bin/hello',?1,'0755',10,0)",
            ["a".repeat(64)],
        )
        .unwrap();
        conn.execute(
            "INSERT INTO installed_deps (package_id, dep_name) VALUES (1,'libc')",
            [],
        )
        .unwrap();
        conn.execute(
            "INSERT INTO transactions (timestamp, type, status, packages) VALUES ('0','install','committed','[\"hello\"]')",
            [],
        )
        .unwrap();
        conn.execute(
            "INSERT INTO transaction_files (transaction_id, path, action) VALUES (1,'/usr/bin/hello','added')",
            [],
        )
        .unwrap();
        assert!(validate(&conn).is_ok());
    }

    #[test]
    fn missing_table_detected() {
        let conn = Connection::open_in_memory().unwrap();
        create_schema(&conn).unwrap();
        conn.execute("DROP TABLE transaction_files", []).unwrap();
        assert!(matches!(
            validate(&conn),
            Err(PxError::InstalledValidation(_))
        ));
    }

    #[test]
    fn missing_index_detected() {
        let conn = valid_db();
        conn.execute("DROP INDEX idx_installed_deps_name", [])
            .unwrap();
        assert!(matches!(
            validate(&conn),
            Err(PxError::InstalledValidation(_))
        ));
    }

    #[test]
    fn schema_version_mismatch_detected() {
        let conn = valid_db();
        conn.pragma_update(None, "user_version", 2_i64).unwrap();
        assert!(matches!(
            validate(&conn),
            Err(PxError::InstalledSchemaMismatch { found: 2, .. })
        ));
    }

    #[test]
    fn broken_foreign_key_detected() {
        let conn = valid_db();
        // FK enforcement is off on this raw connection; create orphan explicitly.
        conn.execute("PRAGMA foreign_keys = OFF", []).unwrap();
        insert_pkg(&conn, 1, "hello");
        conn.execute(
            "INSERT INTO installed_files (package_id, path, sha256, mode, size, is_dir) VALUES (1,'/usr/bin/hello',?1,'0755',10,0)",
            ["a".repeat(64)],
        )
        .unwrap();
        conn.execute("DELETE FROM installed_packages WHERE id = 1", [])
            .unwrap();
        assert!(matches!(
            validate(&conn),
            Err(PxError::InstalledValidation(_))
        ));
    }

    #[test]
    fn invalid_package_metadata_detected() {
        let conn = valid_db();
        conn.execute(
            "INSERT INTO installed_packages (name, version, epoch, release, arch, sha256, install_date) VALUES ('bad','notver',0,1,'x86_64',?1,'0')",
            ["a".repeat(64)],
        )
        .unwrap();
        assert!(matches!(
            validate(&conn),
            Err(PxError::InstalledValidation(_))
        ));
    }

    #[test]
    fn invalid_file_and_dep_relationships_detected() {
        let conn = valid_db();
        // File path must be absolute; here we bypass CHECK with a raw table.
        conn.execute("DROP TABLE installed_files", []).unwrap();
        conn.execute(
            "CREATE TABLE installed_files (id INTEGER PRIMARY KEY, package_id INTEGER, path TEXT, sha256 TEXT, mode TEXT, size INTEGER, is_dir INTEGER)",
            [],
        )
        .unwrap();
        insert_pkg(&conn, 1, "hello");
        conn.execute(
            "INSERT INTO installed_files (package_id, path, sha256, mode, size, is_dir) VALUES (1,'relative/path',?1,'0755',10,0)",
            ["a".repeat(64)],
        )
        .unwrap();
        assert!(matches!(
            validate(&conn),
            Err(PxError::InstalledValidation(_))
        ));
    }

    #[test]
    fn invalid_transaction_json_detected() {
        let conn = valid_db();
        conn.execute(
            "INSERT INTO transactions (timestamp, type, status, packages) VALUES ('0','install','committed','notjson')",
            [],
        )
        .unwrap();
        assert!(matches!(
            validate(&conn),
            Err(PxError::InstalledValidation(_))
        ));
    }

    #[test]
    fn validation_does_not_mutate_database() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("installed.db");
        {
            let conn = Connection::open(&path).unwrap();
            create_schema(&conn).unwrap();
            insert_pkg(&conn, 1, "hello");
        }
        let before = std::fs::read(&path).unwrap();
        {
            let conn = Connection::open(&path).unwrap();
            validate(&conn).unwrap();
        }
        let after = std::fs::read(&path).unwrap();
        assert_eq!(
            before, after,
            "validation must not modify the database file"
        );
    }
}
