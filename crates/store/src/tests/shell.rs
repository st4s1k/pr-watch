use prw_core::state::{table_of, State};
use prw_core::table::Who;
use serde_json::json;

use super::*;
use crate::decision::Move;
use crate::door::Call;
use crate::keep::Keep;
use crate::say::Say;
use crate::store;

const KEY: &str = "o#1/t1";

fn db() -> (Db, Registry) {
    let conn = store::open(std::path::Path::new(":memory:")).unwrap();
    let mut reg = Registry::default();
    reg.add(table_of::<Say>());
    (conn, reg)
}

fn state(conn: &Db, key: &str) -> Option<Say> {
    crate::door::Kept::read(conn, Say::TABLE, key)
        .unwrap()
        .and_then(|kept| Say::parse(&kept.state))
}

fn changes(event: &'static str, read: i64) -> Vec<Change> {
    vec![
        Change::Note {
            kind: "json-note",
            key: KEY.into(),
            value: json!({"at": 1}),
        },
        Change::NoteText {
            kind: "text-note",
            key: KEY.into(),
            value: "plain text".into(),
        },
        Change::Move(Move {
            tbl: Say::TABLE,
            key: KEY.into(),
            event,
            by: Who::App,
            why: "test move".into(),
            job_kind: None,
            read,
        }),
    ]
}

#[test]
fn changes_commit_together_and_note_text_avoids_json_quotes() {
    let (mut conn, reg) = db();
    let moved = Shell { reg: &reg, now: 10 }
        .commit(&mut conn, &changes("write", 0))
        .unwrap();
    assert!(moved);
    assert_eq!(state(&conn, KEY), Some(Say::Written));
    assert_eq!(
        Keep::on(&conn).note_get("json-note", KEY).unwrap(),
        Some("{\"at\":1}".into())
    );
    assert_eq!(
        Keep::on(&conn).note_get("text-note", KEY).unwrap(),
        Some("plain text".into())
    );
}

#[test]
fn a_stale_read_rolls_back_all_changes() {
    let (mut conn, reg) = db();
    Call {
        tbl: Say::TABLE,
        key: KEY,
        event: "write",
        by: "app",
        version: None,
        why: None,
        job_kind: None,
    }
    .send(&mut conn, &reg, 5)
    .unwrap();
    let err = Shell { reg: &reg, now: 10 }
        .commit(&mut conn, &changes("due", 0))
        .unwrap_err();
    assert_eq!(err, ShellError::Stale);
    assert_eq!(Keep::on(&conn).note_get("json-note", KEY).unwrap(), None);
    assert_eq!(Keep::on(&conn).note_get("text-note", KEY).unwrap(), None);
}

#[test]
fn committing_the_same_move_twice_says_nothing_moved_the_second_time() {
    let (mut conn, reg) = db();
    Call {
        tbl: Say::TABLE,
        key: KEY,
        event: "write",
        by: "app",
        version: None,
        why: None,
        job_kind: None,
    }
    .send(&mut conn, &reg, 5)
    .unwrap();
    let moved = Shell { reg: &reg, now: 10 }
        .commit(&mut conn, &changes("write", 1))
        .unwrap();
    assert!(!moved);
    assert_eq!(state(&conn, KEY), Some(Say::Written));
}

#[test]
fn put_item_and_put_staged_roll_back_on_stale_and_commit_atomically() {
    let (mut conn, reg) = db();
    Call {
        tbl: Say::TABLE,
        key: KEY,
        event: "write",
        by: "app",
        version: None,
        why: None,
        job_kind: None,
    }
    .send(&mut conn, &reg, 5)
    .unwrap();
    let staged = crate::keep::Staged {
        folder: "orders".into(),
        head: "aaaa111".parse().ok(),
        read: "aaaa111".parse().ok(),
    };
    let make_changes = |read| {
        vec![
            Change::PutItem {
                pr: "o#1".into(),
                item: "h1".into(),
                kind: "change",
            },
            Change::PutStaged {
                key: "o#1".into(),
                staged: staged.clone(),
            },
            Change::Move(Move {
                tbl: Say::TABLE,
                key: KEY.into(),
                event: "due",
                by: Who::App,
                why: "test move".into(),
                job_kind: None,
                read,
            }),
        ]
    };
    let err = Shell { reg: &reg, now: 10 }
        .apply_changes(&mut conn, &make_changes(0))
        .unwrap_err();
    assert_eq!(err, ShellError::Stale);
    assert_eq!(Keep::on(&conn).items_of("o#1").unwrap(), Vec::new());
    assert!(Keep::on(&conn).staged("o#1").unwrap().is_none());

    Shell { reg: &reg, now: 10 }
        .apply_changes(&mut conn, &make_changes(1))
        .unwrap();
    assert_eq!(
        Keep::on(&conn).items_of("o#1").unwrap(),
        vec![("h1".into(), "change".into())]
    );
    assert_eq!(Keep::on(&conn).staged("o#1").unwrap(), Some(staged));
}

#[test]
fn move_session_records_dynamic_session_sender() {
    let (mut conn, reg) = db();
    let changes = vec![Change::MoveSession(
        Move {
            tbl: Say::TABLE,
            key: KEY.into(),
            event: "write",
            by: Who::ANY_SESSION,
            why: "session wrote".into(),
            job_kind: None,
            read: 0,
        },
        "fix-orders-1".into(),
    )];
    Shell { reg: &reg, now: 10 }
        .commit(&mut conn, &changes)
        .unwrap();
    let by: String = conn
        .rx()
        .query_row("SELECT \"by\" FROM moves WHERE key = ?1", [KEY], |row| {
            row.get(0)
        })
        .unwrap();
    assert_eq!(by, "session:fix-orders-1");
}

#[test]
fn multiple_moves_in_one_commit_all_land() {
    let (mut conn, reg) = db();
    let other_key = "o#1/t2";
    let changes = vec![
        Change::Move(Move {
            tbl: Say::TABLE,
            key: KEY.into(),
            event: "write",
            by: Who::App,
            why: "first move".into(),
            job_kind: None,
            read: 0,
        }),
        Change::Move(Move {
            tbl: Say::TABLE,
            key: KEY.into(),
            event: "due",
            by: Who::App,
            why: "second move same key".into(),
            job_kind: None,
            read: 1,
        }),
        Change::Move(Move {
            tbl: Say::TABLE,
            key: other_key.into(),
            event: "write",
            by: Who::App,
            why: "third move distinct key".into(),
            job_kind: None,
            read: 0,
        }),
    ];
    let moved = Shell { reg: &reg, now: 10 }
        .commit(&mut conn, &changes)
        .unwrap();
    assert!(moved);
    assert_eq!(state(&conn, KEY), Some(Say::Due));
    assert_eq!(state(&conn, other_key), Some(Say::Written));
}
