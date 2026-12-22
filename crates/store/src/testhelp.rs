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

    fn run(path: &Path, sql: &str) -> Result<(), StoreError> {
        Connection::open(path)
            .and_then(|conn| conn.execute_batch(sql))
            .map_err(|why| StoreError::NotOpened {
                path: path.to_path_buf(),
                why,
            })
    }

    pub fn rename_table(path: &Path, from: &str, to: &str) -> Result<(), StoreError> {
        Self::run(path, &format!("ALTER TABLE {from} RENAME TO {to}"))
    }

    pub fn set_schema(path: &Path, version: usize) -> Result<(), StoreError> {
        Self::run(path, &format!("PRAGMA user_version = {version}"))
    }

    pub fn refuse_inserts(path: &Path, table: &str, why: &str) -> Result<(), StoreError> {
        Self::run(
            path,
            &format!(
                "CREATE TRIGGER refuse_{table} BEFORE INSERT ON {table} \
                 BEGIN SELECT RAISE(ABORT, '{why}'); END"
            ),
        )
    }

    pub fn refuse_inserts_of(
        path: &Path,
        table: &str,
        name_like: &str,
        why: &str,
    ) -> Result<(), StoreError> {
        Self::run(
            path,
            &format!(
                "CREATE TRIGGER refuse_{table} BEFORE INSERT ON {table} \
                 WHEN new.name LIKE '{name_like}' \
                 BEGIN SELECT RAISE(ABORT, '{why}'); END"
            ),
        )
    }

    pub fn accept_inserts(path: &Path, table: &str) -> Result<(), StoreError> {
        Self::run(path, &format!("DROP TRIGGER refuse_{table}"))
    }

    pub fn refuse_updates(path: &Path, table: &str, why: &str) -> Result<(), StoreError> {
        Self::run(
            path,
            &format!(
                "CREATE TRIGGER refuse_{table}_updates BEFORE UPDATE ON {table} \
                 BEGIN SELECT RAISE(ABORT, '{why}'); END"
            ),
        )
    }

    pub fn accept_updates(path: &Path, table: &str) -> Result<(), StoreError> {
        Self::run(path, &format!("DROP TRIGGER refuse_{table}_updates"))
    }

    pub fn refuse_updates_of(
        path: &Path,
        table: &str,
        name_like: &str,
        why: &str,
    ) -> Result<(), StoreError> {
        Self::run(
            path,
            &format!(
                "CREATE TRIGGER refuse_{table}_updates_of BEFORE UPDATE ON {table} \
                 WHEN old.name LIKE '{name_like}' \
                 BEGIN SELECT RAISE(ABORT, '{why}'); END"
            ),
        )
    }

    pub fn refuse_deletes_of(
        path: &Path,
        table: &str,
        name_like: &str,
        why: &str,
    ) -> Result<(), StoreError> {
        Self::run(
            path,
            &format!(
                "CREATE TRIGGER refuse_{table}_deletes BEFORE DELETE ON {table} \
                 WHEN old.name LIKE '{name_like}' \
                 BEGIN SELECT RAISE(ABORT, '{why}'); END"
            ),
        )
    }
}
