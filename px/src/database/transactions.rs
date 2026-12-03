//! Transaction metadata records (M3.4.6).

use crate::database::types::{
    TransactionFileAction, TransactionFileRecord, TransactionRecord, TransactionStatus,
    TransactionType,
};
use crate::database::validate::is_json_string_array;
use crate::database::InstalledDb;
use crate::error::PxError;
use rusqlite::{params, Row};

fn parse_transaction_type(s: &str) -> Result<TransactionType, PxError> {
    s.parse::<TransactionType>()
        .map_err(|e| PxError::InstalledValidation(format!("invalid transaction type: {}", e)))
}

fn parse_transaction_status(s: &str) -> Result<TransactionStatus, PxError> {
    s.parse::<TransactionStatus>()
        .map_err(|e| PxError::InstalledValidation(format!("invalid transaction status: {}", e)))
}

fn parse_action(s: &str) -> Result<TransactionFileAction, PxError> {
    s.parse::<TransactionFileAction>().map_err(|e| {
        PxError::InstalledValidation(format!("invalid transaction file action: {}", e))
    })
}

type TransactionTuple = (i64, String, String, String, String);
type TransactionFileTuple = (i64, i64, String, String, Option<String>);

fn transaction_tuple(row: &Row<'_>) -> rusqlite::Result<TransactionTuple> {
    Ok((
        row.get(0)?,
        row.get(1)?,
        row.get(2)?,
        row.get(3)?,
        row.get(4)?,
    ))
}

fn transaction_from_tuple(t: TransactionTuple) -> Result<TransactionRecord, PxError> {
    Ok(TransactionRecord {
        id: Some(t.0),
        timestamp: t.1,
        transaction_type: parse_transaction_type(&t.2)?,
        status: parse_transaction_status(&t.3)?,
        packages: t.4,
    })
}

fn transaction_file_tuple(row: &Row<'_>) -> rusqlite::Result<TransactionFileTuple> {
    Ok((
        row.get(0)?,
        row.get(1)?,
        row.get(2)?,
        row.get(3)?,
        row.get(4)?,
    ))
}

fn transaction_file_from_tuple(t: TransactionFileTuple) -> Result<TransactionFileRecord, PxError> {
    Ok(TransactionFileRecord {
        id: Some(t.0),
        transaction_id: t.1,
        path: t.2,
        action: parse_action(&t.3)?,
        backup_path: t.4,
    })
}

impl InstalledDb {
    /// Insert transaction metadata.
    pub fn insert_transaction(&self, tx: &TransactionRecord) -> Result<i64, PxError> {
        if tx.timestamp.is_empty() {
            return Err(PxError::InstalledValidation(
                "transaction timestamp is empty".into(),
            ));
        }
        if !is_json_string_array(&tx.packages) {
            return Err(PxError::InstalledValidation(
                "packages is not a JSON array of strings".into(),
            ));
        }
        let conn = self.connection();
        conn.execute(
            "INSERT INTO transactions (timestamp, type, status, packages) VALUES (?1,?2,?3,?4)",
            params![
                tx.timestamp,
                tx.transaction_type.to_string(),
                tx.status.to_string(),
                tx.packages,
            ],
        )
        .map_err(|e| PxError::InvalidInstalledDb(e.to_string()))?;
        Ok(conn.last_insert_rowid())
    }

    /// Update only the status of a transaction.
    pub fn update_transaction_status(
        &self,
        id: i64,
        status: TransactionStatus,
    ) -> Result<(), PxError> {
        let changed = self
            .connection()
            .execute(
                "UPDATE transactions SET status = ?2 WHERE id = ?1",
                params![id, status.to_string()],
            )
            .map_err(|e| PxError::InvalidInstalledDb(e.to_string()))?;
        if changed == 0 {
            return Err(PxError::InstalledValidation(format!(
                "transaction not found: {}",
                id
            )));
        }
        Ok(())
    }

