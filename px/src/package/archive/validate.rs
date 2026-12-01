use crate::error::PxError;

/// Normalize and validate a tar entry path. Returns the normalized path string.
/// Rejects absolute paths, traversal, NUL bytes.
pub fn validate_entry_path(raw: &str) -> Result<String, PxError> {
    if raw.is_empty() {
        return Err(PxError::PathTraversal("empty path".into()));
    }
    if raw.contains('\0') {
        return Err(PxError::PathTraversal("NUL byte in path".into()));
    }
    // Normalize backslashes? Tar uses forward slashes; reject backslash to be safe.
    if raw.contains('\\') {
        return Err(PxError::PathTraversal("backslash in path".into()));
    }
    // Split and validate components.
    let mut components: Vec<&str> = Vec::new();
    for part in raw.split('/') {
        if part.is_empty() || part == "." {
            continue;
        }
        if part == ".." {
            return Err(PxError::PathTraversal(format!(
                "traversal in path: {}",
                raw
            )));
        }
        components.push(part);
    }
    if components.is_empty() {
        return Err(PxError::PathTraversal("empty normalized path".into()));
    }
    // Absolute path check: if raw started with '/', the first split is empty -> skipped,
    // but we need to detect leading slash.
    if raw.starts_with('/') {
        return Err(PxError::PathTraversal(format!("absolute path: {}", raw)));
    }
    Ok(components.join("/"))
}

/// Check that a normalized path is under "data/" prefix or equals "META.toml".
pub fn classify_path(norm: &str) -> Result<PathKind, PxError> {
    if norm == "META.toml" {
        return Ok(PathKind::Meta);
    }
    if let Some(rest) = norm.strip_prefix("data/") {
        if rest.is_empty() {
            return Ok(PathKind::DataDir);
        }
        // rest must not contain traversal (already validated) but ensure not empty components
        return Ok(PathKind::DataFile(rest.to_string()));
    }
    // allow "data" itself as directory entry
    if norm == "data" {
        return Ok(PathKind::DataRoot);
    }
    Err(PxError::PathTraversal(format!(
        "entry outside data/: {}",
        norm
    )))
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PathKind {
    Meta,
    DataRoot,
    DataDir,
    DataFile(String),
}

/// Validate install path derived from data/ relative path.
pub fn validate_install_path(rel: &str) -> Result<String, PxError> {
    let norm = validate_entry_path(rel)?;
    if norm.is_empty() {
        return Err(PxError::PathTraversal("empty install path".into()));
    }
    // must not be just "." or "/"
    let install = format!("/{}", norm);
    Ok(install)
}

/// Check SHA-256 hex format.
pub fn is_valid_sha256(s: &str) -> bool {
    s.len() == 64 && s.chars().all(|c| c.is_ascii_hexdigit())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn valid_relative_path() {
        assert_eq!(
            validate_entry_path("data/usr/bin/foo").unwrap(),
            "data/usr/bin/foo"
        );
    }

    #[test]
    fn reject_absolute() {
        assert!(validate_entry_path("/etc/passwd").is_err());
    }

    #[test]
    fn reject_traversal() {
        assert!(validate_entry_path("data/../etc/passwd").is_err());
    }

    #[test]
    fn reject_backslash() {
        assert!(validate_entry_path("data\\etc\\passwd").is_err());
    }

    #[test]
    fn reject_nul() {
        assert!(validate_entry_path("data/foo\0bar").is_err());
    }

    #[test]
    fn reject_empty() {
        assert!(validate_entry_path("").is_err());
        assert!(validate_entry_path("///").is_err());
    }

    #[test]
    fn classify_meta() {
        assert_eq!(classify_path("META.toml").unwrap(), PathKind::Meta);
    }

    #[test]
    fn classify_outside_data() {
        assert!(classify_path("etc/passwd").is_err());
    }

    #[test]
    fn sha256_validation() {
        assert!(is_valid_sha256(&"a".repeat(64)));
        assert!(!is_valid_sha256("short"));
        assert!(!is_valid_sha256(&"g".repeat(64)));
    }
}
