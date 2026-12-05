use std::path::PathBuf;

use mockall::predicate::{eq, function};
use prw_core::door::Call;
use prw_core::keep;
use prw_core::programs::MockPrograms;
use prw_core::sessions::MockSessions;
use prw_core::state::table_of;
use prw_core::store;
use prw_pr::engine::PR;
use prw_pr::picture::Picture;
use serde_json::json;

use super::*;
use crate::flow::{Flow, TABLE};

const KEY: &str = "PRJ-2";
const SESSION: &str = "PRJ-2-orders-build";
const T0: i64 = 1_762_074_000;

fn setup(name: &str, finish_in_jira: bool) -> (PathBuf, StateDir, Connection, Registry) {
    let path = std::env::temp_dir().join(format!("prw-ticketrun-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&path);
    std::fs::create_dir_all(&path).unwrap();
    let dir = StateDir::new(&path);
    std::fs::write(
        dir.config(),
        json!({
            "me": "me",
            "repos": [{"repo": "acme/orders", "name": "orders"}],
            "tickets": {"finish_in_jira": finish_in_jira}
        })
        .to_string(),
    )
    .unwrap();
    let mut conn = store::open(&dir.db()).unwrap();
    let mut reg = Registry::default();
    reg.add(table_of::<Step>());
    for (event, by) in [
        ("plan", "session:b"),
        ("written", "session:b"),
        ("build_it", "you"),
        ("test", "session:b"),
        ("pr_opened", "session:b"),
    ] {
        Call {
            tbl: TABLE,
            key: KEY,
            event,
            by,
            version: None,
            why: Some(event),
            job_kind: None,
        }
        .send(&mut conn, &reg, T0)
        .unwrap();
    }
    let record = Record {
        id: SESSION.into(),
        kind: Kind::Build,
        key: KEY.into(),
        host: SESSION.into(),
        ..Record::default()
    };
    Record::claim(&mut conn, &record, false).unwrap();
    let picture = Picture {
        mine: true,
        ticket: KEY.into(),
        merged: true,
        closed: true,
        ..Picture::default()
    };
    keep::Keep::on(&conn)
        .put_picture(
            PR,
            "orders#167",
            T0,
            &serde_json::to_string(&picture).unwrap(),
        )
        .unwrap();
    conn.execute(
        "INSERT INTO states (tbl, key, state, version, since, by, why) VALUES (?1, ?2, 'merged', 1, ?3, 'check', 'merged')",
        rusqlite::params![PR, "orders#167", T0],
    )
    .unwrap();
    Read::keep(
        &mut conn,
        &json!({"rows": [{"key": KEY, "title": "Fix it", "mine": true, "category": "indeterminate", "components": []}]}),
    );
    (path, dir, conn, reg)
}

#[test]
fn the_merge_tells_the_running_session_to_finish_once() {
    let (path, dir, mut conn, reg) = setup("finish-once", true);
    let data = Read::kept(&conn);
    let mut sessions = MockSessions::new();
    sessions
        .expect_send()
        .times(1)
        .with(
            eq(SESSION),
            function(|text: &str| {
                text.contains("PRJ-2's PR #167 merged")
                    && text.contains("After the merge")
                    && text.contains("step PRJ-2 done")
            }),
        )
        .returning(|_, _| Ok(()));
    let programs = MockPrograms::new();
    let flow = Flow {
        state_dir: &dir,
        sessions: &sessions,
        programs: &programs,
        reg: &reg,
        now: T0 + 120,
    };

    flow.follow(&mut conn, &data);
    assert_eq!(Ticket::of(&conn, KEY).kept_state(), Some("finishing"));
    flow.follow(&mut conn, &data);
    assert_eq!(Ticket::of(&conn, KEY).kept_state(), Some("finishing"));

    let run = TicketRun {
        state_dir: &dir,
        sessions: &sessions,
        programs: &programs,
    };
    crate::words::Words {
        session: "x",
        key: KEY,
    }
    .step(&reg, &mut conn, &run, "done", T0 + 180)
    .unwrap();
    assert_eq!(Ticket::of(&conn, KEY).kept_state(), Some("moving_jira"));

    drop(conn);
    let _ = std::fs::remove_dir_all(path);
}

#[test]
fn with_finish_in_jira_off_the_merge_tells_no_session() {
    let (path, dir, mut conn, reg) = setup("finish-off", false);
    let data = Read::kept(&conn);
    let mut sessions = MockSessions::new();
    sessions.expect_send().times(0);
    let programs = MockPrograms::new();
    let flow = Flow {
        state_dir: &dir,
        sessions: &sessions,
        programs: &programs,
        reg: &reg,
        now: T0 + 120,
    };

    flow.follow(&mut conn, &data);
    assert_eq!(Ticket::of(&conn, KEY).kept_state(), Some("finishing"));
    drop(conn);
    let _ = std::fs::remove_dir_all(path);
}

#[test]
fn a_message_pr_watch_sends_the_session_carries_the_lines_under_it() {
    let path = std::env::temp_dir().join(format!("prw-story-lines-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&path);
    let ticket_dir = path.join("tickets/PRJ-3004");
    std::fs::create_dir_all(&ticket_dir).unwrap();
    std::fs::write(ticket_dir.join("prs-status.txt"), "#167 1 finding\n").unwrap();
    let dir = StateDir::new(&path);
    let mut conn = store::open(&dir.db()).unwrap();
    let record = Record {
        id: "PRJ-3004-plan".into(),
        kind: Kind::Plan,
        key: "PRJ-3004".into(),
        host: "PRJ-3004-plan".into(),
        ..Record::default()
    };
    Record::claim(&mut conn, &record, false).unwrap();

    let mut sessions = MockSessions::new();
    sessions
        .expect_send()
        .times(1)
        .with(
            eq("PRJ-3004-plan"),
            function(|text: &str| {
                text.contains("Your task still has open items")
                    && text.contains("Your story's PRs now:\n#167 1 finding")
            }),
        )
        .returning(|_, _| Ok(()));
    let programs = MockPrograms::new();
    let run = TicketRun {
        state_dir: &dir,
        sessions: &sessions,
        programs: &programs,
    };

    run.tell(
        &mut conn,
        "PRJ-3004",
        "Your task still has open items: the plan. Continue with them.",
    )
    .unwrap();

    drop(conn);
    let _ = std::fs::remove_dir_all(path);
}
