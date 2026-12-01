use crate::error::PxError;
use crate::package::archive::entry::classify_entry_type;
use crate::package::archive::validate::{classify_path, validate_entry_path, PathKind};
use crate::package::archive::{
    ArchivedFile, PackageArchive, MAX_COMPRESSION_RATIO, MAX_DECOMPRESSED_SIZE, MAX_ENTRIES,
    MAX_FILE_SIZE, MAX_META_SIZE,
};
use crate::package::meta::PackageMeta;
use sha2::Digest;
use std::collections::HashSet;
use std::io::Read;
use tar::Archive;

pub fn read_archive<R: Read>(reader: R, compressed_size: u64) -> Result<PackageArchive, PxError> {
    let decoder = zstd::Decoder::new(reader).map_err(|e| PxError::Decompression(e.to_string()))?;

    let mut archive = Archive::new(decoder);

    let mut meta_bytes: Option<Vec<u8>> = None;
    let mut meta_seen = false;
    let mut files: Vec<ArchivedFile> = Vec::new();
    let mut directories: Vec<String> = Vec::new();
    let mut entry_count: usize = 0;
    let mut total_decompressed: u64 = 0;

    // Track seen paths for duplicate/conflict detection.
    let mut seen_paths: HashSet<String> = HashSet::new();
    let mut data_dir_seen = false;

    let entries = archive
        .entries()
        .map_err(|e| PxError::Archive(e.to_string()))?;

    for entry_res in entries {
        let mut entry = entry_res.map_err(|e| PxError::Archive(e.to_string()))?;

        entry_count += 1;
        if entry_count > MAX_ENTRIES {
            return Err(PxError::SizeLimitExceeded("too many tar entries".into()));
        }

        let raw_path = entry
            .path()
            .map_err(|e| PxError::Archive(e.to_string()))?
            .to_string_lossy()
            .to_string();

        let norm = validate_entry_path(&raw_path)?;
        let kind = classify_path(&norm)?;

        let entry_type = entry.header().entry_type();
        let ek = classify_entry_type(entry_type)?;

        // Duplicate path detection.
        if !seen_paths.insert(norm.clone()) {
            return Err(PxError::Archive(format!("duplicate entry path: {}", norm)));
        }

        match kind {
            PathKind::Meta => {
                if meta_seen {
                    return Err(PxError::DuplicateMetadata);
                }
                meta_seen = true;
                // Read metadata bytes with size limit (streaming).
                let mut buf = Vec::new();
                let mut tmp = [0u8; 8192];
                loop {
                    let n = entry.read(&mut tmp).map_err(PxError::Io)?;
                    if n == 0 {
                        break;
                    }
                    if buf.len() + n > MAX_META_SIZE {
                        return Err(PxError::MetadataTooLarge);
                    }
                    buf.extend_from_slice(&tmp[..n]);
                    total_decompressed =
                        total_decompressed.checked_add(n as u64).ok_or_else(|| {
                            PxError::SizeLimitExceeded("decompressed size overflow".into())
                        })?;
                    if total_decompressed > MAX_DECOMPRESSED_SIZE {
                        return Err(PxError::SizeLimitExceeded(
                            "decompressed archive too large".into(),
                        ));
                    }
                }
                meta_bytes = Some(buf);
            }
            PathKind::DataRoot => {
                if ek != crate::package::archive::entry::EntryKind::Directory {
                    return Err(PxError::Archive(format!("expected directory: {}", norm)));
                }
                if data_dir_seen {
                    return Err(PxError::Archive("duplicate data/ directory".into()));
                }
                data_dir_seen = true;
                directories.push(norm);
            }
            PathKind::DataDir => {
                if ek != crate::package::archive::entry::EntryKind::Directory {
                    return Err(PxError::Archive(format!("expected directory: {}", norm)));
                }
                // Conflict: a file with same path already recorded?
                directories.push(norm);
            }
            PathKind::DataFile(rel) => {
                if ek != crate::package::archive::entry::EntryKind::File {
                    return Err(PxError::UnsupportedEntryType(format!(
                        "{:?} for {}",
                        entry_type, norm
                    )));
                }
                // File/directory conflict: if a directory with this path exists.
                let install_path = format!("/{}", rel);
                // Check conflict: parent must not be a file.
                // (Basic: ensure no existing file equals a prefix directory.)
                // Track install path duplicates separately.
                // Stream-read content to compute SHA-256 and count actual bytes.
                let mut buf = [0u8; 8192];
                let mut hasher = sha2::Sha256::new();
                let mut file_bytes: u64 = 0;
                loop {
                    let n = entry.read(&mut buf).map_err(PxError::Io)?;
                    if n == 0 {
                        break;
                    }
                    file_bytes = file_bytes
                        .checked_add(n as u64)
                        .ok_or_else(|| PxError::SizeLimitExceeded("file size overflow".into()))?;
                    if file_bytes > MAX_FILE_SIZE {
                        return Err(PxError::SizeLimitExceeded(format!(
                            "file too large: {}",
                            norm
                        )));
                    }
                    total_decompressed =
                        total_decompressed.checked_add(n as u64).ok_or_else(|| {
                            PxError::SizeLimitExceeded("decompressed size overflow".into())
                        })?;
                    if total_decompressed > MAX_DECOMPRESSED_SIZE {
                        return Err(PxError::SizeLimitExceeded(
                            "decompressed archive too large".into(),
                        ));
                    }
                    hasher.update(&buf[..n]);
                }
                let hash = format!("{:x}", hasher.finalize());

                let mode = entry.header().mode().ok();

                validate_entry_path(&rel)?;

                files.push(ArchivedFile {
                    tar_path: norm,
                    install_path,
                    size: file_bytes,
                    mode,
                    sha256: Some(hash),
                    verified: false,
                });
            }
        }
    }

    // Ratio check.
    if compressed_size > 0 && total_decompressed / compressed_size.max(1) > MAX_COMPRESSION_RATIO {
        return Err(PxError::SizeLimitExceeded(
            "compression ratio exceeded".into(),
        ));
    }

    // META required.
    let meta_raw = meta_bytes.ok_or(PxError::MissingMetadata)?;
    if meta_raw.len() > MAX_META_SIZE {
        return Err(PxError::MetadataTooLarge);
    }
    let meta_str = std::str::from_utf8(&meta_raw)
        .map_err(|_| PxError::InvalidMetadata("META.toml not valid UTF-8".into()))?;
    let meta = PackageMeta::from_toml(meta_str)?;

    // data/ directory is mandatory.
    if !data_dir_seen {
        return Err(PxError::MissingDataDir);
    }

    // Strict cross-check: every META.files entry must exist in archive files;
    // every archive data file must be listed in META.files.
    use std::collections::HashMap;
    let mut archive_by_path: HashMap<String, &ArchivedFile> = HashMap::new();
    for af in &files {
        archive_by_path.insert(af.install_path.clone(), af);
    }

    for pf in &meta.files {
        let af = archive_by_path
            .get(&pf.path)
            .ok_or_else(|| PxError::MissingFile(pf.path.clone()))?;
        if let Some(h) = &af.sha256 {
            if h != &pf.sha256 {
                return Err(PxError::ChecksumMismatch(pf.path.clone()));
            }
        }
    }

    // Mark verified.
    for af in files.iter_mut() {
        af.verified = meta.files.iter().any(|pf| pf.path == af.install_path);
        if af.sha256.is_none() {
            if let Some(pf) = meta.files.iter().find(|pf| pf.path == af.install_path) {
                af.sha256 = Some(pf.sha256.clone());
            }
        }
    }

    // Strict: every archive data file must be in META.files.
    for af in &files {
        if !meta.files.iter().any(|pf| pf.path == af.install_path) {
            return Err(PxError::UnexpectedFile(af.install_path.clone()));
        }
    }

    // File/directory conflict check: a file path must not equal a directory path.
    let file_paths: HashSet<String> = files.iter().map(|f| f.install_path.clone()).collect();
    for d in &directories {
        // directory tar path -> install path? directories are under data/, convert
        let install_dir = if d == "data" {
            "/".to_string()
        } else if let Some(rest) = d.strip_prefix("data/") {
            if rest.is_empty() {
                "/".to_string()
            } else {
                format!("/{}", rest)
            }
        } else {
            d.clone()
        };
        if file_paths.contains(&install_dir) {
            return Err(PxError::Archive(format!(
                "file/directory conflict: {}",
                install_dir
            )));
        }
    }

    // Mark all verified.
    for af in files.iter_mut() {
        af.verified = true;
    }

    Ok(PackageArchive {
        meta,
        files,
        directories,
        total_decompressed,
        total_compressed: compressed_size,
    })
}
