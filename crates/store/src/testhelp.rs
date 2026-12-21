use std::path::Path;

use rusqlite::Connection;

use crate::StoreError;

pub struct TestDb;

impl TestDb {
    pub fn rename_table(path: &Path, from: &str, to: &str) -> Result<(), StoreError> {
        let broken = |why| StoreError::NotOpened {
            path: path.to_path_buf(),
            why,
        };
        let conn = Connection::open(path).map_err(broken)?;
        conn.execute(&format!("ALTER TABLE {from} RENAME TO {to}"), [])
            .map_err(broken)?;
        Ok(())
    }
}
