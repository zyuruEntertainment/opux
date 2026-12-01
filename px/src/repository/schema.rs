pub const REPO_SCHEMA_VERSION: i64 = 1;

pub const CREATE_REPO_META: &str = r#"
CREATE TABLE IF NOT EXISTS repo_meta (
    id INTEGER PRIMARY KEY CHECK (id = 1),
    schema_version INTEGER NOT NULL,
    repo_id TEXT NOT NULL,
    repo_name TEXT,
    generated_at TEXT NOT NULL,
    px_min_version TEXT
);
"#;

pub const CREATE_PACKAGES: &str = r#"
CREATE TABLE IF NOT EXISTS packages (
    id INTEGER PRIMARY KEY,
    name TEXT NOT NULL,
    version TEXT NOT NULL,
    epoch INTEGER NOT NULL DEFAULT 0,
    release INTEGER NOT NULL DEFAULT 1,
    arch TEXT NOT NULL,
    description TEXT,
    url TEXT,
    license TEXT,
    sha256 TEXT NOT NULL,
    filename TEXT NOT NULL,
    size INTEGER NOT NULL,
    repo_url TEXT NOT NULL,
    UNIQUE(name, version, epoch, release, arch)
);
"#;

pub const CREATE_PACKAGE_DEPS: &str = r#"
CREATE TABLE IF NOT EXISTS package_deps (
    package_id INTEGER NOT NULL REFERENCES packages(id) ON DELETE CASCADE,
    dep_name TEXT NOT NULL,
    version_constraint TEXT,
    optional INTEGER NOT NULL DEFAULT 0
);
"#;

pub const CREATE_PACKAGE_PROVIDES: &str = r#"
CREATE TABLE IF NOT EXISTS package_provides (
    package_id INTEGER NOT NULL REFERENCES packages(id) ON DELETE CASCADE,
    provide_name TEXT NOT NULL,
    version TEXT
);
"#;

pub const CREATE_PACKAGE_CONFLICTS: &str = r#"
CREATE TABLE IF NOT EXISTS package_conflicts (
    package_id INTEGER NOT NULL REFERENCES packages(id) ON DELETE CASCADE,
    conflict_name TEXT NOT NULL,
    version_constraint TEXT
);
"#;

pub const CREATE_PACKAGE_REPLACES: &str = r#"
CREATE TABLE IF NOT EXISTS package_replaces (
    package_id INTEGER NOT NULL REFERENCES packages(id) ON DELETE CASCADE,
    replace_name TEXT NOT NULL,
    version_constraint TEXT
);
"#;

pub const CREATE_INDEXES: &str = r#"
CREATE INDEX IF NOT EXISTS idx_packages_name ON packages(name);
CREATE INDEX IF NOT EXISTS idx_packages_name_version ON packages(name, version);
CREATE INDEX IF NOT EXISTS idx_deps_name ON package_deps(dep_name);
CREATE INDEX IF NOT EXISTS idx_provides_name ON package_provides(provide_name);
"#;

pub const REQUIRED_TABLES: &[&str] = &[
    "repo_meta",
    "packages",
    "package_deps",
    "package_provides",
    "package_conflicts",
    "package_replaces",
];

pub fn create_schema(conn: &rusqlite::Connection) -> Result<(), rusqlite::Error> {
    conn.execute_batch(CREATE_REPO_META)?;
    conn.execute_batch(CREATE_PACKAGES)?;
    conn.execute_batch(CREATE_PACKAGE_DEPS)?;
    conn.execute_batch(CREATE_PACKAGE_PROVIDES)?;
    conn.execute_batch(CREATE_PACKAGE_CONFLICTS)?;
    conn.execute_batch(CREATE_PACKAGE_REPLACES)?;
    conn.execute_batch(CREATE_INDEXES)?;
    Ok(())
}
