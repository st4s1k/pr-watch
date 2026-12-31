use std::sync::Arc;

use super::*;
use prw_core::session::Kind;
use prw_core::table::Who;
use prw_sessions::record::Record;
use prw_store::door::ParkedLine;
use prw_store::registry::Registry;
use prw_store::store::{self, params};

use crate::event::StepEvent;
use crate::flow::TABLE;
use crate::read::Read;
use crate::runparts::damage_session;

const KEY: &str = "PRJ-1";

struct Said {
    line: Value,
    takes_stop: bool,
}

impl Said {
    fn parked_at(step: Step) -> Said {
        let id = step.def().id;
        let path = prw_types::fresh_dir(&format!("prw-say-parked-{id}"));
        let state_dir = StateDir::new(path.clone());
        let mut conn = store::open(&state_dir.db()).unwrap();
        conn.write(|tx| {
            tx.exec(
                "INSERT INTO states (tbl, key, state, version, since, \"by\", why) VALUES (?1, ?2, ?3, 1, 1, 'app', '')",
                params![TABLE, KEY, id],
            )
        })
        .unwrap();
        ParkedLine {
            tbl: TABLE,
            key: KEY,
            line: "the watch looked at it",
        }
        .park(&mut conn)
        .unwrap();
        let mut reg = Registry::default();
        reg.add(crate::step::table());
        let line = OwnerLine {
            state_dir: &state_dir,
            key: KEY,
            plan: &Plan::of(&state_dir, KEY),
            prs: &TicketPrs::default(),
        }
        .of(&conn, None, None);
        let takes_stop = Ticket::of(&conn, KEY).takes(&reg, StepEvent::Stop, Who::You);
        drop(conn);
        let _ = std::fs::remove_dir_all(path);
        Said { line, takes_stop }
    }

    fn words(&self) -> &str {
        self.line["say"].as_str().unwrap()
    }
}

#[test]
fn a_parked_step_names_stop_exactly_when_it_takes_one_from_you() {
    for &step in Step::ALL {
        let said = Said::parked_at(step);
        assert_eq!(
            said.words().contains("Stop"),
            said.takes_stop,
            "{step:?}: {}",
            said.words()
        );
        if said.takes_stop {
            assert_eq!(
                said.words(),
                "parked: the watch looked at it. Resume tries again, or Stop clears it.",
                "{step:?}"
            );
        }
    }
}

#[test]
fn a_parked_step_without_a_reason_omits_the_colon() {
    let path = prw_types::fresh_dir("prw-say-parked-empty-why");
    let state_dir = StateDir::new(path.clone());
    let conn = store::open(&state_dir.db()).unwrap();
    conn.write(|tx| {
        tx.exec(
            "INSERT INTO states (tbl, key, state, version, since, \"by\", why, parked) VALUES (?1, ?2, ?3, 1, 1, 'app', '', 1)",
            params![TABLE, KEY, Step::Plan.def().id],
        )
    })
    .unwrap();
    let line = OwnerLine {
        state_dir: &state_dir,
        key: KEY,
        plan: &Plan::of(&state_dir, KEY),
        prs: &TicketPrs::default(),
    }
    .of(&conn, None, None);
    assert_eq!(
        line["say"],
        "parked. Resume tries again, or Stop clears it."
    );
    drop(conn);
    let _ = std::fs::remove_dir_all(path);
}

#[test]
fn parked_local_work_is_yours_to_do_by_hand_and_close_in_jira() {
    let said = Said::parked_at(Step::Local);
    assert_eq!(
        said.words(),
        "parked: the watch looked at it. Do the part by hand, then close PRJ-1 in Jira."
    );
    assert_eq!(said.line["owner"], YOU);
}

#[test]
fn a_parked_finishing_ticket_is_yours_to_finish_too() {
    assert_eq!(
        Said::parked_at(Step::Finishing).words(),
        "parked: the watch looked at it. Do the part by hand, then close PRJ-1 in Jira."
    );
}

