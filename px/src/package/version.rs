use crate::error::PxError;
use std::cmp::Ordering;

/// A package version with epoch, semver version, and release.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PackageVersion {
    pub epoch: u32,
    pub version: semver::Version,
    pub release: u32,
}

impl PackageVersion {
    pub fn parse(s: &str, epoch: u32, release: u32) -> Result<Self, PxError> {
        let version = s
            .parse::<semver::Version>()
            .map_err(|e| PxError::InvalidVersion(e.to_string()))?;
        Ok(Self {
            epoch,
            version,
            release,
        })
    }

    pub fn from_meta(meta: &crate::package::meta::PackageMeta) -> Result<Self, PxError> {
        Self::parse(&meta.version, meta.epoch, meta.release)
    }
}

impl Ord for PackageVersion {
    fn cmp(&self, other: &Self) -> Ordering {
        self.epoch
            .cmp(&other.epoch)
            .then_with(|| self.version.cmp(&other.version))
            .then_with(|| self.release.cmp(&other.release))
    }
}

impl PartialOrd for PackageVersion {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn higher_version() {
        let a = PackageVersion::parse("1.0.0", 0, 1).unwrap();
        let b = PackageVersion::parse("2.0.0", 0, 1).unwrap();
        assert!(b > a);
    }

    #[test]
    fn epoch_dominates() {
        let a = PackageVersion::parse("9.9.9", 0, 1).unwrap();
        let b = PackageVersion::parse("1.0.0", 1, 1).unwrap();
        assert!(b > a);
    }

    #[test]
    fn release_breaks_tie() {
        let a = PackageVersion::parse("1.0.0", 0, 1).unwrap();
        let b = PackageVersion::parse("1.0.0", 0, 2).unwrap();
        assert!(b > a);
    }

    #[test]
    fn equal_versions() {
        let a = PackageVersion::parse("1.2.3", 0, 1).unwrap();
        let b = PackageVersion::parse("1.2.3", 0, 1).unwrap();
        assert_eq!(a, b);
    }
}
