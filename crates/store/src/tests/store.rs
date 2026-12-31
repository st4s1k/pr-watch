use std::path::PathBuf;

use super::{open, read, Db, SqlError, Store, SCHEMA};
use crate::keep::Keep;
use crate::{Role, StoreError};
use prw_types::failure::Failure;
use prw_types::statedir::StateDir;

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

fn setting(db: &Db, name: &str) -> i64 {
    db.rx()
        .query_row(&format!("PRAGMA {name}"), [], |row| row.get(0))
        .unwrap()
}

fn memories(db: &Db) -> i64 {
    db.rx()
        .query_row("SELECT COUNT(*) FROM memory", [], |row| row.get(0))
        .unwrap()
}

#[test]
fn an_open_connection_has_the_four_settings() {
    let folder = Folder::new("settings");
    let db = open(&folder.db()).unwrap();

    assert_eq!(
        (
            setting(&db, "synchronous"),
            setting(&db, "foreign_keys"),
            setting(&db, "trusted_schema"),
            setting(&db, "cell_size_check"),
        ),
        (1, 1, 0, 1)
    );
}

#[test]
fn a_read_connection_refuses_a_write() {
    let folder = Folder::new("read");
    drop(open(&folder.db()).unwrap());
    let db = read(&folder.db()).unwrap();

    let wrote = db.write(|tx| {
        tx.exec(
            "INSERT INTO memory (key, value, at) VALUES ('k', 'v', 1)",
            [],
        )
    });

    assert!(wrote.is_err(), "{wrote:?}");
    assert_eq!(memories(&db), 0);
}

#[cfg(unix)]
#[test]
fn a_database_file_that_is_a_symlink_is_refused() {
    let folder = Folder::new("link");
    drop(open(&folder.0.join("real.db")).unwrap());
    std::os::unix::fs::symlink(folder.0.join("real.db"), folder.db()).unwrap();

    let opened = open(&folder.db());
    let cli = Store::open_cli(&StateDir::new(&folder.0), Role::TicketWorkflow);

    assert!(
        matches!(opened, Err(StoreError::NotOpened { .. })),
        "{:?}",
        opened.err()
    );
    assert!(
        matches!(cli, Err(StoreError::NotOpened { .. })),
        "{:?}",
        cli.err()
    );
}

#[cfg(unix)]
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
fn open_cli_refuses_missing_and_mismatched_schema() {
    let folder = Folder::new("cli-mismatch");
    let state = StateDir::new(&folder.0);
    let missing = Store::open_cli(&state, Role::PrWatch);
    assert!(
        matches!(
            missing,
            Err(StoreError::VersionMismatch { found: 0, expected })
            if expected == u32::try_from(SCHEMA).unwrap()
        ),
        "{:?}",
        missing.err()
    );
    assert!(!folder.db().exists());

    let raw = rusqlite::Connection::open(folder.db()).unwrap();
    raw.execute_batch("PRAGMA user_version = 1;").unwrap();
    drop(raw);

    let mismatch = Store::open_cli(&state, Role::PrWatch);
    let err = mismatch.err().expect("version mismatch");
    assert!(
        matches!(err, StoreError::VersionMismatch { found: 1, .. }),
        "{err:?}"
    );
    assert!(err.to_string().contains("start the PR Watch app"));

    drop(std::fs::remove_file(folder.db()));
    drop(Store::open_app(&state).unwrap());
    assert!(Store::open_cli(&state, Role::PrWatch).is_ok());
}

#[cfg(unix)]
#[test]
fn open_app_sets_private_permissions() {
    use std::os::unix::fs::PermissionsExt;

    let folder = Folder::new("perms");
    let state = StateDir::new(folder.0.join("state"));
    drop(Store::open_app(&state).unwrap());

    let dir_mode = std::fs::metadata(state.join(""))
        .unwrap()
        .permissions()
        .mode()
        & 0o777;
    let db_mode = std::fs::metadata(state.db()).unwrap().permissions().mode() & 0o777;
    assert_eq!(dir_mode, 0o700);
    assert_eq!(db_mode, 0o600);
}

