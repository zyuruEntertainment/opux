//! Installed package database (M3.4).

pub mod connection;
pub mod deps;
pub mod files;
pub mod installed;
pub mod schema;
pub mod transactions;
pub mod types;
pub mod validate;

/// Schema version stored in SQLite `PRAGMA user_version`.
pub const INSTALLED_SCHEMA_VERSION: i64 = 1;

pub use connection::InstalledDb;
pub use schema::{
    create_schema, INSTALLED_REQUIRED_COLUMNS, INSTALLED_REQUIRED_INDEXES,
    INSTALLED_REQUIRED_TABLES,
};
pub use types::{
    DependencyRecord, InstalledFile, InstalledFileRecord, InstalledPackage, InstalledPackageRecord,
    TransactionFileAction, TransactionFileRecord, TransactionRecord, TransactionStatus,
    TransactionType,
};
