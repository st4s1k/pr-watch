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

#[test]
fn the_say_step_keeps_each_old_reply_meaning() {
    let folder = Folder::new("say-step");
    let before = super::STEPS
        .iter()
        .position(|step| step.contains("ALTER TABLE replies DROP COLUMN status"))
        .unwrap();
    let old = rusqlite::Connection::open(folder.db()).unwrap();
    for step in &super::STEPS[..before] {
        old.execute_batch(step).unwrap();
    }
    old.execute_batch(&format!("PRAGMA user_version = {before}"))
        .unwrap();
    old.execute_batch(
        "INSERT INTO replies (id, key, thread, body, at, status) VALUES
            (1, 'orders#167', 't-1', 'x', 10, 0),
            (2, 'orders#167', 't-2', 'x', 20, 1),
            (3, 'orders#167', 't-3', 'x', 30, 2),
            (4, 'orders#167', 't-4', 'x', 40, 1);
         INSERT INTO serve (name, value) VALUES
            ('note:reply-posted-at:orders#167/t-3', '1970-01-01T00:16:40Z'),
            ('note:reply-unsure:orders#167/t-4', '1'),
            ('note:push_note:orders#1', 'one'),
            ('note:push_note:orders#2', 'two'),
            ('note:push_note_due:orders#2', '1');",
    )
    .unwrap();
    drop(old);

    let conn = super::open_migrating(&folder.db()).unwrap();

    let mut query = conn
        .prepare(
            "SELECT key, state, since FROM states WHERE tbl = 'say' AND key LIKE '%/reply/%' ORDER BY key",
        )
        .unwrap();
    let rows: Vec<(String, String, i64)> = query
        .query_map([], |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)))
        .unwrap()
        .map(Result::unwrap)
        .collect();
    let kept = |id, state: &str, since| (format!("orders#167/reply/{id}"), state.into(), since);
    assert_eq!(
        rows,
        [
            kept(1, "written", 10),
            kept(2, "due", 20),
            kept(3, "posted", 1000),
            kept(4, "unsure", 40),
        ]
    );
    let said = |sql: &str| -> String { conn.query_row(sql, [], |row| row.get(0)).unwrap() };
    assert_eq!(
        said("SELECT group_concat(key || ' ' || state, ', ') FROM (SELECT key, state FROM states WHERE key LIKE '%/note' ORDER BY key)"),
        "orders#1/note written, orders#2/note due"
    );
    assert_eq!(
        said("SELECT group_concat(name, ', ') FROM (SELECT name FROM serve ORDER BY name)"),
        "note:push_note:orders#1, note:push_note:orders#2"
    );
}

#[test]
fn a_database_from_a_newer_build_is_refused_and_left_as_it_is() {
    let folder = Folder::new("newer");
    let newer = super::SCHEMA + 1;
    drop(open(&folder.db()).unwrap());
    rusqlite::Connection::open(folder.db())
        .unwrap()
        .execute_batch(&format!("PRAGMA user_version = {newer}"))
        .unwrap();

    let opened = open(&folder.db());

    assert!(
        matches!(opened, Err(StoreError::Newer { schema, known, .. }) if schema == newer && known == super::SCHEMA),
        "{:?}",
        opened.err()
    );
    let after = rusqlite::Connection::open(folder.db()).unwrap();
    assert_eq!(
        setting(&after, "user_version"),
        i64::try_from(newer).unwrap()
    );
}

fn make_older(folder: &Folder, version: usize) {
    let conn = rusqlite::Connection::open(folder.db()).unwrap();
    for (number, step) in super::STEPS.iter().enumerate().take(version) {
        conn.execute_batch(step).unwrap();
        conn.execute_batch(&format!("PRAGMA user_version = {}", number + 1))
            .unwrap();
    }
}

#[test]
fn a_plain_open_leaves_an_older_database_and_its_writes_say_the_schemas() {
    let folder = Folder::new("older");
    make_older(&folder, super::SCHEMA - 2);

    let mut conn = open(&folder.db()).unwrap();
    let wrote: Result<(), rusqlite::Error> = Store::write(&mut conn, |_| Ok(()));

    assert_eq!(
        setting(&conn, "user_version"),
        i64::try_from(super::SCHEMA - 2).unwrap()
    );
    let line = format!(
        "the app's database is at schema {}, this build expects {}",
        super::SCHEMA - 2,
        super::SCHEMA
    );
    assert_eq!(wrote.err().map(|e| e.to_string()), Some(line));
}

#[test]
fn the_app_s_open_takes_an_older_database_to_this_schema() {
    let folder = Folder::new("moves");
    make_older(&folder, super::SCHEMA - 2);

    let conn = super::open_migrating(&folder.db()).unwrap();

    assert_eq!(
        setting(&conn, "user_version"),
        i64::try_from(super::SCHEMA).unwrap()
    );
}
