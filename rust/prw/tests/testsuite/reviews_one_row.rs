//! A PR has one row: rows under a repo's old long name (`acme/orders#202`) end at the next check, so one PR is never
//! reviewed twice. `prw` runs as a program with the fake gh and the fake claude.
use crate::common;

use common::reviewsworld::{check, github, CONFIG, T1, T1_10, T1_5};
use common::World;
use rusqlite::Connection;

const OLD: &str = "acme/orders#202";
const SHORT: &str = "orders#202";

fn db(w: &World) -> Connection {
    Connection::open(w.s.state().join("pr-watch.db")).unwrap()
}

/// The old name's row: a copy of the short one's state and picture, its queued pass, a mark.
fn seed_old_row(w: &World) {
    let db = db(w);
    db.execute("INSERT INTO states (tbl, key, state, version, since, \"by\", why, owner_job) SELECT tbl, ?2, state, version, since, \"by\", why, owner_job FROM states WHERE tbl = 'pr' AND key = ?1", [SHORT, OLD]).unwrap();
    db.execute("INSERT INTO pictures SELECT tbl, ?2, at, facts FROM pictures WHERE tbl = 'pr' AND key = ?1", [SHORT, OLD]).unwrap();
    db.execute("INSERT INTO states (tbl, key, state, version, since, \"by\", why, owner_job) SELECT tbl, ?2, state, version, since, \"by\", why, owner_job FROM states WHERE tbl = 'pass' AND key = ?1", [SHORT, OLD]).unwrap();
    db.execute("INSERT INTO serve SELECT 'note:queue:' || ?2, value FROM serve WHERE name = 'note:queue:' || ?1", [SHORT, OLD]).unwrap();
    db.execute("INSERT INTO switches VALUES (?1, 'auto_push', 1)", [OLD])
        .unwrap();
}

fn count(w: &World, sql: &str) -> i64 {
    db(w).query_row(sql, [], |row| row.get(0)).unwrap()
}

fn rows_named(w: &World, key: &str) -> i64 {
    count(
        w,
        &format!("SELECT COUNT(*) FROM states WHERE key = '{key}'"),
    )
}

fn queued(w: &World) -> Vec<String> {
    let db = db(w);
    let mut ask = db
        .prepare("SELECT key FROM states WHERE tbl = 'pass' AND state = 'queued' ORDER BY key")
        .unwrap();
    ask.query_map([], |row| row.get(0))
        .unwrap()
        .map(Result::unwrap)
        .collect()
}

#[test]
fn a_row_under_the_old_long_name_ends_and_the_pass_is_queued_once() {
    let w = World::new(CONFIG);
    github(&w);
    check(&w, T1);
    assert_eq!(queued(&w), ["orders#202", "orders#204"]);
    seed_old_row(&w);
    assert_eq!(rows_named(&w, OLD), 2);

    check(&w, T1_5);
    assert_eq!(rows_named(&w, OLD), 0, "the old pr and pass rows end");
    assert_eq!(rows_named(&w, SHORT), 2);
    assert_eq!(queued(&w), ["orders#202", "orders#204"]);
    assert_eq!(
        count(
            &w,
            "SELECT COUNT(*) FROM serve WHERE name LIKE 'note:%acme/orders#%'"
        ),
        0
    );
    // its mark went to the short row, which had none
    assert_eq!(
        count(
            &w,
            "SELECT COUNT(*) FROM switches WHERE key = 'orders#202' AND name = 'auto_push'"
        ),
        1
    );

    let before = count(&w, "SELECT COUNT(*) FROM moves");
    check(&w, T1_10);
    assert_eq!(queued(&w), ["orders#202", "orders#204"]);
    assert_eq!(rows_named(&w, OLD), 0);
    assert_eq!(
        count(&w, "SELECT COUNT(*) FROM switches WHERE key LIKE 'acme/%'"),
        0
    );
    let _ = before;
}

#[test]
fn only_the_old_row_exists_and_it_moves_to_the_short_name() {
    let w = World::new(CONFIG);
    github(&w);
    check(&w, T1);
    seed_old_row(&w);
    let db1 = db(&w);
    for table in ["states", "pictures"] {
        db1.execute(&format!("DELETE FROM {table} WHERE key = ?1"), [SHORT])
            .unwrap();
    }
    db1.execute("DELETE FROM switches WHERE key = ?1", [SHORT])
        .unwrap();
    drop(db1);

    check(&w, T1_5);
    assert_eq!(rows_named(&w, OLD), 0);
    assert_eq!(
        count(
            &w,
            "SELECT COUNT(*) FROM states WHERE tbl = 'pr' AND key = 'orders#202'"
        ),
        1
    );
    assert_eq!(queued(&w), ["orders#202", "orders#204"]);
    assert_eq!(
        count(
            &w,
            "SELECT COUNT(*) FROM switches WHERE key = 'orders#202' AND name = 'auto_push'"
        ),
        1
    );
}
