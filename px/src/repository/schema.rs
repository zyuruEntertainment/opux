pub const REPO_SCHEMA_VERSION: i64 = 1;

pub const CREATE_REPO_META: &str = r#"
CREATE TABLE IF NOT EXISTS repo_meta (
    id INTEGER PRIMARY KEY CHECK (id = 1),
    schema_version INTEGER NOT NULL CHECK (schema_version >= 1),
    repo_id TEXT NOT NULL CHECK (length(repo_id) > 0),
    repo_name TEXT,
    generated_at TEXT NOT NULL CHECK (length(generated_at) > 0),
    px_min_version TEXT
);
"#;

pub const CREATE_PACKAGES: &str = r#"
CREATE TABLE IF NOT EXISTS packages (
    id INTEGER PRIMARY KEY,
    name TEXT NOT NULL CHECK (length(name) > 0),
    version TEXT NOT NULL CHECK (length(version) > 0),
    epoch INTEGER NOT NULL DEFAULT 0 CHECK (epoch >= 0),
    release INTEGER NOT NULL DEFAULT 1 CHECK (release >= 1),
    arch TEXT NOT NULL CHECK (length(arch) > 0),
    description TEXT,
    url TEXT,
    license TEXT,
    sha256 TEXT NOT NULL CHECK (length(sha256) = 64 AND sha256 NOT GLOB '*[^0-9a-fA-F]*'),
    filename TEXT NOT NULL CHECK (length(filename) > 0),
    size INTEGER NOT NULL CHECK (size >= 0),
    repo_url TEXT NOT NULL CHECK (length(repo_url) > 0),
    UNIQUE(name, version, epoch, release, arch)
);
"#;

pub const CREATE_PACKAGE_DEPS: &str = r#"
CREATE TABLE IF NOT EXISTS package_deps (
    package_id INTEGER NOT NULL REFERENCES packages(id) ON DELETE CASCADE,
    dep_name TEXT NOT NULL CHECK (length(dep_name) > 0),
    version_constraint TEXT,
    optional INTEGER NOT NULL DEFAULT 0 CHECK (optional IN (0,1))
);
"#;

pub const CREATE_PACKAGE_PROVIDES: &str = r#"
CREATE TABLE IF NOT EXISTS package_provides (
    package_id INTEGER NOT NULL REFERENCES packages(id) ON DELETE CASCADE,
    provide_name TEXT NOT NULL CHECK (length(provide_name) > 0),
    version TEXT
);
"#;

pub const CREATE_PACKAGE_CONFLICTS: &str = r#"
CREATE TABLE IF NOT EXISTS package_conflicts (
    package_id INTEGER NOT NULL REFERENCES packages(id) ON DELETE CASCADE,
    conflict_name TEXT NOT NULL CHECK (length(conflict_name) > 0),
    version_constraint TEXT
);
"#;

pub const CREATE_PACKAGE_REPLACES: &str = r#"
CREATE TABLE IF NOT EXISTS package_replaces (
    package_id INTEGER NOT NULL REFERENCES packages(id) ON DELETE CASCADE,
    replace_name TEXT NOT NULL CHECK (length(replace_name) > 0),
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

// Required columns per table with declared type prefixes.
pub const REQUIRED_COLUMNS: &[(&str, &[(&str, &str)])] = &[
    (
        "repo_meta",
        &[
            ("id", "INTEGER"),
            ("schema_version", "INTEGER"),
            ("repo_id", "TEXT"),
            ("generated_at", "TEXT"),
        ],
    ),
    (
        "packages",
        &[
            ("id", "INTEGER"),
            ("name", "TEXT"),
            ("version", "TEXT"),
            ("epoch", "INTEGER"),
            ("release", "INTEGER"),
            ("arch", "TEXT"),
            ("sha256", "TEXT"),
            ("filename", "TEXT"),
            ("size", "INTEGER"),
            ("repo_url", "TEXT"),
        ],
    ),
    (
        "package_deps",
        &[("package_id", "INTEGER"), ("dep_name", "TEXT")],
    ),
    (
        "package_provides",
        &[("package_id", "INTEGER"), ("provide_name", "TEXT")],
    ),
    (
        "package_conflicts",
        &[("package_id", "INTEGER"), ("conflict_name", "TEXT")],
    ),
    (
        "package_replaces",
        &[("package_id", "INTEGER"), ("replace_name", "TEXT")],
    ),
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
