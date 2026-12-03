use std::fmt;
use std::str::FromStr;

/// Data required to insert an installed package record.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InstalledPackageRecord {
    pub name: String,
    pub version: String,
    pub epoch: u32,
    pub release: u32,
    pub arch: String,
    pub description: Option<String>,
    pub url: Option<String>,
    pub license: Option<String>,
    pub sha256: String,
    pub install_date: String,
}

/// An installed package row as read from the database.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InstalledPackage {
    pub id: i64,
    pub name: String,
    pub version: String,
    pub epoch: u32,
    pub release: u32,
    pub arch: String,
    pub description: Option<String>,
    pub url: Option<String>,
    pub license: Option<String>,
    pub sha256: String,
    pub install_date: String,
}

/// Data required to insert an installed file record.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InstalledFileRecord {
    pub package_id: i64,
    pub path: String,
    pub sha256: String,
    pub mode: String,
    pub size: u64,
    pub is_dir: bool,
}

/// An installed file row as read from the database.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InstalledFile {
    pub id: i64,
    pub package_id: i64,
    pub path: String,
    pub sha256: String,
    pub mode: String,
    pub size: u64,
    pub is_dir: bool,
}

/// A dependency record for an installed package.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DependencyRecord {
    pub package_id: i64,
    pub dep_name: String,
    pub version_constraint: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TransactionType {
    Install,
    Remove,
    Upgrade,
}

impl fmt::Display for TransactionType {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let s = match self {
            TransactionType::Install => "install",
            TransactionType::Remove => "remove",
            TransactionType::Upgrade => "upgrade",
        };
        write!(f, "{}", s)
    }
}

impl FromStr for TransactionType {
    type Err = String;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s {
            "install" => Ok(TransactionType::Install),
            "remove" => Ok(TransactionType::Remove),
            "upgrade" => Ok(TransactionType::Upgrade),
            other => Err(format!("invalid transaction type: {}", other)),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TransactionStatus {
    Pending,
    Committed,
    RolledBack,
    Failed,
}

impl fmt::Display for TransactionStatus {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let s = match self {
            TransactionStatus::Pending => "pending",
            TransactionStatus::Committed => "committed",
            TransactionStatus::RolledBack => "rolled_back",
            TransactionStatus::Failed => "failed",
        };
        write!(f, "{}", s)
    }
}

impl FromStr for TransactionStatus {
    type Err = String;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s {
            "pending" => Ok(TransactionStatus::Pending),
            "committed" => Ok(TransactionStatus::Committed),
            "rolled_back" => Ok(TransactionStatus::RolledBack),
            "failed" => Ok(TransactionStatus::Failed),
            other => Err(format!("invalid transaction status: {}", other)),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TransactionFileAction {
    Added,
    Modified,
    Removed,
}

impl fmt::Display for TransactionFileAction {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let s = match self {
            TransactionFileAction::Added => "added",
            TransactionFileAction::Modified => "modified",
            TransactionFileAction::Removed => "removed",
        };
        write!(f, "{}", s)
    }
}

impl FromStr for TransactionFileAction {
    type Err = String;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s {
            "added" => Ok(TransactionFileAction::Added),
            "modified" => Ok(TransactionFileAction::Modified),
            "removed" => Ok(TransactionFileAction::Removed),
            other => Err(format!("invalid transaction file action: {}", other)),
        }
    }
}

/// Transaction metadata row. `packages` is a JSON array string.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TransactionRecord {
    pub id: Option<i64>,
    pub timestamp: String,
    pub transaction_type: TransactionType,
    pub status: TransactionStatus,
    pub packages: String,
}

/// A file operation recorded for a transaction.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TransactionFileRecord {
    pub id: Option<i64>,
    pub transaction_id: i64,
    pub path: String,
    pub action: TransactionFileAction,
    pub backup_path: Option<String>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn transaction_type_roundtrip() {
        for (variant, text) in [
            (TransactionType::Install, "install"),
            (TransactionType::Remove, "remove"),
            (TransactionType::Upgrade, "upgrade"),
        ] {
            assert_eq!(variant.to_string(), text);
            assert_eq!(TransactionType::from_str(text).unwrap(), variant);
        }
        assert!(TransactionType::from_str("other").is_err());
    }

    #[test]
    fn transaction_status_roundtrip() {
        for (variant, text) in [
            (TransactionStatus::Pending, "pending"),
            (TransactionStatus::Committed, "committed"),
            (TransactionStatus::RolledBack, "rolled_back"),
            (TransactionStatus::Failed, "failed"),
        ] {
            assert_eq!(variant.to_string(), text);
            assert_eq!(TransactionStatus::from_str(text).unwrap(), variant);
        }
        assert!(TransactionStatus::from_str("unknown").is_err());
    }

    #[test]
    fn transaction_file_action_roundtrip() {
        for (variant, text) in [
            (TransactionFileAction::Added, "added"),
            (TransactionFileAction::Modified, "modified"),
            (TransactionFileAction::Removed, "removed"),
        ] {
            assert_eq!(variant.to_string(), text);
            assert_eq!(TransactionFileAction::from_str(text).unwrap(), variant);
        }
        assert!(TransactionFileAction::from_str("other").is_err());
    }
}
