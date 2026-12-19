use std::cell::RefCell;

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

#[derive(Debug, PartialEq)]
enum TestAction {
    Run(String),
}

#[derive(Debug, PartialEq)]
struct Saw {
    state: Option<Say>,
    json_note: Option<String>,
    text_note: Option<String>,
    tag: String,
}

struct Seeing {
    saw: RefCell<Vec<Saw>>,
}

impl Act<TestAction> for Seeing {
    fn act(&self, conn: &mut Db, action: &TestAction) -> Vec<String> {
        let TestAction::Run(tag) = action;
        let state = crate::door::Kept::read(conn, Say::TABLE, KEY)
            .unwrap()
            .and_then(|kept| Say::parse(&kept.state));
        let json_note = Keep::on(conn).note_get("json-note", KEY).unwrap();
        let text_note = Keep::on(conn).note_get("text-note", KEY).unwrap();
        self.saw.borrow_mut().push(Saw {
            state,
            json_note,
            text_note,
            tag: tag.clone(),
        });
        vec![tag.clone()]
    }
}

fn db() -> (Db, Registry) {
    let conn = store::open(std::path::Path::new(":memory:")).unwrap();
    let mut reg = Registry::default();
    reg.add(table_of::<Say>());
    (conn, reg)
}

fn decision(event: &'static str, read: i64) -> Decision<TestAction> {
    Decision {
        changes: vec![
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
        ],
        actions: vec![TestAction::Run("acted".into())],
    }
}

#[test]
fn changes_commit_before_actions_and_note_text_avoids_json_quotes() {
    let (mut conn, reg) = db();
    let seeing = Seeing {
        saw: RefCell::new(Vec::new()),
    };
    let lines = Shell { reg: &reg, now: 10 }
        .run(&mut conn, &decision("write", 0), &seeing)
        .unwrap();
    assert_eq!(lines, vec!["acted".to_string()]);
    assert_eq!(
        seeing.saw.into_inner(),
        vec![Saw {
            state: Some(Say::Written),
            json_note: Some("{\"at\":1}".into()),
            text_note: Some("plain text".into()),
            tag: "acted".into(),
        }]
    );
}

#[test]
fn a_stale_read_rolls_back_all_changes_and_runs_zero_actions() {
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
    let seeing = Seeing {
        saw: RefCell::new(Vec::new()),
    };
    let err = Shell { reg: &reg, now: 10 }
        .run(&mut conn, &decision("due", 0), &seeing)
        .unwrap_err();
    assert_eq!(err, ShellError::Stale);
    assert_eq!(seeing.saw.into_inner(), Vec::new());
    assert_eq!(Keep::on(&conn).note_get("json-note", KEY).unwrap(), None);
    assert_eq!(Keep::on(&conn).note_get("text-note", KEY).unwrap(), None);
}

#[test]
fn running_the_same_move_twice_skips_actions_on_second_run() {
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
    let seeing = Seeing {
        saw: RefCell::new(Vec::new()),
    };
    let lines = Shell { reg: &reg, now: 10 }
        .run(&mut conn, &decision("write", 1), &seeing)
        .unwrap();
    assert_eq!(lines, Vec::<String>::new());
    assert_eq!(seeing.saw.into_inner(), Vec::new());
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
    let make_decision = |read| Decision::<TestAction> {
        changes: vec![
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
        ],
        actions: Vec::new(),
    };
    let err = Shell { reg: &reg, now: 10 }
        .apply_changes(&mut conn, &make_decision(0).changes)
        .unwrap_err();
    assert_eq!(err, ShellError::Stale);
    assert_eq!(Keep::on(&conn).items_of("o#1").unwrap(), Vec::new());
    assert!(Keep::on(&conn).staged("o#1").unwrap().is_none());

    Shell { reg: &reg, now: 10 }
        .apply_changes(&mut conn, &make_decision(1).changes)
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
    let decision: Decision<TestAction> = Decision {
        changes: vec![Change::MoveSession(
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
        )],
        actions: Vec::new(),
    };
    let seeing = Seeing {
        saw: RefCell::new(Vec::new()),
    };
    Shell { reg: &reg, now: 10 }
        .run(&mut conn, &decision, &seeing)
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
fn multiple_moves_in_one_decision_all_commit_before_actions() {
    let (mut conn, reg) = db();
    let other_key = "o#1/t2";
    let decision: Decision<TestAction> = Decision {
        changes: vec![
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
        ],
        actions: vec![TestAction::Run("multi".into())],
    };
    let seeing = Seeing {
        saw: RefCell::new(Vec::new()),
    };
    let lines = Shell { reg: &reg, now: 10 }
        .run(&mut conn, &decision, &seeing)
        .unwrap();
    assert_eq!(lines, vec!["multi".to_string()]);
    assert_eq!(
        seeing.saw.into_inner(),
        vec![Saw {
            state: Some(Say::Due),
            json_note: None,
            text_note: None,
            tag: "multi".into(),
        }]
    );
    let other_state = crate::door::Kept::read(&conn, Say::TABLE, other_key)
        .unwrap()
        .and_then(|kept| Say::parse(&kept.state));
    assert_eq!(other_state, Some(Say::Written));
}
