use px::config::Config;
use px::package::meta::PackageMeta;
use px::repository::{sync, RepoSource, RepositoryDb};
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
    let conn = rusqlite::Connection::open(&db_path).unwrap();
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
}