#[test]
fn a_write_that_fails_rolls_back() {
    let folder = Folder::new("rollback");
    let db = open(&folder.db()).unwrap();

    let wrote = db.write(|tx| -> Result<usize, SqlError> {
        tx.exec(
            "INSERT INTO memory (key, value, at) VALUES ('k', 'v', 1)",
            [],
        )?;
        tx.exec("INSERT INTO nowhere VALUES (1)", [])
    });

    assert!(wrote.is_err());
    assert_eq!(memories(&db), 0);
}

fn step_with(words: &str) -> usize {
    super::STEPS
        .iter()
        .position(|step| step.contains(words))
        .unwrap()
}

#[test]
fn the_look_marks_step_writes_the_pr_first_and_changes_nothing_when_it_runs_again() {
    let folder = Folder::new("look-marks-step");
    let step = step_with("short-done-before");
    make_older(&folder, step);
    let old = rusqlite::Connection::open(folder.db()).unwrap();
    old.execute_batch(
        "INSERT INTO serve (name, value) VALUES
            ('history', 'kept'),
            ('note:reread:item orders#7/t1', 'kept'),
            ('note:said:checks/orders#7', 'kept'),
            ('note:short-comment:checks/orders#7', '7001'),
            ('note:short-comment:conflict/acme/orders#7', '7002'),
            ('note:short-done-before:conflict/orders#12', 'def4560'),
            ('note:short-done:checks/orders#7', 'abc1230 build,lint');",
    )
    .unwrap();
    drop(old);
    let notes = |db: &Db| -> Vec<(String, String)> {
        db.rx()
            .query_map("SELECT name, value FROM serve ORDER BY name", [], |row| {
                Ok((row.get(0)?, row.get(1)?))
            })
            .unwrap()
    };
    let moved = [
        ("history", "kept"),
        ("note:reread:item orders#7/t1", "kept"),
        ("note:said:checks/orders#7", "kept"),
        ("note:short-comment:acme/orders#7/conflict", "7002"),
        ("note:short-comment:orders#7/checks", "7001"),
        ("note:short-done-before:orders#12/conflict", "def4560"),
        ("note:short-done:orders#7/checks", "abc1230 build,lint"),
    ]
    .map(|(name, value)| (name.to_string(), value.to_string()));

    let db = Store::open_app(&StateDir::new(&folder.0)).unwrap();
    assert_eq!(notes(&db), moved);
    drop(db);

    let again = rusqlite::Connection::open(folder.db()).unwrap();
    again.execute_batch(super::STEPS[step]).unwrap();
    drop(again);
    let db = Store::open_app(&StateDir::new(&folder.0)).unwrap();
    assert_eq!(notes(&db), moved);
}

