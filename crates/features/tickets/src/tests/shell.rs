use std::cell::RefCell;

use prw_core::state::State;
use prw_core::table::Who;
use prw_store::door::Call;
use serde_json::json;

use super::*;
use crate::decision::{Change, Move};
use crate::newcomment::NewComment;
use crate::rules::owedword::OwedWord;

const KEY: &str = "PRJ-2";

struct Seeing {
    saw: RefCell<Vec<(Option<NewComment>, Option<serde_json::Value>)>>,
}

impl Act for Seeing {
    fn act(&self, conn: &mut Db, _: &Action) -> Vec<String> {
        self.saw.borrow_mut().push((
            NewComment::of(conn, KEY).state(),
            NewComment::note(conn, "shell-test", KEY),
        ));
        vec!["acted".into()]
    }
}

fn db() -> (Db, Registry) {
    let conn = prw_store::store::open(std::path::Path::new(":memory:")).unwrap();
    let mut reg = Registry::default();
    crate::step::register(&mut reg);
    (conn, reg)
}

fn decision(event: &'static str, read: i64) -> Decision {
    Decision {
        changes: vec![
            Change::Note {
                kind: "shell-test",
                key: KEY.into(),
                value: json!({"at": 1}),
            },
            Change::Move(Move {
                tbl: NewComment::TABLE,
                key: KEY.into(),
                event,
                by: Who::Check,
                why: "a comment on its ticket".into(),
                job_kind: None,
                read,
            }),
        ],
        actions: vec![
            Action::Say("said".into()),
            Action::TellOwed(OwedWord::Finish),
        ],
    }
}

#[test]
fn the_changes_commit_before_the_first_action_runs() {
    let (mut conn, reg) = db();
    let seeing = Seeing {
        saw: RefCell::new(Vec::new()),
    };
    let lines = Shell { reg: &reg, now: 10 }
        .run(&mut conn, &decision("comment", 0), &seeing)
        .unwrap();
    assert_eq!(lines, vec!["said".to_string(), "acted".to_string()]);
    assert_eq!(
        seeing.saw.into_inner(),
        vec![(Some(NewComment::New), Some(json!({"at": 1})))]
    );
}

#[test]
fn a_moved_version_commits_nothing_and_runs_no_action() {
    let (mut conn, reg) = db();
    Call {
        tbl: NewComment::TABLE,
        key: KEY,
        event: "comment",
        by: "check",
        version: None,
        why: None,
        job_kind: None,
    }
    .send(&mut conn, &reg, 5)
    .unwrap();
    let seeing = Seeing {
        saw: RefCell::new(Vec::new()),
    };
    let ran = Shell { reg: &reg, now: 10 }.run(&mut conn, &decision("answer", 0), &seeing);
    assert!(matches!(ran, Err(Error::Stale)), "{ran:?}");
    assert_eq!(seeing.saw.into_inner(), Vec::new());
    assert_eq!(NewComment::of(&conn, KEY).state(), Some(NewComment::New));
    assert_eq!(NewComment::note(&conn, "shell-test", KEY), None);
}
