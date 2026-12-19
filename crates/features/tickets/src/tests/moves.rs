use std::fs;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex};

use mockall::predicate::eq;
use prw_core::cli::provider::MockProvider;
use prw_core::jira::metadata::Transition;
use prw_core::jira::ticket::{Comment, Ticket as BoardTicket};
use prw_core::jira::Fail;
use prw_core::notifier::MockNotifier;
use prw_core::programs::MockPrograms;
use prw_core::sessions::MockSessions;
use prw_core::table::Who;
use prw_core::ticketboard::{MockTicketBoard, TicketBoard};
use prw_pr::engine::PR;
use prw_pr::picture::Picture;
use prw_sessions::lane::Direct;
use prw_store::keep;
use prw_store::registry::Registry;
use prw_store::store::{self, Db};
use prw_types::statedir::StateDir;
use serde_json::{json, Value};

use super::Moves;
use crate::claims::Claims;
use crate::event::StepEvent;
use crate::prs::Pr;
use crate::read::{self, Read};
use crate::standing::{Round, Slot};
use crate::step::{self, Column, Step};
use crate::ticket::Ticket;

fn with_claims<R>(
    state_dir: &StateDir,
    board: &dyn TicketBoard,
    run: impl FnOnce(&Claims<'_>) -> R,
) -> R {
    let sessions = MockSessions::new();
    let programs = MockPrograms::new();
    let claude = MockProvider::new();
    let notifier = MockNotifier::new();
    let claims = Claims {
        run: &crate::ticketrun::TicketRun {
            state_dir,
            sessions: &sessions,
            programs: &programs,
            claude: &claude,
            notifier: &notifier,
            jira: Some(board),
            git: None,
            branches: None,
            reads: None,
        },
    };
    run(&claims)
}

static RUN: AtomicU32 = AtomicU32::new(0);
const NOW: i64 = 1_762_074_000;

fn world(name: &str, config: &Value) -> (StateDir, Db, Registry) {
    let dir = std::env::temp_dir().join(format!(
        "prw-moves-{}-{}-{name}",
        std::process::id(),
        RUN.fetch_add(1, Ordering::SeqCst)
    ));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    let state_dir = StateDir::new(dir);
    fs::write(state_dir.config(), config.to_string()).unwrap();
    let conn = store::open(&state_dir.db()).unwrap();
    let mut reg = Registry::default();
    step::register(&mut reg);
    (state_dir, conn, reg)
}

fn issue_row(key: &str, status: &str, category: &str, parent: Option<&str>) -> Value {
    let mut row = json!({
        "key": key,
        "title": "Add the thing",
        "status": status,
        "category": category,
        "type": if parent.is_some() { "Sub-task" } else { "Story" },
        "subtask": parent.is_some(),
        "mine": true,
    });
    if let Some(parent) = parent {
        row["parent"] = json!({"key": parent, "title": "The story"});
    }
    row
}

fn set_step(conn: &mut Db, reg: &Registry, key: &str, events: &[StepEvent]) {
    for event in events {
        let who = if *event == StepEvent::BuildIt {
            Who::You
        } else if matches!(
            *event,
            StepEvent::Merged | StepEvent::Delivered | StepEvent::InJira
        ) {
            Who::Check
        } else {
            Who::Session("t")
        };
        Ticket::of(conn, key)
            .advance(conn, reg, *event, "test", who, NOW)
            .unwrap();
    }
}

fn add_pr_as(conn: &Db, number: u32, key: &str, state: &str, draft: bool) {
    let pr_key = format!("orders#{number}");
    let picture = Picture {
        mine: true,
        ticket: key.parse().ok(),
        merged: state == "merged",
        closed: state == "closed",
        flags: prw_pr::picture::PrFlags {
            draft,
            ..Default::default()
        },
        ..Picture::default()
    };
    keep::Keep::on(conn)
        .put_picture(PR, &pr_key, NOW, &serde_json::to_string(&picture).unwrap())
        .unwrap();
    conn.write(|tx| tx.exec(
        "INSERT OR REPLACE INTO states (tbl, key, state, version, since, by, why) VALUES (?1, ?2, ?3, 1, ?4, 'check', 'test')",
        prw_store::store::params![PR, pr_key, state, NOW - 60],
    ))
    .unwrap();
}

fn transition_list(items: &[(&str, &str, &str)]) -> Vec<Transition> {
    items
        .iter()
        .map(|(id, name, cat)| Transition {
            id: (*id).into(),
            name: (*name).into(),
            to_name: (*name).into(),
            to_category: (*cat).into(),
        })
        .collect()
}

fn ticket_state(status: &str, category: &str, kind: &str) -> BoardTicket {
    BoardTicket::from_rest(
        &json!({"key": "PRJ-2", "fields": {
            "status": {"name": status, "statusCategory": {"key": category}},
            "issuetype": {"name": kind},
            "project": {"key": "PRJ"},
        }}),
        None,
        &[],
        false,
    )
    .unwrap()
}

#[test]
fn reopen_moves_closed_ticket_and_refuses_open_or_missing_jira() {
    let (state_dir, _, _) = world("reopen", &json!({"me": "me"}));
    let mut missing = MockTicketBoard::new();
    missing
        .expect_check_login()
        .returning(|| Err(Fail::NoLogin("no login".into())));
    assert!(Moves {
        state_dir: &state_dir
    }
    .reopen(&missing, "PRJ-2")
    .is_err());

    let mut board = MockTicketBoard::new();
    board.expect_check_login().returning(|| Ok(()));
    let reads = Arc::new(AtomicU32::new(0));
    let reads_ref = Arc::clone(&reads);
    board.expect_read_ticket().returning(move |_, _| {
        Ok(if reads_ref.fetch_add(1, Ordering::SeqCst) == 0 {
            ticket_state("Closed", "done", "Story")
        } else {
            ticket_state("In Progress", "indeterminate", "Story")
        })
    });
    board
        .expect_transitions()
        .returning(|_| Ok(transition_list(&[("31", "Reopened", "new")])));
    board
        .expect_move_ticket()
        .with(
            eq("PRJ-2".parse::<prw_types::TicketKey>().unwrap()),
            eq("31"),
        )
        .times(1)
        .returning(|_, _| Ok(()));

    let moves = Moves {
        state_dir: &state_dir,
    };
    assert_eq!(moves.reopen(&board, "PRJ-2").unwrap(), "Moved to Reopened");
    assert_eq!(
        moves.reopen(&board, "PRJ-2").unwrap(),
        "PRJ-2 is not done in Jira: it is in In Progress"
    );
    let _ = fs::remove_dir_all(&state_dir);
}

#[test]
fn follow_and_answer_in_wire_need_loop_carry_and_move() {
    let (state_dir, mut conn, reg) = world("carry-close", &json!({"me": "me"}));
    let work = state_dir.join("tickets/PRJ-3");
    fs::create_dir_all(&work).unwrap();
    fs::write(
        work.join("plan.md"),
        "# PRJ-3\n\nBy hand: run the nightly job\n",
    )
    .unwrap();
    set_step(
        &mut conn,
        &reg,
        "PRJ-3",
        &[
            StepEvent::Plan,
            StepEvent::Written,
            StepEvent::BuildIt,
            StepEvent::Test,
            StepEvent::PrOpened,
            StepEvent::Merged,
            StepEvent::ByHand,
            StepEvent::Worked,
        ],
    );
    add_pr_as(&conn, 168, "PRJ-3", "merged", false);
    let read = json!({"rows": [
        issue_row("PRJ-3", "In Review", "indeterminate", Some("PRJ-9")),
        issue_row("PRJ-9", "In Progress", "indeterminate", None),
    ]});
    Read::keep(&mut conn, &read);

    let edits = Arc::new(Mutex::new(Vec::new()));
    let edits_ref = Arc::clone(&edits);
    let mut board = MockTicketBoard::new();
    board.expect_site().returning(|| "https://jira.test".into());
    board.expect_check_login().returning(|| Ok(()));
    board
        .expect_read_ticket()
        .returning(|_, _| Ok(ticket_state("In Review", "indeterminate", "Sub-task")));
    board.expect_transitions().returning(|_| {
        Ok(transition_list(&[
            ("21", "Pending", "indeterminate"),
            ("31", "Closed", "done"),
        ]))
    });
    board.expect_comments().returning(|_| {
        Ok(vec![Comment::from_rest(&json!({
            "id": "77",
            "body": {"type": "doc", "version": 1, "content": [
                {"type": "paragraph", "content": [{"type": "text", "text": "Status"}]},
                {"type": "heading", "attrs": {"level": 4}, "content": [{"type": "text", "text": "For QA"}]},
                {"type": "paragraph", "content": [{"type": "text", "text": "No: not yet"}]},
            ]}
        }))])
    });
    board
        .expect_status_samples()
        .returning(|_, _, _| Ok(Vec::new()));
    board
        .expect_move_ticket()
        .with(
            eq("PRJ-3".parse::<prw_types::TicketKey>().unwrap()),
            eq("31"),
        )
        .times(1)
        .returning(|_, _| Ok(()));
    board.expect_edit_comment().returning(move |key, id, body| {
        assert_eq!(key.as_str(), "PRJ-9");
        assert_eq!(id, "77");
        edits_ref.lock().unwrap().push(Value::clone(body));
        Ok(Comment::default())
    });

    let moves = Moves {
        state_dir: &state_dir,
    };
    with_claims(&state_dir, &board, |claims| {
        moves.follow(&reg, &mut conn, &board, claims, &read, NOW);
    });
    let ask = Moves::line(&conn, "PRJ-3", Some(Step::MovingJira)).unwrap();
    assert_eq!(ask["ask"]["point"], "hand");
    let (ok, msg) = with_claims(&state_dir, &board, |claims| {
        moves
            .answer_in(
                &Arc::new(reg.clone()),
                &Direct::on(&mut conn),
                &board,
                claims,
                Slot {
                    key: "PRJ-3",
                    point: "hand",
                },
                true,
            )
            .unwrap()
    });
    assert!(ok, "{msg}");
    assert!(!edits.lock().unwrap().is_empty());
    assert!(keep::Keep::on(&conn)
        .note_get(prw_store::door::LEFT_BY_HAND, "PRJ-3")
        .unwrap()
        .is_none());
    assert!(Moves::line(&conn, "PRJ-3", Some(Step::MovingJira)).is_none());
    let _ = fs::remove_dir_all(&state_dir);
}

fn pr_owed_count(name: &str, add: impl FnOnce(&mut Db)) -> usize {
    let (state_dir, mut conn, reg) = world(name, &json!({"me": "me"}));
    set_step(
        &mut conn,
        &reg,
        "PRJ-2",
        &[
            StepEvent::Plan,
            StepEvent::Written,
            StepEvent::BuildIt,
            StepEvent::Test,
            StepEvent::PrOpened,
        ],
    );
    add(&mut conn);
    let read = json!({"rows": [issue_row("PRJ-2", "To Do", "new", None)]});
    let round = Round {
        read: &read,
        rows: read::all(&read),
        prs: Pr::by_ticket_as(&conn, false),
        delivered: Pr::merged_notes(&conn),
    };
    let count = round
        .owed(&state_dir, &conn, "PRJ-2", Column::PrOpened, None)
        .len();
    let _ = fs::remove_dir_all(&state_dir);
    count
}

#[test]
fn the_pr_move_waits_while_its_pr_is_a_draft() {
    let stored =
        |draft| move |conn: &mut Db| add_pr_as(conn, 7, "PRJ-2", "waits_for_approval", draft);
    assert_eq!(pr_owed_count("pr-draft", stored(true)), 0);
    assert_eq!(pr_owed_count("pr-ready", stored(false)), 1);
}

#[test]
fn the_pr_move_waits_for_a_draft_just_opened_by_pr_staged() {
    let opened = |conn: &mut Db| {
        Picture::opened(conn, "orders#7", &"PRJ-2".parse().unwrap(), NOW, true).unwrap();
        conn.write(|tx| tx.exec(
            "INSERT OR REPLACE INTO states (tbl, key, state, version, since, by, why) VALUES (?1, 'orders#7', 'waits_for_approval', 1, ?2, 'check', 'test')",
            prw_store::store::params![PR, NOW - 60],
        ))
        .unwrap();
    };
    assert_eq!(pr_owed_count("pr-just-opened", opened), 0);
}
