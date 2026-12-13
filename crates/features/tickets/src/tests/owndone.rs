use prw_core::cli::provider::MockProvider;
use prw_core::notifier::MockNotifier;
use prw_core::programs::MockPrograms;
use prw_core::sessions::MockSessions;
use prw_pr::engine::PR;
use prw_pr::picture::Picture;
use prw_store::door::{Call, Kept};
use prw_store::{claimed, keep, store};
use prw_types::claim::{Claim, Holder};
use prw_types::statedir::StateDir;
use serde_json::{json, Value};

use super::*;
use crate::flow::TABLE;
use crate::read::Read;

const KEY: &str = "PRJ-2121";
const T0: i64 = 1_762_074_000;

fn setup(
    name: &str,
    holder: Holder,
    prs: &[(&str, bool, &str)],
) -> (std::path::PathBuf, StateDir, Db, Registry, Value) {
    let path = std::env::temp_dir().join(format!("prw-owndone-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&path);
    std::fs::create_dir_all(&path).unwrap();
    let dir = StateDir::new(&path);
    let mut conn = store::open(&dir.db()).unwrap();
    let mut reg = Registry::default();
    crate::register(&mut reg);
    let data = json!({
        "rows": [{
            "key": KEY,
            "title": "Add the gift flag to orders",
            "mine": true,
            "category": "indeterminate",
            "components": []
        }]
    });
    Read::keep(&mut conn, &data);
    for (event, by) in [("read", "you"), ("plan", "session:p"), ("claimed", "you")] {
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
    let claim = Claim {
        holder,
        at: "2026-11-02T09:00:00Z".into(),
    };
    keep::Keep::on(&conn)
        .note_put(claimed::NOTE, KEY, &claim.note().to_string())
        .unwrap();
    for (pr_key, mine, author) in prs {
        let picture = Picture {
            mine: *mine,
            author: (*author).into(),
            ticket: KEY.parse().ok(),
            ..Picture::default()
        };
        keep::Keep::on(&conn)
            .put_picture(PR, pr_key, T0, &serde_json::to_string(&picture).unwrap())
            .unwrap();
    }
    (path, dir, conn, reg, data)
}

fn pr_opened_moves(conn: &Db) -> i64 {
    conn.rx().query_row(
        "SELECT count(*) FROM moves WHERE tbl = ?1 AND key = ?2 AND event = 'pr_opened' AND refused = 0",
        prw_store::store::params![TABLE, KEY],
        |row| row.get(0),
    )
    .unwrap()
}

#[test]
fn an_own_task_ends_at_the_check_when_a_pr_of_yours_is_open_on_it() {
    let holder = Holder::Own {
        by: "session:p".into(),
        why: "a walk by hand, no code".into(),
    };
    let (path, dir, mut conn, reg, data) = setup("own-open", holder, &[("orders#138", true, "me")]);
    let rows = crate::read::all(&data);
    let sessions = MockSessions::new();
    let programs = MockPrograms::new();
    let claude = MockProvider::new();
    let notifier = MockNotifier::new();
    let own_done = OwnDone {
        run: &crate::ticketrun::TicketRun {
            state_dir: &dir,
            sessions: &sessions,
            programs: &programs,
            claude: &claude,
            notifier: &notifier,
            jira: None,
            git: None,
            branches: None,
            reads: None,
        },
        reg: &reg,
        rows: &rows,
        now: T0 + 300,
    };

    let lines = own_done.run(&mut conn);
    assert_eq!(lines.len(), 1, "{lines:?}");
    assert!(lines[0].contains("#138"), "{lines:?}");
    assert!(Claims::held(&conn, KEY).is_none());
    let state = Kept::read(&conn, TABLE, KEY).unwrap().unwrap();
    assert_eq!(state.state, "pr");
    assert_eq!(state.why, "a PR of yours opened: #138");
    let by: String = conn
        .rx().query_row(
            "SELECT by FROM moves WHERE tbl = ?1 AND key = ?2 AND event = 'pr_opened' AND refused = 0",
            prw_store::store::params![TABLE, KEY],
            |row| row.get(0),
        )
        .unwrap();
    assert_eq!(by, "check");
    assert_eq!(pr_opened_moves(&conn), 1);

    let again = own_done.run(&mut conn);
    assert!(again.is_empty(), "{again:?}");
    assert_eq!(pr_opened_moves(&conn), 1);

    drop(conn);
    let _ = std::fs::remove_dir_all(path);
}

#[test]
fn a_plain_claim_with_a_pr_of_yours_open_stays() {
    let (path, dir, mut conn, reg, data) = setup(
        "plain-open",
        Holder::Terminal,
        &[("orders#138", true, "me")],
    );
    let rows = crate::read::all(&data);
    let sessions = MockSessions::new();
    let programs = MockPrograms::new();
    let claude = MockProvider::new();
    let notifier = MockNotifier::new();
    let own_done = OwnDone {
        run: &crate::ticketrun::TicketRun {
            state_dir: &dir,
            sessions: &sessions,
            programs: &programs,
            claude: &claude,
            notifier: &notifier,
            jira: None,
            git: None,
            branches: None,
            reads: None,
        },
        reg: &reg,
        rows: &rows,
        now: T0 + 300,
    };

    assert_eq!(own_done.run(&mut conn), Vec::<String>::new());
    assert_eq!(own_done.run(&mut conn), Vec::<String>::new());
    assert!(Claims::held(&conn, KEY).is_some());
    assert_eq!(Ticket::of(&conn, KEY).kept_state(), Some("not_yours"));
    assert_eq!(pr_opened_moves(&conn), 0);

    drop(conn);
    let _ = std::fs::remove_dir_all(path);
}

#[test]
fn an_own_task_refused_by_a_teammates_pr_stays_and_keeps_the_note_once() {
    let holder = Holder::Own {
        by: "session:p".into(),
        why: "by hand".into(),
    };
    let (path, dir, mut conn, reg, data) = setup(
        "refused",
        holder,
        &[("orders#138", true, "me"), ("orders#40", false, "ana")],
    );
    let rows = crate::read::all(&data);
    let sessions = MockSessions::new();
    let programs = MockPrograms::new();
    let claude = MockProvider::new();
    let notifier = MockNotifier::new();
    let own_done = OwnDone {
        run: &crate::ticketrun::TicketRun {
            state_dir: &dir,
            sessions: &sessions,
            programs: &programs,
            claude: &claude,
            notifier: &notifier,
            jira: None,
            git: None,
            branches: None,
            reads: None,
        },
        reg: &reg,
        rows: &rows,
        now: T0 + 300,
    };

    assert_eq!(own_done.run(&mut conn), Vec::<String>::new());
    assert!(Claims::own_task(&conn, KEY).is_some());
    assert_eq!(Ticket::of(&conn, KEY).kept_state(), Some("not_yours"));
    let kept = keep::Keep::on(&conn)
        .note_get(REFUSED, KEY)
        .unwrap()
        .unwrap();
    assert!(kept.contains("PR #40 by ana"), "{kept}");

    drop(conn);
    let _ = std::fs::remove_dir_all(path);
}

#[test]
fn an_own_task_with_steps_ends_when_its_pr_opens() {
    let holder = Holder::Own {
        by: "PR Watch".into(),
        why: "its steps are yours".into(),
    };
    let (path, dir, mut conn, reg, data) =
        setup("own-steps", holder, &[("orders#138", true, "me")]);
    let work = dir.ticket_work(&KEY.parse().unwrap());
    std::fs::create_dir_all(&work).unwrap();
    std::fs::write(work.join("plan.md"), "## Steps\n\n- You: Walk staging\n").unwrap();
    let steps = crate::steps::Steps::of(&dir, &conn, KEY);
    assert_eq!(steps.shown(&dir, &conn, KEY, &[])["done"], "off");
    let rows = crate::read::all(&data);
    let sessions = MockSessions::new();
    let programs = MockPrograms::new();
    let claude = MockProvider::new();
    let notifier = MockNotifier::new();
    OwnDone {
        run: &crate::ticketrun::TicketRun {
            state_dir: &dir,
            sessions: &sessions,
            programs: &programs,
            claude: &claude,
            notifier: &notifier,
            jira: None,
            git: None,
            branches: None,
            reads: None,
        },
        reg: &reg,
        rows: &rows,
        now: T0 + 300,
    }
    .run(&mut conn);

    assert!(Claims::own_task(&conn, KEY).is_none());
    assert_eq!(steps.shown(&dir, &conn, KEY, &[])["done"], "");

    drop(conn);
    let _ = std::fs::remove_dir_all(path);
}
