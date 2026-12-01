use px::PackageArchive;
use sha2::{Digest, Sha256};

use tar::Builder;
use zstd::Encoder;

fn sha256_bytes(b: &[u8]) -> String {
    let mut h = Sha256::new();
    h.update(b);
    format!("{:x}", h.finalize())
}

/// Build a .px archive in a temp file from a list of (tar_path, content Option).
/// meta_toml is the META.toml content.
fn make_px(meta_toml: &str, entries: &[(&str, Option<&[u8]>)]) -> std::path::PathBuf {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("test.px");
    let file = std::fs::File::create(&path).unwrap();
    let mut zenc = Encoder::new(file, 3).unwrap();
    {
        let mut tar = Builder::new(&mut zenc);
        // META.toml
        let mut header = tar::Header::new_gnu();
        header.set_path("META.toml").unwrap();
        header.set_size(meta_toml.len() as u64);
        header.set_mode(0o644);
        header.set_cksum();
        tar.append(&header, meta_toml.as_bytes()).unwrap();

        // data/ dir entry
        let mut dh = tar::Header::new_gnu();
        dh.set_path("data/").unwrap();
        dh.set_size(0);
        dh.set_mode(0o755);
        dh.set_entry_type(tar::EntryType::Directory);
        dh.set_cksum();
        tar.append(&dh, &[][..]).unwrap();

        for (p, content) in entries {
            if let Some(c) = content {
                let mut h = tar::Header::new_gnu();
                h.set_path(p).unwrap();
                h.set_size(c.len() as u64);
                h.set_mode(0o644);
                h.set_cksum();
                tar.append(&h, *c).unwrap();
            } else {
                let mut h = tar::Header::new_gnu();
                h.set_path(p).unwrap();
                h.set_size(0);
                h.set_mode(0o755);
                h.set_entry_type(tar::EntryType::Directory);
                h.set_cksum();
                tar.append(&h, &[][..]).unwrap();
            }
        }
        tar.finish().unwrap();
    }
    zenc.finish().unwrap();
    // Persist path by leaking tempdir (test-only).
    std::mem::forget(dir);
    path
}

fn base_meta(file_path: &str, content: &[u8]) -> String {
    let hash = sha256_bytes(content);
    format!(
        r#"name = "testpkg"
version = "1.0.0"
arch = "x86_64"
files = [
  {{ path = "{fp}", sha256 = "{h}", mode = "0755", size = {sz} }},
]
"#,
        fp = file_path,
        h = hash,
        sz = content.len()
    )
}

#[test]
fn valid_with_file() {
    let content = b"hello world";
    let meta = base_meta("/usr/bin/hello", content);
    let path = make_px(&meta, &[("data/usr/bin/hello", Some(content))]);
    let archive = PackageArchive::from_path(&path).unwrap();
    assert_eq!(archive.meta.name, "testpkg");
    assert_eq!(archive.files.len(), 1);
    assert_eq!(archive.files[0].install_path, "/usr/bin/hello");
    assert!(archive.files[0].verified);
}

#[test]
fn valid_empty_data_dir() {
    let meta = r#"
name = "testpkg"
version = "1.0.0"
arch = "x86_64"
files = []
"#;
    let path = make_px(meta, &[]);
    let archive = PackageArchive::from_path(&path).unwrap();
    assert_eq!(archive.meta.name, "testpkg");
    assert!(archive.files.is_empty());
}

#[test]
fn missing_data_dir() {
    let meta = r#"
name = "t"
version = "1.0.0"
arch = "x86_64"
files = []
"#;
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("nodata.px");
    let file = std::fs::File::create(&path).unwrap();
    let mut zenc = zstd::Encoder::new(file, 3).unwrap();
    {
        let mut tar = tar::Builder::new(&mut zenc);
        let mut h = tar::Header::new_gnu();
        h.set_path("META.toml").unwrap();
        h.set_size(meta.len() as u64);
        h.set_mode(0o644);
        h.set_cksum();
        tar.append(&h, meta.as_bytes()).unwrap();
        tar.finish().unwrap();
    }
    zenc.finish().unwrap();
    let err = PackageArchive::from_path(&path).unwrap_err();
    let s = format!("{}", err);
    assert!(s.contains("data") || s.contains("Missing"), "got: {}", s);
}

