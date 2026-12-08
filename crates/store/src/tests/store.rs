use std::path::PathBuf;

use super::{open, read, Store};
use crate::StoreError;

struct Folder(PathBuf);

impl Folder {
    fn new(name: &str) -> Folder {
        let path = std::env::temp_dir().join(format!("prw-store-{name}-{}", std::process::id()));
        drop(std::fs::remove_dir_all(&path));
        std::fs::create_dir_all(&path).unwrap();
        Folder(path)
    }

    fn db(&self) -> PathBuf {
        self.0.join("pr-watch.db")
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        drop(std::fs::remove_dir_all(&self.0));
    }
}

fn setting(conn: &rusqlite::Connection, name: &str) -> i64 {
    conn.query_row(&format!("PRAGMA {name}"), [], |row| row.get(0))
        .unwrap()
}

fn memories(conn: &rusqlite::Connection) -> i64 {
    conn.query_row("SELECT COUNT(*) FROM memory", [], |row| row.get(0))
        .unwrap()
}

#[test]
fn an_open_connection_has_the_three_settings() {
    let folder = Folder::new("settings");
    let conn = open(&folder.db()).unwrap();

    assert_eq!(
        (
            setting(&conn, "synchronous"),
            setting(&conn, "foreign_keys"),
            setting(&conn, "trusted_schema")
        ),
        (1, 1, 0)
    );
}

#[test]
fn a_read_connection_refuses_a_write() {
    let folder = Folder::new("read");
    drop(open(&folder.db()).unwrap());
    let conn = read(&folder.db()).unwrap();

    let wrote = conn.execute(
        "INSERT INTO memory (key, value, at) VALUES ('k', 'v', 1)",
        [],
    );

    assert!(wrote.is_err(), "{wrote:?}");
    assert_eq!(memories(&conn), 0);
}

#[test]
fn a_database_file_that_is_a_symlink_is_refused() {
    let folder = Folder::new("link");
    drop(open(&folder.0.join("real.db")).unwrap());
    std::os::unix::fs::symlink(folder.0.join("real.db"), folder.db()).unwrap();

    let opened = open(&folder.db());

    assert!(
        matches!(opened, Err(StoreError::NotOpened { .. })),
        "{:?}",
        opened.err()
    );
}

#[test]
fn a_database_under_a_symlinked_folder_opens() {
    let folder = Folder::new("linked-folder");
    std::fs::create_dir_all(folder.0.join("real")).unwrap();
    std::os::unix::fs::symlink(folder.0.join("real"), folder.0.join("state")).unwrap();

    let opened = open(&folder.0.join("state").join("pr-watch.db"));

    assert!(opened.is_ok(), "{:?}", opened.err());
    assert!(folder.0.join("real").join("pr-watch.db").exists());
}

#[test]
fn a_write_that_fails_rolls_back() {
    let folder = Folder::new("rollback");
    let mut conn = open(&folder.db()).unwrap();

    let wrote = Store::write(&mut conn, |tx| {
        tx.execute(
            "INSERT INTO memory (key, value, at) VALUES ('k', 'v', 1)",
            [],
        )?;
        tx.execute("INSERT INTO nowhere VALUES (1)", [])
    });

    assert!(wrote.is_err());
    assert_eq!(memories(&conn), 0);
}