#[test]
fn the_say_step_keeps_each_old_reply_meaning() {
    let folder = Folder::new("say-step");
    make_older(&folder, step_with("ALTER TABLE replies DROP COLUMN status"));
    let old = rusqlite::Connection::open(folder.db()).unwrap();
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

    let db = Store::open_app(&StateDir::new(&folder.0)).unwrap();

    let rows: Vec<(String, String, i64)> = db
        .rx()
        .query_map(
            "SELECT key, state, since FROM states WHERE tbl = 'say' AND key LIKE '%/reply/%' ORDER BY key",
            [],
            |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
        )
        .unwrap();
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
    let said = |sql: &str| -> String { db.rx().query_row(sql, [], |row| row.get(0)).unwrap() };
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
fn an_open_with_no_role_leaves_an_older_schema_as_it_is() {
    let folder = Folder::new("no-role-older");
    drop(Store::open_app(&StateDir::new(&folder.0)).unwrap());
    let raw = rusqlite::Connection::open(folder.db()).unwrap();
    raw.execute_batch("PRAGMA user_version = 1;").unwrap();
    drop(raw);

    let opened = open(&folder.db());

    assert!(
        matches!(opened, Err(StoreError::VersionMismatch { found: 1, .. })),
        "{:?}",
        opened.err()
    );
    assert_eq!(file_version(&folder), 1);
}

#[test]
fn an_open_with_no_role_makes_a_new_database() {
    let folder = Folder::new("no-role-new");

    let db = open(&folder.db()).unwrap();

    assert_eq!(setting(&db, "user_version"), i64::try_from(SCHEMA).unwrap());
}

#[test]
fn the_app_s_open_refuses_a_database_from_a_newer_build_and_leaves_it() {
    let folder = Folder::new("newer");
    let newer = super::SCHEMA + 1;
    drop(super::open_app_at(&folder.db()).unwrap());
    rusqlite::Connection::open(folder.db())
        .unwrap()
        .execute_batch(&format!("PRAGMA user_version = {newer}"))
        .unwrap();

    let opened = super::open_app_at(&folder.db());

    assert!(
        matches!(opened, Err(StoreError::Newer { schema, known, .. }) if schema == newer && known == super::SCHEMA),
        "{:?}",
        opened.err()
    );
    assert_eq!(file_version(&folder), i64::try_from(newer).unwrap());
}

fn file_version(folder: &Folder) -> i64 {
    rusqlite::Connection::open(folder.db())
        .unwrap()
        .query_row("PRAGMA user_version", [], |row| row.get(0))
        .unwrap()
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
fn a_tool_s_open_leaves_an_older_database_and_says_the_schemas() {
    let folder = Folder::new("older");
    make_older(&folder, super::SCHEMA - 2);

    let opened = super::open_cli_at(&folder.db(), super::Role::PrWatch);

    assert!(
        matches!(opened, Err(StoreError::VersionMismatch { found, expected })
            if found as usize == super::SCHEMA - 2 && expected as usize == super::SCHEMA),
        "{:?}",
        opened.err()
    );
    assert_eq!(
        file_version(&folder),
        i64::try_from(super::SCHEMA - 2).unwrap()
    );
}

#[test]
fn the_app_s_open_takes_an_older_database_to_this_schema() {
    let folder = Folder::new("moves");
    make_older(&folder, super::SCHEMA - 2);

    let conn = super::open_app_at(&folder.db()).unwrap();

    assert_eq!(
        setting(&conn, "user_version"),
        i64::try_from(super::SCHEMA).unwrap()
    );
}

#[test]
fn the_app_s_open_adds_the_index_on_the_session_key_and_keeps_the_rows() {
    let folder = Folder::new("session-key-index");
    make_older(&folder, super::SCHEMA - 1);
    rusqlite::Connection::open(folder.db())
        .unwrap()
        .execute_batch(
            "INSERT INTO sessions (id, kind, key, pr, job, host, claude, since, state, folder, began, pass)
             VALUES ('s-1', 'plan', 'PRJ-4', '', '', 's-1', '', 1, 'ended', '', 1, '')",
        )
        .unwrap();

    let conn = super::open_app_at(&folder.db()).unwrap();

    let kept: i64 = conn
        .rx()
        .query_row(
            "SELECT count(*) FROM sessions WHERE key = 'PRJ-4'",
            [],
            |row| row.get(0),
        )
        .unwrap();
    assert_eq!(kept, 1);
    let plan: String = conn
        .rx()
        .query_row(
            "EXPLAIN QUERY PLAN SELECT id FROM sessions WHERE key = 'PRJ-4'",
            [],
            |row| row.get(3),
        )
        .unwrap();
    assert!(plan.contains("sessions_key"), "{plan}");
}

#[test]
fn the_app_s_open_clears_none_sprints_in_pr_links_and_keeps_others() {
    let folder = Folder::new("pr-links-clear-none");
    make_older(&folder, 26);
    rusqlite::Connection::open(folder.db())
        .unwrap()
        .execute_batch(
            "INSERT INTO pr_links (pr, ticket, story, sprint) VALUES
                ('acme/harbor#1', 'KIT-1', 'KIT-10', 'none'),
                ('acme/harbor#2', 'KIT-2', 'KIT-20', '{\"name\":\"Sprint 22\"}')",
        )
        .unwrap();

    let conn = super::open_app_at(&folder.db()).unwrap();

    let rows: Vec<(String, String, String)> = conn
        .rx()
        .query_map(
            "SELECT pr, story, sprint FROM pr_links ORDER BY pr",
            [],
            |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
        )
        .unwrap();
    assert_eq!(
        rows,
        vec![
            ("acme/harbor#1".into(), "KIT-10".into(), String::new()),
            (
                "acme/harbor#2".into(),
                "KIT-20".into(),
                "{\"name\":\"Sprint 22\"}".into(),
            ),
        ]
    );
}

#[test]
fn twenty_reads_in_one_read_scope_take_the_read_lock_once() {
    let folder = Folder::new("one-lock");
    let db = open(&folder.db()).unwrap();
    let before = db.read_locks();

    db.read(|rx| {
        let keep = Keep::on(rx);
        (0..20).try_for_each(|n| keep.serve_get(&format!("name-{n}")).map(drop))
    })
    .unwrap();

    assert_eq!(db.read_locks() - before, 1);
}

#[test]
fn a_read_scope_sees_one_snapshot_while_another_connection_writes() {
    let folder = Folder::new("snapshot");
    let reader = open(&folder.db()).unwrap();
    let writer = open(&folder.db()).unwrap();
    Keep::on(&writer).serve_put("colour", "red").unwrap();

    let seen = reader
        .read(|rx| -> Result<_, Failure> {
            let keep = Keep::on(rx);
            let first = keep.serve_get("colour")?;
            Keep::on(&writer).serve_put("colour", "blue")?;
            Ok((first, keep.serve_get("colour")?))
        })
        .unwrap();
    let next = reader.read(|rx| Keep::on(rx).serve_get("colour")).unwrap();

    assert_eq!(seen, (Some("red".into()), Some("red".into())));
    assert_eq!(next, Some("blue".into()));
}

#[test]
fn a_read_inside_a_read_runs_plain_under_the_one_lock() {
    let folder = Folder::new("nested");
    let db = open(&folder.db()).unwrap();
    let before = db.read_locks();

    let inner = db.read(|outer| {
        Keep::on(outer).serve_get("outer")?;
        db.read(|rx| Keep::on(rx).serve_get("inner"))
    });

    assert!(inner.is_ok(), "{inner:?}");
    assert_eq!(db.read_locks() - before, 1);
}

#[test]
fn a_failed_read_scope_leaves_no_transaction_open() {
    let folder = Folder::new("failed-scope");
    let db = open(&folder.db()).unwrap();

    let failed: Result<(), SqlError> =
        db.read(|rx| rx.query_row("SELECT colour FROM nowhere", [], |_| Ok(())));
    let wrote = Keep::on(&db).serve_put("colour", "green");

    assert!(failed.is_err());
    assert!(wrote.is_ok(), "{wrote:?}");
}

#[test]
fn a_read_step_takes_one_lock_before_and_after_a_write_and_joins_nested_reads() {
    let folder = Folder::new("read-step");
    let db = open(&folder.db()).unwrap();
    let before = db.read_locks();

    db.read_step(|| {
        let keep = Keep::on(&db);
        for n in 0..20 {
            keep.serve_get(&format!("before-{n}")).unwrap();
        }
        db.read(|rx| Keep::on(rx).serve_get("nested")).unwrap();
        let write_in_read: Result<(), SqlError> = db.read(|_| db.write(|_| Ok(())));
        assert!(write_in_read.is_err());
        keep.serve_put("mid", "written").unwrap();
        for n in 0..20 {
            keep.serve_get(&format!("after-{n}")).unwrap();
        }
        db.read(|rx| Keep::on(rx).serve_get("nested-after"))
            .unwrap();
    });

    assert_eq!(db.read_locks() - before, 3);
    assert!(db.raw().is_autocommit());
}

#[test]
fn a_read_step_that_errors_or_panics_leaves_autocommit() {
    let folder = Folder::new("read-step-err-panic");
    let db = open(&folder.db()).unwrap();

    let failed: Result<(), SqlError> = db.read_step(|| {
        let _ = Keep::on(&db).serve_get("one");
        db.rx()
            .query_row("SELECT colour FROM nowhere", [], |_| Ok(()))
    });
    assert!(failed.is_err());
    assert!(db.raw().is_autocommit());
    Keep::on(&db).serve_put("after-err", "ok").unwrap();

    let panicked = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        db.read_step(|| {
            let _ = Keep::on(&db).serve_get("two");
            panic!("step failed");
        });
    }));
    assert!(panicked.is_err());
    assert!(db.raw().is_autocommit());
    Keep::on(&db).serve_put("after-panic", "ok").unwrap();
}

