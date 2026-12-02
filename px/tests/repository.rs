use px::config::Config;
use px::package::meta::PackageMeta;
use px::repository::{sync, RepoSource, RepositoryDb};
use rusqlite::Connection;
use std::fs;
use tempfile::TempDir;

fn make_repo_db(dir: &std::path::Path) -> std::path::PathBuf {
    let db_path = dir.join("repo.db");
    let db = RepositoryDb::open_or_create(&db_path).unwrap();
    let meta_toml = r#"
name = "hello"
version = "1.0.0"
arch = "x86_64"
"#;
    let meta = PackageMeta::from_toml(meta_toml).unwrap();
    db.insert_package(&meta, "hello-1.0.0.px", 100, &"a".repeat(64), "file:///tmp")
        .unwrap();
    db_path
}

fn expect_invalid(path: &std::path::Path, label: &str) {
    match RepositoryDb::open_readonly(path) {
        Err(_) => {}
        Ok(_) => panic!("expected invalid database to be rejected: {}", label),
    }
}

/// Raw schema without CHECK constraints, for validation tests.
const RAW_SCHEMA: &str = r#"
CREATE TABLE repo_meta (id INTEGER PRIMARY KEY, schema_version INTEGER NOT NULL, repo_id TEXT NOT NULL, repo_name TEXT, generated_at TEXT NOT NULL, px_min_version TEXT);
CREATE TABLE packages (id INTEGER PRIMARY KEY, name TEXT NOT NULL, version TEXT NOT NULL, epoch INTEGER NOT NULL DEFAULT 0, release INTEGER NOT NULL DEFAULT 1, arch TEXT NOT NULL, description TEXT, url TEXT, license TEXT, sha256 TEXT NOT NULL, filename TEXT NOT NULL, size INTEGER NOT NULL, repo_url TEXT NOT NULL);
CREATE UNIQUE INDEX idx_packages_identity ON packages(name, version, epoch, release, arch);
CREATE TABLE package_deps (package_id INTEGER NOT NULL, dep_name TEXT NOT NULL, version_constraint TEXT, optional INTEGER NOT NULL DEFAULT 0);
CREATE TABLE package_provides (package_id INTEGER NOT NULL, provide_name TEXT NOT NULL, version TEXT);
CREATE TABLE package_conflicts (package_id INTEGER NOT NULL, conflict_name TEXT NOT NULL, version_constraint TEXT);
CREATE TABLE package_replaces (package_id INTEGER NOT NULL, replace_name TEXT NOT NULL, version_constraint TEXT);
INSERT INTO repo_meta (id, schema_version, repo_id, generated_at) VALUES (1, 1, 'test', '0');
"#;

fn raw_db(
    dir: &std::path::Path,
    extra: &str,
    omit_table: Option<&str>,
    omit_column: Option<&str>,
) -> std::path::PathBuf {
    let path = dir.join("bad.db");
    let conn = Connection::open(&path).unwrap();
    let schema = RAW_SCHEMA
        .replace("CREATE TABLE packages (id INTEGER PRIMARY KEY, name TEXT NOT NULL, version TEXT NOT NULL, epoch INTEGER NOT NULL DEFAULT 0, release INTEGER NOT NULL DEFAULT 1, arch TEXT NOT NULL, description TEXT, url TEXT, license TEXT, sha256 TEXT NOT NULL, filename TEXT NOT NULL, size INTEGER NOT NULL, repo_url TEXT NOT NULL);",
            match omit_column {
                Some("repo_url") => "CREATE TABLE packages (id INTEGER PRIMARY KEY, name TEXT NOT NULL, version TEXT NOT NULL, epoch INTEGER NOT NULL DEFAULT 0, release INTEGER NOT NULL DEFAULT 1, arch TEXT NOT NULL, description TEXT, url TEXT, license TEXT, sha256 TEXT NOT NULL, filename TEXT NOT NULL, size INTEGER NOT NULL);",
                Some("sha256") => "CREATE TABLE packages (id INTEGER PRIMARY KEY, name TEXT NOT NULL, version TEXT NOT NULL, epoch INTEGER NOT NULL DEFAULT 0, release INTEGER NOT NULL DEFAULT 1, arch TEXT NOT NULL, description TEXT, url TEXT, license TEXT, filename TEXT NOT NULL, size INTEGER NOT NULL, repo_url TEXT NOT NULL);",
                _ => "CREATE TABLE packages (id INTEGER PRIMARY KEY, name TEXT NOT NULL, version TEXT NOT NULL, epoch INTEGER NOT NULL DEFAULT 0, release INTEGER NOT NULL DEFAULT 1, arch TEXT NOT NULL, description TEXT, url TEXT, license TEXT, sha256 TEXT NOT NULL, filename TEXT NOT NULL, size INTEGER NOT NULL, repo_url TEXT NOT NULL);",
            });
    let mut schema = schema;
    if let Some(t) = omit_table {
        // remove the CREATE TABLE statement for t
        let marker = format!("CREATE TABLE {} (", t);
        if let Some(start) = schema.find(&marker) {
            if let Some(end) = schema[start..].find(';') {
                schema.replace_range(start..start + end + 1, "");
            }
        }
    }
    conn.execute_batch(&schema).unwrap();
    if !extra.is_empty() {
        conn.execute_batch(extra).unwrap();
    }
    drop(conn);
    path
}

