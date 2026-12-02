use crate::error::PxError;
use crate::repository::schema::{REQUIRED_COLUMNS, REQUIRED_TABLES};
use rusqlite::Connection;

pub fn validate_package_name(name: &str) -> Result<(), PxError> {
    if name.is_empty() {
        return Err(PxError::RepoValidation("package name is empty".into()));
    }
    if !name.chars().all(|c| {
        c.is_ascii_lowercase() || c.is_ascii_digit() || c == '.' || c == '_' || c == '+' || c == '-'
    }) {
        return Err(PxError::RepoValidation(format!(
            "invalid package name: {}",
            name
        )));
    }
    Ok(())
}

pub fn validate_sha256(s: &str) -> Result<(), PxError> {
    if s.len() != 64 || !s.chars().all(|c| c.is_ascii_hexdigit()) {
        return Err(PxError::RepoValidation(format!("invalid sha256: {}", s)));
    }
    Ok(())
}

pub fn validate_filename(p: &str) -> Result<(), PxError> {
    if p.is_empty() {
        return Err(PxError::RepoValidation("filename is empty".into()));
    }
    if p.starts_with('/') || p.contains("..") || p.contains('\\') || p.contains('\0') {
        return Err(PxError::RepoValidation(format!("unsafe filename: {}", p)));
    }
    Ok(())
}

pub fn validate_arch(arch: &str) -> Result<(), PxError> {
    if arch.is_empty() {
        return Err(PxError::RepoValidation("architecture is empty".into()));
    }
    if !arch
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
    {
        return Err(PxError::RepoValidation(format!(
            "invalid architecture: {}",
            arch
        )));
    }
    Ok(())
}

pub fn validate_version(version: &str) -> Result<(), PxError> {
    if version.is_empty() {
        return Err(PxError::RepoValidation("version is empty".into()));
    }
    version
        .parse::<semver::Version>()
        .map_err(|e| PxError::RepoValidation(format!("invalid version '{}': {}", version, e)))?;
    Ok(())
}

/// Validate table/column structure via PRAGMA table_info.
pub fn validate_columns(conn: &Connection) -> Result<(), PxError> {
    // Required tables.
    for t in REQUIRED_TABLES {
        let exists: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM sqlite_master WHERE type='table' AND name=?1",
                rusqlite::params![t],
                |r| r.get(0),
            )
            .map_err(|e| PxError::InvalidRepoDb(e.to_string()))?;
        if exists == 0 {
            return Err(PxError::RepoValidation(format!("missing table: {}", t)));
        }
    }

    // Required columns and declared types.
    for (table, cols) in REQUIRED_COLUMNS {
        let mut stmt = conn
            .prepare(&format!("PRAGMA table_info({})", table))
            .map_err(|e| PxError::InvalidRepoDb(e.to_string()))?;
        let mut found: Vec<(String, String, i64)> = Vec::new();
        let rows = stmt
            .query_map([], |r| {
                Ok((
                    r.get::<_, String>(1)?,
                    r.get::<_, String>(2)?,
                    r.get::<_, i64>(5)?,
                ))
            })
            .map_err(|e| PxError::InvalidRepoDb(e.to_string()))?;
        for row in rows {
            found.push(row.map_err(|e| PxError::InvalidRepoDb(e.to_string()))?);
        }
        for (name, typ) in *cols {
            match found.iter().find(|(n, _, _)| n == name) {
                None => {
                    return Err(PxError::RepoValidation(format!(
                        "missing column {}.{}",
                        table, name
                    )))
                }
                Some((_, declared, pk)) => {
                    if !declared.to_ascii_uppercase().starts_with(typ) {
                        return Err(PxError::RepoValidation(format!(
                            "incompatible column type {}.{}: expected {}, got {}",
                            table, name, typ, declared
                        )));
                    }
                    if *table == "packages" && *name == "id" && *pk == 0 {
                        return Err(PxError::RepoValidation(
                            "packages.id must be primary key".into(),
                        ));
                    }
                    if *table == "repo_meta" && *name == "id" && *pk == 0 {
                        return Err(PxError::RepoValidation(
                            "repo_meta.id must be primary key".into(),
                        ));
                    }
                }
            }
        }
    }

    // Uniqueness of package identity.
    let unique = has_unique_identity_index(conn)?;
    if !unique {
        return Err(PxError::RepoValidation(
            "packages identity uniqueness missing".into(),
        ));
    }
    Ok(())
}

fn has_unique_identity_index(conn: &Connection) -> Result<bool, PxError> {
    let mut stmt = conn
        .prepare("PRAGMA index_list(packages)")
        .map_err(|e| PxError::InvalidRepoDb(e.to_string()))?;
    let rows = stmt
        .query_map([], |r| Ok((r.get::<_, String>(1)?, r.get::<_, i64>(2)?)))
        .map_err(|e| PxError::InvalidRepoDb(e.to_string()))?;
    for row in rows {
        let (idx_name, is_unique) = row.map_err(|e| PxError::InvalidRepoDb(e.to_string()))?;
        if is_unique == 0 {
            continue;
        }
        let mut istmt = conn
            .prepare(&format!("PRAGMA index_info({})", idx_name))
            .map_err(|e| PxError::InvalidRepoDb(e.to_string()))?;
        let mut cols: Vec<String> = Vec::new();
        let irows = istmt
            .query_map([], |r| r.get::<_, String>(2))
            .map_err(|e| PxError::InvalidRepoDb(e.to_string()))?;
        for r in irows {
            cols.push(r.map_err(|e| PxError::InvalidRepoDb(e.to_string()))?);
        }
        let expected = ["name", "version", "epoch", "release", "arch"];
        if cols.len() == expected.len() && expected.iter().all(|e| cols.iter().any(|c| c == e)) {
            return Ok(true);
        }
    }
    Ok(false)
}