#[test]
fn a_parked_step_no_session_works_on_says_what_its_step_waits_for() {
    assert_eq!(Said::parked_at(Step::Pr).words(), "it opens the PR.");
    assert_eq!(
        Said::parked_at(Step::Waits).words(),
        "it waits for a subtask to finish."
    );
}

#[test]
fn an_unreadable_ended_session_says_resume_starts_a_new_one() {
    let path = prw_types::fresh_dir("prw-say-unread-ended");
    let state_dir = StateDir::new(path.clone());
    let mut conn = store::open(&state_dir.db()).unwrap();
    conn.write(|tx| {
        tx.exec(
            "INSERT INTO states (tbl, key, state, version, since, \"by\", why) VALUES (?1, ?2, ?3, 1, 1, 'app', '')",
            params![TABLE, KEY, Step::Plan.def().id],
        )
    })
    .unwrap();
    Read::keep(
        &mut conn,
        Arc::new(
            json!({"rows": [{"key": KEY, "mine": true, "category": "indeterminate", "status": "In Progress", "components": []}]}),
        ),
    );
    let sid: prw_types::SessionId = "PRJ-1-orders-plan".parse().unwrap();
    let record = Record {
        kind: Kind::Plan,
        key: prw_sessions::SessionKey::parse(KEY),
        host: Some(sid.clone()),
        state: "ended".into(),
        began: 1,
        since: 1,
        ..Record::new(sid.clone())
    };
    Record::claim(&mut conn, &record, false).unwrap();
    Record::set_state(&mut conn, &sid, prw_sessions::Session::Ended).unwrap();

    let readable = OwnerLine {
        state_dir: &state_dir,
        key: KEY,
        plan: &Plan::of(&state_dir, KEY),
        prs: &TicketPrs::default(),
    }
    .of(&conn, None, None);
    assert_eq!(
        readable["say"],
        "its session ended. Resume goes on from its plan."
    );
    assert_eq!(readable["owner"], YOU);

    damage_session(&conn, sid.as_str());

    let unread = OwnerLine {
        state_dir: &state_dir,
        key: KEY,
        plan: &Plan::of(&state_dir, KEY),
        prs: &TicketPrs::default(),
    }
    .of(&conn, None, None);
    let say = unread["say"].as_str().unwrap();
    assert!(!say.contains("goes on from its plan"), "{say}");
    assert_eq!(say, "its session ended. Resume starts a new one.");
    assert_eq!(unread["owner"], YOU);

    drop(conn);
    let _ = std::fs::remove_dir_all(path);
}

#[test]
fn an_unblocked_ticket_says_you_and_names_the_cleared_blocker() {
    use crate::rules::unblock::{BlockerLink, Seen, UnblockRow, Unblocks};
    let conn = store::open(std::path::Path::new(":memory:")).unwrap();
    let rows = [UnblockRow {
        key: KEY,
        parent: None,
        done: false,
        held: true,
        links: vec![BlockerLink {
            key: "PRJ-9",
            cleared: true,
            pr_merged: false,
        }],
    }];
    crate::unblocking::Unblocking::keep(
        &conn,
        &Unblocks { rows: &rows }.step(&Seen::default()).seen,
    );
    let row =
        json!({"key": KEY, "mine": true, "category": "new", "status": "Blocked", "flagged": true});
    let state_dir = StateDir::new("/nowhere");
    let line = OwnerLine {
        state_dir: &state_dir,
        key: KEY,
        plan: &Plan::of(&state_dir, KEY),
        prs: &TicketPrs::default(),
    }
    .of(&conn, Some(&row), None);
    assert_eq!(line["tone"], "you");
    assert!(line["say"].as_str().unwrap().contains("PRJ-9"));
    let quiet = json!({"key": KEY, "mine": true, "category": "new", "status": "To Do"});
    let line = OwnerLine {
        state_dir: &state_dir,
        key: KEY,
        plan: &Plan::of(&state_dir, KEY),
        prs: &TicketPrs::default(),
    }
    .of(&conn, Some(&quiet), None);
    assert!(!line["say"].as_str().unwrap_or("").contains("unblocked"));
}