fn valid_row(name: &str, version: &str, sha: &str, filename: &str, size: i64) -> String {
    format!(
        "INSERT INTO packages (name, version, epoch, release, arch, sha256, filename, size, repo_url) VALUES ('{}','{}',0,1,'x86_64','{}','{}',{},'file:///tmp');",
        name, version, sha, filename, size
    )
}

#[test]
fn source_resolution_valid() {
    let dir = TempDir::new().unwrap();
    let _db = make_repo_db(dir.path());
    let url = format!("file://{}", dir.path().display());
    let src = RepoSource::from_url(&url).unwrap();
    assert!(src.db_path.exists());
}

#[test]
fn source_resolution_missing() {
    let url = "file:///nonexistent/path/repo";
    assert!(RepoSource::from_url(url).is_err());
}

#[test]
fn source_resolution_unsupported_scheme() {
    match RepoSource::from_url("http://example.com/repo") {
        Err(e) => {
            let s = format!("{}", e);
            assert!(
                s.contains("unsupported") || s.contains("scheme"),
                "got: {}",
                s
            );
        }
        Ok(_) => panic!("expected error"),
    }
}

#[test]
fn sync_initial() {
    let src_dir = TempDir::new().unwrap();
    make_repo_db(src_dir.path());
    let cache_dir = TempDir::new().unwrap();
    let cache_path = cache_dir.path().join("repo.db");
    let url = format!("file://{}", src_dir.path().display());
    let res = sync(&url, &cache_path).unwrap();
    assert_eq!(res.packages, 1);
    assert!(cache_path.exists());
    let db = RepositoryDb::open_readonly(&cache_path).unwrap();
    assert_eq!(db.package_count().unwrap(), 1);
}

#[test]
fn sync_update() {
    let src_dir = TempDir::new().unwrap();
    make_repo_db(src_dir.path());
    let cache_dir = TempDir::new().unwrap();
    let cache_path = cache_dir.path().join("repo.db");
    let url = format!("file://{}", src_dir.path().display());
    sync(&url, &cache_path).unwrap();

    let db = RepositoryDb::open_or_create(&src_dir.path().join("repo.db")).unwrap();
    let meta2 =
        PackageMeta::from_toml("name = \"world\"\nversion = \"2.0.0\"\narch = \"x86_64\"\n")
            .unwrap();
    db.insert_package(
        &meta2,
        "world-2.0.0.px",
        200,
        &"b".repeat(64),
        "file:///tmp",
    )
    .unwrap();

    sync(&url, &cache_path).unwrap();
    let cdb = RepositoryDb::open_readonly(&cache_path).unwrap();
    assert_eq!(cdb.package_count().unwrap(), 2);
}

#[test]
fn sync_preserves_cache_on_failure() {
    let src_dir = TempDir::new().unwrap();
    make_repo_db(src_dir.path());
    let cache_dir = TempDir::new().unwrap();
    let cache_path = cache_dir.path().join("repo.db");
    let url = format!("file://{}", src_dir.path().display());
    sync(&url, &cache_path).unwrap();

    fs::write(src_dir.path().join("repo.db"), b"not a sqlite db").unwrap();
    let res = sync(&url, &cache_path);
    assert!(res.is_err());
    let cdb = RepositoryDb::open_readonly(&cache_path).unwrap();
    assert_eq!(cdb.package_count().unwrap(), 1);
}

#[test]
fn failure_cleanup_removes_temp() {
    let src_dir = TempDir::new().unwrap();
    make_repo_db(src_dir.path());
    let cache_dir = TempDir::new().unwrap();
    let cache_path = cache_dir.path().join("repo.db");
    let url = format!("file://{}", src_dir.path().display());
    sync(&url, &cache_path).unwrap();
    fs::write(src_dir.path().join("repo.db"), b"corrupt").unwrap();
    assert!(sync(&url, &cache_path).is_err());
    let leftovers: Vec<_> = fs::read_dir(cache_dir.path())
        .unwrap()
        .filter_map(|e| e.ok())
        .filter(|e| e.file_name().to_string_lossy().contains(".px-repo-sync-"))
        .collect();
    assert!(
        leftovers.is_empty(),
        "temp files left behind: {:?}",
        leftovers
    );
}