#[test]
fn missing_meta() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("bad.px");
    let file = std::fs::File::create(&path).unwrap();
    let mut zenc = Encoder::new(file, 3).unwrap();
    {
        let mut tar = Builder::new(&mut zenc);
        let mut dh = tar::Header::new_gnu();
        dh.set_path("data/").unwrap();
        dh.set_size(0);
        dh.set_entry_type(tar::EntryType::Directory);
        dh.set_cksum();
        tar.append(&dh, &[][..]).unwrap();
        tar.finish().unwrap();
    }
    zenc.finish().unwrap();
    let err = PackageArchive::from_path(&path).unwrap_err();
    assert!(matches!(err, px::PxError::MissingMetadata));
}

#[test]
fn path_traversal_rejected() {
    let content = b"x";
    let hash = sha256_bytes(content);
    let meta = format!(
        r#"name = "t"
version = "1.0.0"
arch = "x86_64"
files = [ {{ path = "/usr/bin/x", sha256 = "{h}", mode = "0644", size = 1 }} ]
"#,
        h = hash
    );
    let path = make_px(&meta, &[("etc/passwd", Some(content))]);
    let err = PackageArchive::from_path(&path).unwrap_err();
    // Should be path traversal or unexpected file
    let s = format!("{}", err);
    assert!(
        s.contains("traversal") || s.contains("outside") || s.contains("Unexpected"),
        "got: {}",
        s
    );
}

#[test]
fn hash_mismatch() {
    let content = b"hello";
    let wrong_hash = "0".repeat(64);
    let meta = format!(
        r#"name = "t"
version = "1.0.0"
arch = "x86_64"
files = [ {{ path = "/usr/bin/h", sha256 = "{h}", mode = "0644", size = 5 }} ]
"#,
        h = wrong_hash
    );
    let path = make_px(&meta, &[("data/usr/bin/h", Some(content))]);
    let err = PackageArchive::from_path(&path).unwrap_err();
    assert!(matches!(err, px::PxError::ChecksumMismatch(_)));
}

#[test]
fn unexpected_file() {
    let content = b"x";
    let meta = r#"
name = "t"
version = "1.0.0"
arch = "x86_64"
files = []
"#;
    let path = make_px(meta, &[("data/usr/bin/x", Some(content))]);
    let err = PackageArchive::from_path(&path).unwrap_err();
    let s = format!("{}", err);
    assert!(s.contains("unexpected"), "got: {}", s);
}

#[test]
fn missing_file() {
    let meta = format!(
        r#"name = "t"
version = "1.0.0"
arch = "x86_64"
files = [ {{ path = "/usr/bin/missing", sha256 = "{}", mode = "0644", size = 1 }} ]
"#,
        "a".repeat(64)
    );
    let path = make_px(&meta, &[]);
    let err = PackageArchive::from_path(&path).unwrap_err();
    let s = format!("{}", err);
    assert!(s.contains("missing"), "got: {}", s);
}

#[test]
fn corrupt_zstd() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("bad.px");
    std::fs::write(&path, b"not a zstd stream").unwrap();
    let err = PackageArchive::from_path(&path).unwrap_err();
    let s = format!("{}", err);
    assert!(
        s.contains("ecompression") || s.contains("archive") || s.contains("corrupt"),
        "got: {}",
        s
    );
}

#[test]
fn symlink_rejected() {
    let meta = r#"
name = "t"
version = "1.0.0"
arch = "x86_64"
files = []
"#;
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("sym.px");
    let file = std::fs::File::create(&path).unwrap();
    let mut zenc = Encoder::new(file, 3).unwrap();
    {
        let mut tar = Builder::new(&mut zenc);
        let mut h = tar::Header::new_gnu();
        h.set_path("META.toml").unwrap();
        h.set_size(meta.len() as u64);
        h.set_mode(0o644);
        h.set_cksum();
        tar.append(&h, meta.as_bytes()).unwrap();
        let mut dh = tar::Header::new_gnu();
        dh.set_path("data/").unwrap();
        dh.set_size(0);
        dh.set_entry_type(tar::EntryType::Directory);
        dh.set_cksum();
        tar.append(&dh, &[][..]).unwrap();
        // symlink entry
        let mut sh = tar::Header::new_gnu();
        sh.set_path("data/link").unwrap();
        sh.set_size(0);
        sh.set_entry_type(tar::EntryType::Symlink);
        sh.set_link_name("/etc/passwd").unwrap();
        sh.set_cksum();
        tar.append(&sh, &[][..]).unwrap();
        tar.finish().unwrap();
    }
    zenc.finish().unwrap();
    let err = PackageArchive::from_path(&path).unwrap_err();
    let s = format!("{}", err);
    assert!(
        s.contains("Unsupported") || s.contains("entry type"),
        "got: {}",
        s
    );
}