/// Validate all package rows.
pub fn validate_package_rows(conn: &Connection) -> Result<(), PxError> {
    let mut stmt = conn
        .prepare(
            "SELECT id, name, version, epoch, release, arch, sha256, filename, size FROM packages",
        )
        .map_err(|e| PxError::InvalidRepoDb(e.to_string()))?;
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
                r.get::<_, i64>(8)?,
            ))
        })
        .map_err(|e| PxError::InvalidRepoDb(e.to_string()))?;
    for row in rows {
        let (id, name, version, epoch, release, arch, sha256, filename, size) =
            row.map_err(|e| PxError::InvalidRepoDb(e.to_string()))?;
        let ctx = format!("packages.id={} ({})", id, name);
        validate_package_name(&name)
            .map_err(|e| PxError::RepoValidation(format!("{}: {}", ctx, e)))?;
        validate_version(&version)
            .map_err(|e| PxError::RepoValidation(format!("{}: {}", ctx, e)))?;
        if epoch < 0 {
            return Err(PxError::RepoValidation(format!("{}: negative epoch", ctx)));
        }
        if release < 1 {
            return Err(PxError::RepoValidation(format!("{}: invalid release", ctx)));
        }
        validate_arch(&arch).map_err(|e| PxError::RepoValidation(format!("{}: {}", ctx, e)))?;
        validate_sha256(&sha256).map_err(|e| PxError::RepoValidation(format!("{}: {}", ctx, e)))?;
        validate_filename(&filename)
            .map_err(|e| PxError::RepoValidation(format!("{}: {}", ctx, e)))?;
        if size < 0 {
            return Err(PxError::RepoValidation(format!("{}: negative size", ctx)));
        }
    }

    // Duplicate identity check (defense in depth).
    let mut stmt = conn
        .prepare(
            "SELECT name, version, epoch, release, arch, COUNT(*) FROM packages \
             GROUP BY name, version, epoch, release, arch HAVING COUNT(*) > 1",
        )
        .map_err(|e| PxError::InvalidRepoDb(e.to_string()))?;
    let dup = stmt
        .exists([])
        .map_err(|e| PxError::InvalidRepoDb(e.to_string()))?;
    if dup {
        return Err(PxError::RepoValidation("duplicate package identity".into()));
    }
    Ok(())
}

/// Validate relationship rows (deps, provides, conflicts, replaces).
pub fn validate_relationships(conn: &Connection) -> Result<(), PxError> {
    let checks: [(&str, &str); 4] = [
        ("package_deps", "dep_name"),
        ("package_provides", "provide_name"),
        ("package_conflicts", "conflict_name"),
        ("package_replaces", "replace_name"),
    ];
    for (table, col) in checks {
        let sql = format!("SELECT package_id, {} FROM {}", col, table);
        let mut stmt = conn
            .prepare(&sql)
            .map_err(|e| PxError::InvalidRepoDb(e.to_string()))?;
        let rows = stmt
            .query_map([], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?)))
            .map_err(|e| PxError::InvalidRepoDb(e.to_string()))?;
        for row in rows {
            let (pid, name) = row.map_err(|e| PxError::InvalidRepoDb(e.to_string()))?;
            // FK existence
            let exists: i64 = conn
                .query_row("SELECT COUNT(*) FROM packages WHERE id=?1", [pid], |r| {
                    r.get(0)
                })
                .map_err(|e| PxError::InvalidRepoDb(e.to_string()))?;
            if exists == 0 {
                return Err(PxError::RepoValidation(format!(
                    "{}: unknown package_id {}",
                    table, pid
                )));
            }
            validate_package_name(&name)
                .map_err(|e| PxError::RepoValidation(format!("{}.{}: {}", table, col, e)))?;
        }
    }

    // Optional version_constraint: if present, must contain an operator and non-empty value.
    for table in ["package_deps", "package_conflicts", "package_replaces"] {
        let mut stmt = conn
            .prepare(&format!("SELECT version_constraint FROM {}", table))
            .map_err(|e| PxError::InvalidRepoDb(e.to_string()))?;
        let rows = stmt
            .query_map([], |r| r.get::<_, Option<String>>(0))
            .map_err(|e| PxError::InvalidRepoDb(e.to_string()))?;
        for row in rows {
            if let Some(c) = row.map_err(|e| PxError::InvalidRepoDb(e.to_string()))? {
                if c.is_empty() {
                    return Err(PxError::RepoValidation(format!(
                        "{}.version_constraint is empty",
                        table
                    )));
                }
                if !c.starts_with(">=")
                    && !c.starts_with("<=")
                    && !c.starts_with(">")
                    && !c.starts_with("<")
                    && !c.starts_with("=")
                {
                    return Err(PxError::RepoValidation(format!(
                        "{}.version_constraint invalid operator: {}",
                        table, c
                    )));
                }
            }
        }
    }
    Ok(())
}