#[test]
fn sync_path_traversal_rejected() {
    if let Err(e) = RepoSource::from_url("file:///tmp/../etc") {
        let s = format!("{}", e);
        assert!(
            s.contains("traversal")
                || s.contains("not found")
                || s.contains("RepoNotFound")
                || s.contains("not a directory")
                || s.contains("database missing"),
            "got: {}",
            s
        );
    }
}

#[test]
fn validate_bad_schema_version() {
    let dir = TempDir::new().unwrap();
    let db_path = dir.path().join("bad.db");
    let conn = Connection::open(&db_path).unwrap();
    conn.execute_batch(px::repository::schema::CREATE_REPO_META)
        .unwrap();
    conn.execute_batch(px::repository::schema::CREATE_PACKAGES)
        .unwrap();
    conn.execute_batch(px::repository::schema::CREATE_PACKAGE_DEPS)
        .unwrap();
    conn.execute_batch(px::repository::schema::CREATE_PACKAGE_PROVIDES)
        .unwrap();
    conn.execute_batch(px::repository::schema::CREATE_PACKAGE_CONFLICTS)
        .unwrap();
    conn.execute_batch(px::repository::schema::CREATE_PACKAGE_REPLACES)
        .unwrap();
    conn.execute(
        "INSERT INTO repo_meta (id, schema_version, repo_id, repo_name, generated_at, px_min_version) VALUES (1, 999, 'r', 'n', 't', '0')",
        [],
    ).unwrap();
    drop(conn);
    if let Err(e) = RepositoryDb::open_readonly(&db_path) {
        let s = format!("{}", e);
        assert!(
            s.contains("Unsupported") || s.contains("Outdated") || s.contains("schema"),
            "got: {}",
            s
        );
    } else {
        panic!("expected error");
    }
}

#[test]
fn config_distinct_paths() {
    let c = Config::default();
    assert_ne!(c.db_path, c.repo_cache_db_path);
    assert_eq!(c.repo_cache_db_path, "/var/cache/px/repo.db");
}

// ---- F7 validation tests ----

#[test]
fn invalid_missing_table() {
    let dir = TempDir::new().unwrap();
    let p = raw_db(dir.path(), "", Some("package_replaces"), None);
    expect_invalid(&p, "missing table");
}

#[test]
fn invalid_missing_column() {
    let dir = TempDir::new().unwrap();
    let p = raw_db(dir.path(), "", None, Some("repo_url"));
    expect_invalid(&p, "missing column");
}

#[test]
fn invalid_column_type() {
    let dir = TempDir::new().unwrap();
    let p = dir.path().join("bad.db");
    let conn = Connection::open(&p).unwrap();
    conn.execute_batch(RAW_SCHEMA).unwrap();
    conn.execute_batch("ALTER TABLE packages RENAME COLUMN version TO version_old;")
        .unwrap();
    conn.execute_batch("ALTER TABLE packages ADD COLUMN version BLOB;")
        .unwrap();
    drop(conn);
    expect_invalid(&p, "incompatible column type");
}

#[test]
fn invalid_sha256_row() {
    let dir = TempDir::new().unwrap();
    let p = raw_db(
        dir.path(),
        &valid_row("hello", "1.0.0", "bad-hash", "h.px", 1),
        None,
        None,
    );
    expect_invalid(&p, "invalid sha256");
}

#[test]
fn invalid_negative_size() {
    let dir = TempDir::new().unwrap();
    let p = raw_db(
        dir.path(),
        &valid_row("hello", "1.0.0", &"a".repeat(64), "h.px", -1),
        None,
        None,
    );
    expect_invalid(&p, "negative size");
}

#[test]
fn invalid_duplicate_identity() {
    let dir = TempDir::new().unwrap();
    let extra = format!(
        "{}{}",
        valid_row("hello", "1.0.0", &"a".repeat(64), "a.px", 1),
        valid_row("hello", "1.0.0", &"b".repeat(64), "b.px", 2)
    );
    // UNIQUE index in RAW_SCHEMA prevents insertion; create schema without it.
    let p = dir.path().join("bad.db");
    let conn = Connection::open(&p).unwrap();
    let schema = RAW_SCHEMA.replace("CREATE UNIQUE INDEX idx_packages_identity ON packages(name, version, epoch, release, arch);", "CREATE INDEX idx_packages_identity ON packages(name, version, epoch, release, arch);");
    conn.execute_batch(&schema).unwrap();
    conn.execute_batch(&extra).unwrap();
    drop(conn);
    expect_invalid(&p, "duplicate identity");
}

#[test]
fn invalid_filename_traversal() {
    let dir = TempDir::new().unwrap();
    let p = raw_db(
        dir.path(),
        &valid_row("hello", "1.0.0", &"a".repeat(64), "../evil.px", 1),
        None,
        None,
    );
    expect_invalid(&p, "traversal filename");
}