#[test]
fn a_step_of_a_check_that_errors_or_panics_leaves_no_table_loaded_and_no_step_open() {
    let mut db = open(std::path::Path::new(":memory:")).unwrap();
    let load = |db: &Db| {
        Keep::on(db).serve_get("one").unwrap();
        assert!(db.shelf.borrow().has("serve:one"));
    };

    let failed: Result<(), SqlError> = Db::read_step_in(
        &mut db,
        |db| db,
        |db| {
            load(db);
            db.rx()
                .query_row("SELECT colour FROM nowhere", [], |_| Ok(()))
        },
    );
    assert!(failed.is_err());
    assert!(!db.shelf.borrow().has("serve:one"));
    assert!(db.is_idle());

    let panicked = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        Db::read_step_in(
            &mut db,
            |db| db,
            |db| {
                load(db);
                panic!("step failed");
            },
        );
    }));
    assert!(panicked.is_err());
    assert!(!db.shelf.borrow().has("serve:one"));
    assert!(db.is_idle());

    Keep::on(&db).serve_get("one").unwrap();
    assert!(!db.shelf.borrow().has("serve:one"));
}

fn count_select_prepares(db: &mut Db) -> std::sync::Arc<std::sync::atomic::AtomicUsize> {
    use rusqlite::hooks::{AuthAction, AuthContext, Authorization};
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::Arc;

    let count = Arc::new(AtomicUsize::new(0));
    let seen = Arc::clone(&count);
    db.raw_mut()
        .authorizer(Some(move |ctx: AuthContext<'_>| {
            if matches!(ctx.action, AuthAction::Select) {
                seen.fetch_add(1, Ordering::Relaxed);
            }
            Authorization::Allow
        }))
        .unwrap();
    count
}

