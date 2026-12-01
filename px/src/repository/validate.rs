// Validation helpers for repository databases.
// Most validation lives in database.rs (RepositoryDb::validate).
// This module provides reusable checks.

use crate::error::PxError;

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
    if p.starts_with('/') || p.contains("..") {
        return Err(PxError::RepoValidation(format!("unsafe filename: {}", p)));
    }
    Ok(())
}