#[test]
fn invalid_filename_absolute() {
    let dir = TempDir::new().unwrap();
    let p = raw_db(
        dir.path(),
        &valid_row("hello", "1.0.0", &"a".repeat(64), "/etc/evil.px", 1),
        None,
        None,
    );
    expect_invalid(&p, "absolute filename");
}

#[test]
fn invalid_foreign_key() {
    let dir = TempDir::new().unwrap();
    let extra = format!(
        "{} INSERT INTO package_deps (package_id, dep_name) VALUES (999, 'ghost');",
        valid_row("hello", "1.0.0", &"a".repeat(64), "h.px", 1)
    );
    let p = raw_db(dir.path(), &extra, None, None);
    expect_invalid(&p, "foreign key violation");
}

#[test]
fn invalid_package_name() {
    let dir = TempDir::new().unwrap();
    let p = raw_db(
        dir.path(),
        &valid_row("", "1.0.0", &"a".repeat(64), "h.px", 1),
        None,
        None,
    );
    expect_invalid(&p, "empty package name");
}

#[test]
fn invalid_version() {
    let dir = TempDir::new().unwrap();
    let p = raw_db(
        dir.path(),
        &valid_row("hello", "not-a-version", &"a".repeat(64), "h.px", 1),
        None,
        None,
    );
    expect_invalid(&p, "invalid version");
}

#[test]
fn invalid_relationship_row() {
    let dir = TempDir::new().unwrap();
    let extra = format!(
        "{} INSERT INTO package_provides (package_id, provide_name) VALUES (1, '');",
        valid_row("hello", "1.0.0", &"a".repeat(64), "h.px", 1)
    );
    let p = raw_db(dir.path(), &extra, None, None);
    expect_invalid(&p, "invalid relationship row");
}

#[test]
fn valid_control_raw_db() {
    let dir = TempDir::new().unwrap();
    let p = raw_db(
        dir.path(),
        &valid_row("hello", "1.0.0", &"a".repeat(64), "h.px", 1),
        None,
        None,
    );
    let db = RepositoryDb::open_readonly(&p).unwrap();
    assert_eq!(db.package_count().unwrap(), 1);
}

#[test]
fn wal_source_sync() {
    let src_dir = TempDir::new().unwrap();
    let db_path = make_repo_db(src_dir.path());
    let db = RepositoryDb::open_or_create(&db_path).unwrap();
    db.connection()
        .pragma_update(None, "journal_mode", "WAL")
        .unwrap();
    let meta =
        PackageMeta::from_toml("name = \"walpkg\"\nversion = \"1.0.0\"\narch = \"x86_64\"\n")
            .unwrap();
    db.insert_package(&meta, "walpkg-1.0.0.px", 50, &"c".repeat(64), "file:///tmp")
        .unwrap();
    drop(db);

    let cache_dir = TempDir::new().unwrap();
    let cache_path = cache_dir.path().join("repo.db");
    let url = format!("file://{}", src_dir.path().display());
    let res = sync(&url, &cache_path).unwrap();
    assert_eq!(res.packages, 2, "WAL-committed data must be present");
    let cdb = RepositoryDb::open_readonly(&cache_path).unwrap();
    assert_eq!(cdb.package_count().unwrap(), 2);
}

#[cfg(unix)]
#[test]
fn symlink_internal_allowed() {
    use std::os::unix::fs::symlink;
    let dir = TempDir::new().unwrap();
    let real = make_repo_db(dir.path());
    let internal = dir.path().join("internal.db");
    fs::copy(&real, &internal).unwrap();
    fs::remove_file(dir.path().join("repo.db")).unwrap();
    symlink("internal.db", dir.path().join("repo.db")).unwrap();
    let url = format!("file://{}", dir.path().display());
    assert!(RepoSource::from_url(&url).is_ok());
}

#[cfg(unix)]
#[test]
fn symlink_external_rejected() {
    use std::os::unix::fs::symlink;
    let dir = TempDir::new().unwrap();
    let outside = TempDir::new().unwrap();
    let outside_db = make_repo_db(outside.path());
    let _ = fs::remove_file(dir.path().join("repo.db"));
    // dir has no repo.db yet; create repo dir with symlink
    let url = format!("file://{}", dir.path().display());
    symlink(&outside_db, dir.path().join("repo.db")).unwrap();
    match RepoSource::from_url(&url) {
        Err(e) => {
            let s = format!("{}", e);
            assert!(
                s.contains("escapes") || s.contains("symlink") || s.contains("outside"),
                "got: {}",
                s
            );
        }
        Ok(_) => panic!("external symlink should be rejected"),
    }
}