#[test]
fn single_row_reads_prepare_each_sql_once() {
    use std::path::Path;
    use std::sync::atomic::Ordering;

    let mut db = open(Path::new(":memory:")).unwrap();
    let prepares = count_select_prepares(&mut db);
    let rx = db.rx();

    for _ in 0..5 {
        let _: i64 = rx
            .query_row("SELECT COUNT(*) FROM memory", [], |row| row.get(0))
            .unwrap();
    }
    assert_eq!(prepares.load(Ordering::Relaxed), 1);

    for _ in 0..5 {
        let _: Option<String> = rx
            .query_opt("SELECT value FROM memory WHERE key = ?1", ["k"], |row| {
                row.get(0)
            })
            .unwrap();
    }
    assert_eq!(prepares.load(Ordering::Relaxed), 2);

    db.write::<_, SqlError>(|tx| {
        for _ in 0..5 {
            let _: i64 = tx.query_row("SELECT COUNT(*) FROM names", [], |row| row.get(0))?;
        }
        for _ in 0..5 {
            let _: Option<String> =
                tx.query_opt("SELECT name FROM names WHERE login = ?1", ["u"], |row| {
                    row.get(0)
                })?;
        }
        Ok(())
    })
    .unwrap();
    assert_eq!(prepares.load(Ordering::Relaxed), 4);
}

