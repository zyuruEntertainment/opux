use crate::error::PxError;
use std::path::PathBuf;
use url::Url;

pub struct RepoSource {
    pub root: PathBuf,
    pub db_path: PathBuf,
}

impl RepoSource {
    pub fn from_url(url_str: &str) -> Result<Self, PxError> {
        let url = Url::parse(url_str).map_err(|e| PxError::InvalidRepoUrl(e.to_string()))?;

        if url.scheme() != "file" {
            return Err(PxError::UnsupportedScheme(url.scheme().to_string()));
        }
        // host must be empty or localhost
        if let Some(host) = url.host_str() {
            if !host.is_empty() && host != "localhost" {
                return Err(PxError::InvalidRepoUrl(
                    "file:// with host not supported".into(),
                ));
            }
        }

        let path_str = url.path();
        if path_str.is_empty() {
            return Err(PxError::InvalidRepoUrl("empty path".into()));
        }

        // Percent-decode is handled by url crate's path() already decoded.
        // Reject traversal components before canonicalize.
        if path_str.contains("..") {
            return Err(PxError::InvalidRepoUrl("path traversal not allowed".into()));
        }

        let path = PathBuf::from(path_str);
        if !path.is_absolute() {
            return Err(PxError::InvalidRepoUrl("path must be absolute".into()));
        }

        let canonical = path
            .canonicalize()
            .map_err(|_| PxError::RepoNotFound(path.display().to_string()))?;

        if !canonical.is_dir() {
            return Err(PxError::RepoNotFound(format!(
                "not a directory: {}",
                canonical.display()
            )));
        }

        let db_candidate = canonical.join("repo.db");
        if !db_candidate.is_file() {
            return Err(PxError::RepoDbMissing("repo.db is missing".into()));
        }
        // Resolve the actual database path (follows symlinks) and ensure it
        // remains inside the canonical repository root.
        let db_path = db_candidate
            .canonicalize()
            .map_err(|_| PxError::RepoDbMissing("repo.db cannot be resolved".into()))?;
        if !db_path.starts_with(&canonical) {
            return Err(PxError::InvalidRepoUrl(
                "repo.db symlink escapes repository root".into(),
            ));
        }

        Ok(RepoSource {
            root: canonical,
            db_path,
        })
    }
}
