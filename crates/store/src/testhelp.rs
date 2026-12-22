use std::path::Path;

use rusqlite::Connection;

use crate::keep::note_name;
use crate::store::Db;
use crate::StoreError;
use prw_types::failure::{refused, Failure};

pub struct TestDb;

impl TestDb {
    pub fn hide_serve(conn: &Db, name: &str) -> Result<(), Failure> {
        Self::cast_serve(conn, name, "BLOB")
    }

    pub fn show_serve(conn: &Db, name: &str) -> Result<(), Failure> {
        Self::cast_serve(conn, name, "TEXT")
    }

    pub fn hide_note(conn: &Db, kind: &str, key: &str) -> Result<(), Failure> {
        Self::hide_serve(conn, &note_name(kind, key))
    }

    pub fn show_note(conn: &Db, kind: &str, key: &str) -> Result<(), Failure> {
        Self::show_serve(conn, &note_name(kind, key))
    }

    fn cast_serve(conn: &Db, name: &str, to: &str) -> Result<(), Failure> {
        let changed = conn.write(|tx| {
            tx.exec(
                &format!("UPDATE serve SET value = CAST(value AS {to}) WHERE name = ?1"),
                [name],
            )
        })?;
        if changed == 1 {
            Ok(())
        } else {
            Err(refused(format!("{name} is not kept")))
        }
    }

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

    pub fn set_schema(path: &Path, version: usize) -> Result<(), StoreError> {
        let broken = |why| StoreError::NotOpened {
            path: path.to_path_buf(),
            why,
        };
        let conn = Connection::open(path).map_err(broken)?;
        conn.execute_batch(&format!("PRAGMA user_version = {version}"))
            .map_err(broken)?;
        Ok(())
    }

    pub fn refuse_inserts(path: &Path, table: &str, why: &str) -> Result<(), StoreError> {
        let broken = |why| StoreError::NotOpened {
            path: path.to_path_buf(),
            why,
        };
        let conn = Connection::open(path).map_err(broken)?;
        conn.execute(
            &format!(
                "CREATE TRIGGER refuse_{table} BEFORE INSERT ON {table} \
                 BEGIN SELECT RAISE(ABORT, '{why}'); END"
            ),
            [],
        )
        .map_err(broken)?;
        Ok(())
    }

    pub fn accept_inserts(path: &Path, table: &str) -> Result<(), StoreError> {
        let broken = |why| StoreError::NotOpened {
            path: path.to_path_buf(),
            why,
        };
        let conn = Connection::open(path).map_err(broken)?;
        conn.execute(&format!("DROP TRIGGER refuse_{table}"), [])
            .map_err(broken)?;
        Ok(())
    }

    pub fn refuse_updates(path: &Path, table: &str, why: &str) -> Result<(), StoreError> {
        let broken = |why| StoreError::NotOpened {
            path: path.to_path_buf(),
            why,
        };
        let conn = Connection::open(path).map_err(broken)?;
        conn.execute(
            &format!(
                "CREATE TRIGGER refuse_{table}_updates BEFORE UPDATE ON {table} \
                 BEGIN SELECT RAISE(ABORT, '{why}'); END"
            ),
            [],
        )
        .map_err(broken)?;
        Ok(())
    }

    pub fn accept_updates(path: &Path, table: &str) -> Result<(), StoreError> {
        let broken = |why| StoreError::NotOpened {
            path: path.to_path_buf(),
            why,
        };
        let conn = Connection::open(path).map_err(broken)?;
        conn.execute(&format!("DROP TRIGGER refuse_{table}_updates"), [])
            .map_err(broken)?;
        Ok(())
    }

    pub fn refuse_updates_of(
        path: &Path,
        table: &str,
        name_like: &str,
        why: &str,
    ) -> Result<(), StoreError> {
        let broken = |why| StoreError::NotOpened {
            path: path.to_path_buf(),
            why,
        };
        let conn = Connection::open(path).map_err(broken)?;
        conn.execute(
            &format!(
                "CREATE TRIGGER refuse_{table}_updates_of BEFORE UPDATE ON {table} \
                 WHEN old.name LIKE '{name_like}' \
                 BEGIN SELECT RAISE(ABORT, '{why}'); END"
            ),
            [],
        )
        .map_err(broken)?;
        Ok(())
    }

    pub fn refuse_deletes_of(
        path: &Path,
        table: &str,
        name_like: &str,
        why: &str,
    ) -> Result<(), StoreError> {
        let broken = |why| StoreError::NotOpened {
            path: path.to_path_buf(),
            why,
        };
        let conn = Connection::open(path).map_err(broken)?;
        conn.execute(
            &format!(
                "CREATE TRIGGER refuse_{table}_deletes BEFORE DELETE ON {table} \
                 WHEN old.name LIKE '{name_like}' \
                 BEGIN SELECT RAISE(ABORT, '{why}'); END"
            ),
            [],
        )
        .map_err(broken)?;
        Ok(())
    }
}