#[test]
fn prepared_statement_cache_holds_more_than_twenty_distinct_queries_across_rounds() {
    use std::path::Path;
    use std::sync::atomic::Ordering;

    let mut db = open(Path::new(":memory:")).unwrap();
    let prepares = count_select_prepares(&mut db);
    let rx = db.rx();
    let queries: Vec<String> = (0..32)
        .map(|i| format!("SELECT COUNT(*) FROM memory WHERE key = ?1 AND {i} = {i}"))
        .collect();

    for sql in &queries {
        let _: i64 = rx.query_row(sql, ["k"], |row| row.get(0)).unwrap();
    }
    assert_eq!(prepares.load(Ordering::Relaxed), 32);

    for sql in &queries {
        let _: i64 = rx.query_row(sql, ["k"], |row| row.get(0)).unwrap();
    }
    assert_eq!(prepares.load(Ordering::Relaxed), 32);
}

#[test]
fn write_step_in_holds_one_write_lock_and_rolls_back_on_error() {
    let folder = Folder::new("write-step-in");
    let mut db = open(&folder.db()).unwrap();
    let before = db.read_locks();
    let done: Result<(), SqlError> = Db::write_step_in(
        &mut db,
        |db| db,
        |db| {
            db.write::<_, SqlError>(|tx| {
                tx.exec(
                    "INSERT INTO serve (name, value) VALUES (?1, ?2)",
                    ["k1", "v1"],
                )?;
                Ok(())
            })?;
            db.write::<_, SqlError>(|tx| {
                tx.exec(
                    "INSERT INTO serve (name, value) VALUES (?1, ?2)",
                    ["k2", "v2"],
                )?;
                Ok(())
            })?;
            Ok(())
        },
    );
    done.unwrap();
    assert_eq!(db.read_locks() - before, 1);

    let failed: Result<(), SqlError> = Db::write_step_in(
        &mut db,
        |db| db,
        |db| {
            db.write::<_, SqlError>(|tx| {
                tx.exec(
                    "INSERT INTO serve (name, value) VALUES (?1, ?2)",
                    ["k3", "v3"],
                )?;
                Ok(())
            })?;
            Err(SqlError::InvalidQuery)
        },
    );
    assert!(failed.is_err());
    let kept: Option<String> = db
        .rx()
        .query_opt("SELECT value FROM serve WHERE name = 'k3'", [], |row| {
            row.get(0)
        })
        .unwrap();
    assert!(kept.is_none());
}

#[test]
fn write_step_in_blocks_a_second_connection_until_commit() {
    use std::sync::{Arc, Barrier};

    let folder = Folder::new("write-step-race");
    let db_path = folder.db();
    let mut first = open(&db_path).unwrap();
    let entered = Arc::new(Barrier::new(2));
    let entered_other = Arc::clone(&entered);
    let path_other = db_path.clone();

    let writer = std::thread::spawn(move || {
        let second = open(&path_other).unwrap();
        entered_other.wait();
        second
            .write::<_, SqlError>(|tx| {
                let seen: Option<String> =
                    tx.query_opt("SELECT value FROM serve WHERE name = 'race'", [], |row| {
                        row.get(0)
                    })?;
                tx.exec(
                    "INSERT INTO serve (name, value) VALUES ('race', 'second')
                     ON CONFLICT (name) DO UPDATE SET value = excluded.value",
                    [],
                )?;
                Ok(seen)
            })
            .unwrap()
    });

    Db::write_step_in(
        &mut first,
        |db| db,
        |db| -> Result<(), SqlError> {
            entered.wait();
            db.write::<_, SqlError>(|tx| {
                tx.exec(
                    "INSERT INTO serve (name, value) VALUES ('race', 'first')
                     ON CONFLICT (name) DO UPDATE SET value = excluded.value",
                    [],
                )?;
                Ok(())
            })?;
            Ok(())
        },
    )
    .unwrap();

    let seen_by_second = writer.join().unwrap();
    assert_eq!(seen_by_second.as_deref(), Some("first"));
    let final_val: String = first
        .rx()
        .query_row("SELECT value FROM serve WHERE name = 'race'", [], |row| {
            row.get(0)
        })
        .unwrap();
    assert_eq!(final_val, "second");
}

