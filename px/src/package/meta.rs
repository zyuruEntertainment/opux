use serde::Deserialize;
use crate::error::PxError;

/// Metadata parsed from META.toml inside a .px package.
#[derive(Debug, Clone, Deserialize, PartialEq, Eq)]
pub struct PackageMeta {
    pub name: String,
    pub version: String,
    #[serde(default)]
    pub epoch: u32,
    #[serde(default = "default_release")]
    pub release: u32,
    pub arch: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub url: String,
    #[serde(default)]
    pub license: String,
    #[serde(default)]
    pub depends: Vec<String>,
    #[serde(default)]
    pub makedepends: Vec<String>,
    #[serde(default)]
    pub provides: Vec<String>,
    #[serde(default)]
    pub conflicts: Vec<String>,
    #[serde(default)]
    pub replaces: Vec<String>,
}

fn default_release() -> u32 {
    1
}

impl PackageMeta {
    /// Parse and validate metadata from a TOML string.
    pub fn from_toml(s: &str) -> Result<Self, PxError> {
        let meta: PackageMeta = toml::from_str(s)?;
        meta.validate()?;
        Ok(meta)
    }

    fn validate(&self) -> Result<(), PxError> {
        if self.name.is_empty() {
            return Err(PxError::InvalidMetadata("name is empty".into()));
        }
        if !self.name.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '.' || c == '_' || c == '+' || c == '-') {
            return Err(PxError::InvalidMetadata(format!("invalid name: {}", self.name)));
        }
        if self.version.is_empty() {
            return Err(PxError::InvalidMetadata("version is empty".into()));
        }
        // basic semver check
        self.version.parse::<semver::Version>()
            .map_err(|e| PxError::InvalidVersion(e.to_string()))?;
        if self.arch.is_empty() {
            return Err(PxError::InvalidMetadata("arch is empty".into()));
        }
        for dep in &self.depends {
            if dep.is_empty() {
                return Err(PxError::InvalidMetadata("empty dependency".into()));
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_valid_meta() {
        let toml = r#"
name = "example"
version = "1.2.3"
arch = "x86_64"
description = "desc"
depends = ["libc", "zlib>=1.2"]
"#;
        let meta = PackageMeta::from_toml(toml).unwrap();
        assert_eq!(meta.name, "example");
        assert_eq!(meta.version, "1.2.3");
        assert_eq!(meta.epoch, 0);
        assert_eq!(meta.release, 1);
        assert_eq!(meta.depends, vec!["libc", "zlib>=1.2"]);
    }

    #[test]
    fn reject_empty_name() {
        let toml = r#"
name = ""
version = "1.0.0"
arch = "x86_64"
"#;
        assert!(PackageMeta::from_toml(toml).is_err());
    }

    #[test]
    fn reject_invalid_version() {
        let toml = r#"
name = "example"
version = "not-a-version"
arch = "x86_64"
"#;
        assert!(PackageMeta::from_toml(toml).is_err());
    }

    #[test]
    fn reject_invalid_name_chars() {
        let toml = r#"
name = "Bad Name"
version = "1.0.0"
arch = "x86_64"
"#;
        assert!(PackageMeta::from_toml(toml).is_err());
    }

    #[test]
    fn default_release_is_one() {
        let toml = r#"
name = "example"
version = "1.0.0"
arch = "x86_64"
"#;
        let meta = PackageMeta::from_toml(toml).unwrap();
        assert_eq!(meta.release, 1);
        assert_eq!(meta.epoch, 0);
    }
}