    /// Insert a file-operation record for a transaction.
    pub fn insert_transaction_file(&self, record: &TransactionFileRecord) -> Result<i64, PxError> {
        if record.path.is_empty() {
            return Err(PxError::InstalledValidation(
                "transaction file path is empty".into(),
            ));
        }
        let conn = self.connection();
        let exists: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM transactions WHERE id=?1",
                [record.transaction_id],
                |r| r.get(0),
            )
            .map_err(|e| PxError::InvalidInstalledDb(e.to_string()))?;
        if exists == 0 {
            return Err(PxError::InstalledValidation(format!(
                "unknown transaction_id: {}",
                record.transaction_id
            )));
        }
        conn.execute(
            "INSERT INTO transaction_files \
             (transaction_id, path, action, backup_path) VALUES (?1,?2,?3,?4)",
            params![
                record.transaction_id,
                record.path,
                record.action.to_string(),
                record.backup_path,
            ],
        )
        .map_err(|e| {
            if e.to_string()
                .contains("UNIQUE constraint failed: transaction_files")
            {
                PxError::InstalledValidation(format!(
                    "duplicate transaction file: {} / {} / {}",
                    record.transaction_id, record.path, record.action
                ))
            } else {
                PxError::InvalidInstalledDb(e.to_string())
            }
        })?;
        Ok(conn.last_insert_rowid())
    }

    /// List all transactions ordered by id.
    pub fn list_transactions(&self) -> Result<Vec<TransactionRecord>, PxError> {
        let conn = self.connection();
        let mut stmt = conn
            .prepare("SELECT id, timestamp, type, status, packages FROM transactions ORDER BY id")
            .map_err(|e| PxError::InvalidInstalledDb(e.to_string()))?;
        let rows = stmt
            .query_map([], transaction_tuple)
            .map_err(|e| PxError::InvalidInstalledDb(e.to_string()))?;
        let mut out = Vec::new();
        for row in rows {
            let t = row.map_err(|e| PxError::InvalidInstalledDb(e.to_string()))?;
            out.push(transaction_from_tuple(t)?);
        }
        Ok(out)
    }

    /// List file-operation records for a transaction.
    pub fn list_transaction_files(
        &self,
        tx_id: i64,
    ) -> Result<Vec<TransactionFileRecord>, PxError> {
        let conn = self.connection();
        let mut stmt = conn
            .prepare(
                "SELECT id, transaction_id, path, action, backup_path \
                 FROM transaction_files WHERE transaction_id = ?1 ORDER BY path, action",
            )
            .map_err(|e| PxError::InvalidInstalledDb(e.to_string()))?;
        let rows = stmt
            .query_map(params![tx_id], transaction_file_tuple)
            .map_err(|e| PxError::InvalidInstalledDb(e.to_string()))?;
        let mut out = Vec::new();
        for row in rows {
            let t = row.map_err(|e| PxError::InvalidInstalledDb(e.to_string()))?;
            out.push(transaction_file_from_tuple(t)?);
        }
        Ok(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn db() -> InstalledDb {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("installed.db");
        let database = InstalledDb::open_or_create(&path).unwrap();
        std::mem::forget(dir);
        database
    }

    fn tx(packages: &str) -> TransactionRecord {
        TransactionRecord {
            id: None,
            timestamp: "0".to_string(),
            transaction_type: TransactionType::Install,
            status: TransactionStatus::Pending,
            packages: packages.to_string(),
        }
    }

    fn tx_file(tx_id: i64, path: &str) -> TransactionFileRecord {
        TransactionFileRecord {
            id: None,
            transaction_id: tx_id,
            path: path.to_string(),
            action: TransactionFileAction::Added,
            backup_path: None,
        }
    }

    #[test]
    fn insert_and_list_transactions() {
        let database = db();
        let id = database.insert_transaction(&tx("[\"hello\"]")).unwrap();
        assert!(id > 0);
        let list = database.list_transactions().unwrap();
        assert_eq!(list.len(), 1);
        assert_eq!(list[0].id, Some(id));
        assert_eq!(list[0].transaction_type, TransactionType::Install);
        assert_eq!(list[0].status, TransactionStatus::Pending);
    }

    #[test]
    fn empty_transaction_list() {
        let database = db();
        assert!(database.list_transactions().unwrap().is_empty());
    }

    #[test]
    fn update_status() {
        let database = db();
        let id = database.insert_transaction(&tx("[]")).unwrap();
        database
            .update_transaction_status(id, TransactionStatus::Committed)
            .unwrap();
        let list = database.list_transactions().unwrap();
        assert_eq!(list[0].status, TransactionStatus::Committed);
    }

    #[test]
    fn invalid_transaction_id_on_status_update() {
        let database = db();
        assert!(matches!(
            database.update_transaction_status(999, TransactionStatus::Committed),
            Err(PxError::InstalledValidation(_))
        ));
    }

    #[test]
    fn valid_json_packages() {
        let database = db();
        for json in ["[]", "[\"a\"]", "[\"a\",\"b\"]", "[ \"a\" , \"b\" ]"] {
            assert!(
                database.insert_transaction(&tx(json)).is_ok(),
                "rejected: {}",
                json
            );
        }
    }

    #[test]
    fn invalid_json_packages() {
        let database = db();
        for json in [
            "notjson",
            "{}",
            "\"scalar\"",
            "[1]",
            "[\"a\", 2]",
            "[\"a\"",
            "{\"a\":\"b\"}",
            "null",
        ] {
            assert!(
                matches!(
                    database.insert_transaction(&tx(json)),
                    Err(PxError::InstalledValidation(_))
                ),
                "accepted invalid json: {}",
                json
            );
        }
    }

    #[test]
    fn empty_timestamp_rejected() {
        let database = db();
        let mut record = tx("[]");
        record.timestamp.clear();
        assert!(matches!(
            database.insert_transaction(&record),
            Err(PxError::InstalledValidation(_))
        ));
    }

    #[test]
    fn insert_and_list_transaction_files() {
        let database = db();
        let id = database.insert_transaction(&tx("[\"hello\"]")).unwrap();
        let file_id = database
            .insert_transaction_file(&tx_file(id, "/usr/bin/hello"))
            .unwrap();
        assert!(file_id > 0);
        let files = database.list_transaction_files(id).unwrap();
        assert_eq!(files.len(), 1);
        assert_eq!(files[0].action, TransactionFileAction::Added);
        assert!(files[0].backup_path.is_none());
    }

    #[test]
    fn invalid_transaction_id_on_file_insert() {
        let database = db();
        assert!(matches!(
            database.insert_transaction_file(&tx_file(999, "/usr/bin/x")),
            Err(PxError::InstalledValidation(_))
        ));
    }

    #[test]
    fn duplicate_transaction_file_rejected() {
        let database = db();
        let id = database.insert_transaction(&tx("[]")).unwrap();
        database
            .insert_transaction_file(&tx_file(id, "/usr/bin/a"))
            .unwrap();
        assert!(matches!(
            database.insert_transaction_file(&tx_file(id, "/usr/bin/a")),
            Err(PxError::InstalledValidation(_))
        ));
        assert_eq!(database.list_transaction_files(id).unwrap().len(), 1);
    }

    #[test]
    fn empty_file_path_rejected() {
        let database = db();
        let id = database.insert_transaction(&tx("[]")).unwrap();
        assert!(matches!(
            database.insert_transaction_file(&tx_file(id, "")),
            Err(PxError::InstalledValidation(_))
        ));
    }

    #[test]
    fn transaction_delete_cascades_files() {
        let database = db();
        let id = database.insert_transaction(&tx("[]")).unwrap();
        database
            .insert_transaction_file(&tx_file(id, "/usr/bin/a"))
            .unwrap();
        database
            .connection()
            .execute("DELETE FROM transactions WHERE id = ?1", params![id])
            .unwrap();
        assert!(database.list_transaction_files(id).unwrap().is_empty());
    }

    #[test]
    fn parameterized_input_handled_safely() {
        let database = db();
        let mut record = tx("[\"lib-test+quote'name\"]");
        record.timestamp = "t'0".to_string();
        let id = database.insert_transaction(&record).unwrap();
        let list = database.list_transactions().unwrap();
        assert_eq!(list[0].id, Some(id));
        assert_eq!(list[0].timestamp, "t'0");
    }
}