#[test]
fn query_map_prepares_each_sql_once() {
    use std::path::Path;
    use std::sync::atomic::Ordering;

    let mut db = open(Path::new(":memory:")).unwrap();
    let prepares = count_select_prepares(&mut db);
    let rx = db.rx();

    for _ in 0..3 {
        let _: Vec<String> = rx
            .query_map("SELECT key FROM memory", [], |row| row.get(0))
            .unwrap();
    }
    assert_eq!(prepares.load(Ordering::Relaxed), 1);
}

#[test]
fn repeated_open_on_existing_directory_tightens_once_and_does_not_reharden() {
    let folder = Folder::new("no-reharden");
    let state = folder.0.join("state");
    let db_path = state.join("pr-watch.db");

    let before = super::DIR_HARDENINGS.with(std::cell::Cell::get);
    drop(open(&db_path).unwrap());
    let after_first = super::DIR_HARDENINGS.with(std::cell::Cell::get);
    drop(open(&db_path).unwrap());
    drop(open(&db_path).unwrap());
    let after_repeats = super::DIR_HARDENINGS.with(std::cell::Cell::get);

    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        assert_eq!(
            std::fs::metadata(&state).unwrap().permissions().mode() & 0o777,
            0o700
        );
        assert_eq!(after_first - before, 0);
    }
    #[cfg(windows)]
    assert_eq!(after_first - before, 1);
    assert_eq!(after_repeats, after_first);

    let pre_existing_dir = folder.0.join("pre-existing");
    prw_types::safefile::SafeFile::write(&pre_existing_dir.join("ui.json"), b"{}").unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&pre_existing_dir, std::fs::Permissions::from_mode(0o755))
            .unwrap();
    }
    let pre_existing_db = pre_existing_dir.join("pr-watch.db");
    let before_existing = super::DIR_HARDENINGS.with(std::cell::Cell::get);
    drop(open(&pre_existing_db).unwrap());
    let after_existing = super::DIR_HARDENINGS.with(std::cell::Cell::get);
    drop(open(&pre_existing_db).unwrap());
    let after_existing_repeat = super::DIR_HARDENINGS.with(std::cell::Cell::get);

    assert_eq!(after_existing - before_existing, 1);
    assert_eq!(after_existing_repeat, after_existing);
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        assert_eq!(
            std::fs::metadata(&pre_existing_dir)
                .unwrap()
                .permissions()
                .mode()
                & 0o777,
            0o700
        );
    }
}

#[test]
fn the_app_s_open_drops_the_slack_tables_at_schema_31() {
    let folder = Folder::new("drop-slack-31");
    make_older(&folder, 30);
    rusqlite::Connection::open(folder.db())
        .unwrap()
        .execute_batch(
            "INSERT INTO slack_messages (channel, ts, thread, user, text, replies, link, mention, unread, at)
             VALUES ('C1', '1.0', '', 'U1', 'hi', 0, '', 1, 1, 1);
             INSERT INTO slack_cursors (channel, name, kind, ts, read_at)
             VALUES ('C1', 'eng', 'public', '1.0', 1);
             INSERT INTO slack_links (kind, target, channel, ts, thread)
             VALUES ('pr', 'acme/orders#1', 'C1', '1.0', '');",
        )
        .unwrap();

    let conn = super::open_app_at(&folder.db()).unwrap();

    assert_eq!(setting(&conn, "user_version"), 31);
    let remaining: i64 = conn
        .rx()
        .query_row(
            "SELECT count(*) FROM sqlite_master WHERE name LIKE 'slack_%'",
            [],
            |row| row.get(0),
        )
        .unwrap();
    assert_eq!(remaining, 0);
}
