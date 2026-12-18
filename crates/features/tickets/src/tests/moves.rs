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
use crate::prs::TicketPrs;
use crate::read::Read;
use crate::standing::Slot;
use crate::step::{self, Step};
use crate::ticket::Ticket;

fn follow(
    moves: &Moves<'_>,
    reg: &Registry,
    conn: &mut Db,
    board: &dyn TicketBoard,
    read: &Value,
    now: i64,
) -> Vec<String> {
    let sessions = MockSessions::new();
    let programs = MockPrograms::new();
    let claude = MockProvider::new();
    let notifier = MockNotifier::new();
    let claims = Claims {
        run: &crate::ticketrun::TicketRun {
            state_dir: moves.state_dir,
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
    moves.follow(reg, conn, board, &claims, read, now)
}

fn answer(
    moves: &Moves<'_>,
    reg: &Registry,
    conn: &mut Db,
    board: &dyn TicketBoard,
    key: &str,
    point: &str,
    yes: bool,
) -> (bool, String) {
    let sessions = MockSessions::new();
    let programs = MockPrograms::new();
    let claude = MockProvider::new();
    let notifier = MockNotifier::new();
    let claims = Claims {
        run: &crate::ticketrun::TicketRun {
            state_dir: moves.state_dir,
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
    moves
        .answer_in(
            &Arc::new(reg.clone()),
            &Direct::on(conn),
            board,
            &claims,
            Slot { key, point },
            yes,
        )
        .unwrap()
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

fn add_pr(conn: &Db, number: u32, key: &str, state: &str) {
    add_pr_as(conn, number, key, state, false);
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
    board
        .expect_read_ticket()
        .returning(|_, _| Ok(ticket_state("Closed", "done", "Story")));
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

    let said = Moves {
        state_dir: &state_dir,
    }
    .reopen(&board, "PRJ-2")
    .unwrap();
    assert_eq!(said, "Moved to Reopened");

    let mut not_done = MockTicketBoard::new();
    not_done.expect_check_login().returning(|| Ok(()));
    not_done
        .expect_read_ticket()
        .returning(|_, _| Ok(ticket_state("In Progress", "indeterminate", "Story")));
    not_done.expect_move_ticket().times(0);
    let said = Moves {
        state_dir: &state_dir,
    }
    .reopen(&not_done, "PRJ-2")
    .unwrap();
    assert_eq!(said, "PRJ-2 is not done in Jira: it is in In Progress");
    let _ = fs::remove_dir_all(&state_dir);
}

#[test]
fn a_ticket_whose_session_started_and_its_story_in_to_do_move_to_in_progress_once() {
    let (state_dir, mut conn, reg) = world("start-both", &json!({"me": "me"}));
    set_step(&mut conn, &reg, "PRJ-2", &[StepEvent::Plan]);
    let read = json!({"rows": [
        issue_row("PRJ-1", "To Do", "new", None),
        issue_row("PRJ-2", "To Do", "new", Some("PRJ-1")),
    ]});

    let moved = Arc::new(Mutex::new(Vec::<String>::new()));
    let moved_ref = Arc::clone(&moved);
    let mut board = MockTicketBoard::new();
    board
        .expect_read_ticket()
        .returning(|_, _| Ok(ticket_state("To Do", "new", "Sub-task")));
    board
        .expect_transitions()
        .returning(|_| Ok(transition_list(&[("11", "In Progress", "indeterminate")])));
    board
        .expect_move_ticket()
        .times(2)
        .returning(move |key, _| {
            moved_ref.lock().unwrap().push(key.to_string());
            Ok(())
        });

    let moves = Moves {
        state_dir: &state_dir,
    };
    follow(&moves, &reg, &mut conn, &board, &read, NOW);
    let mut keys = moved.lock().unwrap().clone();
    keys.sort();
    assert_eq!(keys, ["PRJ-1", "PRJ-2"]);

    let in_progress = json!({"rows": [
        issue_row("PRJ-1", "In Progress", "indeterminate", None),
        issue_row("PRJ-2", "In Progress", "indeterminate", Some("PRJ-1")),
    ]});
    let mut second = MockTicketBoard::new();
    second
        .expect_read_ticket()
        .returning(|_, _| Ok(ticket_state("In Progress", "indeterminate", "Sub-task")));
    second.expect_move_ticket().times(0);
    follow(&moves, &reg, &mut conn, &second, &in_progress, NOW + 60);
    let _ = fs::remove_dir_all(&state_dir);
}

#[test]
fn a_story_already_in_progress_is_not_moved_by_its_subtasks_start() {
    let (state_dir, mut conn, reg) = world("start-sub-only", &json!({"me": "me"}));
    set_step(&mut conn, &reg, "PRJ-2", &[StepEvent::Plan]);
    let read = json!({"rows": [
        issue_row("PRJ-1", "In Progress", "indeterminate", None),
        issue_row("PRJ-2", "To Do", "new", Some("PRJ-1")),
    ]});

    let mut board = MockTicketBoard::new();
    board
        .expect_read_ticket()
        .returning(|_, _| Ok(ticket_state("To Do", "new", "Sub-task")));
    board
        .expect_transitions()
        .returning(|_| Ok(transition_list(&[("11", "In Progress", "indeterminate")])));
    board
        .expect_move_ticket()
        .with(
            eq("PRJ-2".parse::<prw_types::TicketKey>().unwrap()),
            eq("11"),
        )
        .times(1)
        .returning(|_, _| Ok(()));

    follow(
        &Moves {
            state_dir: &state_dir,
        },
        &reg,
        &mut conn,
        &board,
        &read,
        NOW,
    );
    let _ = fs::remove_dir_all(&state_dir);
}

#[test]
fn a_pr_move_walks_two_transitions_and_reaches_the_target() {
    let (state_dir, mut conn, reg) = world("two-hops", &json!({"me": "me"}));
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
    let read = json!({"rows": [issue_row("PRJ-2", "To Do", "new", None)]});

    let calls = Arc::new(Mutex::new(Vec::<String>::new()));
    let calls_ref = Arc::clone(&calls);
    let step_count = Arc::new(AtomicU32::new(0));
    let step_ref = Arc::clone(&step_count);
    let mut board = MockTicketBoard::new();
    board
        .expect_read_ticket()
        .returning(|_, _| Ok(ticket_state("To Do", "new", "Story")));
    board.expect_transitions().returning(move |key| {
        if key.as_str() == "PRJ-9" || step_ref.fetch_add(1, Ordering::SeqCst) > 0 {
            Ok(transition_list(&[("21", "Pending", "indeterminate")]))
        } else {
            Ok(transition_list(&[("11", "In Progress", "indeterminate")]))
        }
    });
    board.expect_status_samples().returning(|_, _, _| {
        Ok(vec![BoardTicket::from_rest(
            &json!({"key": "PRJ-9", "fields": {"status": {"name": "In Progress"}}}),
            None,
            &[],
            false,
        )
        .unwrap()])
    });
    board.expect_move_ticket().times(2).returning(move |_, id| {
        calls_ref.lock().unwrap().push(id.to_string());
        Ok(())
    });

    follow(
        &Moves {
            state_dir: &state_dir,
        },
        &reg,
        &mut conn,
        &board,
        &read,
        NOW,
    );
    assert_eq!(*calls.lock().unwrap(), vec!["11", "21"]);
    let _ = fs::remove_dir_all(&state_dir);
}

fn blocked_world(name: &str) -> (StateDir, Db, Registry, Value) {
    let (state_dir, mut conn, reg) = world(name, &json!({"me": "me"}));
    let work = state_dir.join("tickets/PRJ-2");
    fs::create_dir_all(&work).unwrap();
    fs::write(work.join("plan.md"), "# PRJ-2\n\nBy hand: run it\n").unwrap();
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
            StepEvent::Merged,
            StepEvent::Delivered,
        ],
    );
    add_pr(&conn, 167, "PRJ-2", "merged");
    let blocked_read = json!({"rows": [issue_row("PRJ-2", "Blocked", "indeterminate", None)]});
    Read::keep(&mut conn, &blocked_read);
    (state_dir, conn, reg, blocked_read)
}

fn blocked_board(transitions: Vec<(&'static str, &'static str, &'static str)>) -> MockTicketBoard {
    let mut board = MockTicketBoard::new();
    board
        .expect_read_ticket()
        .returning(|_, _| Ok(ticket_state("Blocked", "indeterminate", "Story")));
    board
        .expect_transitions()
        .returning(move |_| Ok(transition_list(&transitions)));
    board
        .expect_status_samples()
        .returning(|_, _, _| Ok(Vec::new()));
    board
}

#[test]
fn no_way_goes_to_your_call_recovers_on_way_or_hand_move_and_not_now_gives_done() {
    let (state_dir, mut conn, reg, blocked_read) = blocked_world("your-call");
    let mut no_way = blocked_board(vec![("31", "Closed", "done")]);
    no_way.expect_move_ticket().times(0);

    let moves = Moves {
        state_dir: &state_dir,
    };
    follow(&moves, &reg, &mut conn, &no_way, &blocked_read, NOW);
    assert_eq!(Ticket::of(&conn, "PRJ-2").step(), Some(Step::YourCall));
    let line = Moves::line(&conn, "PRJ-2", Some(Step::YourCall)).unwrap();
    assert_eq!(line["text"], "Jira has no way from Blocked to Pending.");
    assert_eq!(line["ask"]["point"], "hand");

    let mut has_way = blocked_board(vec![("51", "Pending", "indeterminate")]);
    has_way.expect_move_ticket().times(0);
    follow(&moves, &reg, &mut conn, &has_way, &blocked_read, NOW + 60);
    assert_eq!(Ticket::of(&conn, "PRJ-2").step(), Some(Step::MovingJira));

    let mut moves_on_way = blocked_board(vec![("51", "Pending", "indeterminate")]);
    moves_on_way
        .expect_move_ticket()
        .with(
            eq("PRJ-2".parse::<prw_types::TicketKey>().unwrap()),
            eq("51"),
        )
        .times(1)
        .returning(|_, _| Ok(()));
    follow(
        &moves,
        &reg,
        &mut conn,
        &moves_on_way,
        &blocked_read,
        NOW + 120,
    );
    assert_eq!(Ticket::of(&conn, "PRJ-2").step(), Some(Step::Done));
    let _ = fs::remove_dir_all(&state_dir);

    let (not_now_dir, mut not_now_conn, not_now_reg, not_now_read) =
        blocked_world("your-call-not-now");
    let not_now_moves = Moves {
        state_dir: &not_now_dir,
    };
    follow(
        &not_now_moves,
        &not_now_reg,
        &mut not_now_conn,
        &no_way,
        &not_now_read,
        NOW,
    );
    assert_eq!(
        Ticket::of(&not_now_conn, "PRJ-2").step(),
        Some(Step::YourCall)
    );
    let mut signed_out = MockTicketBoard::new();
    signed_out.expect_check_login().times(0);
    let (ok, _) = answer(
        &not_now_moves,
        &not_now_reg,
        &mut not_now_conn,
        &signed_out,
        "PRJ-2",
        "hand",
        false,
    );
    assert!(ok);
    assert_eq!(Ticket::of(&not_now_conn, "PRJ-2").step(), Some(Step::Done));
    let _ = fs::remove_dir_all(&not_now_dir);
}

#[test]
fn ask_me_puts_a_question_on_the_row_and_move_moves_it() {
    let config = json!({"me": "me", "tickets": {
        "auto_full": false,
        "jira_moves": {"pr": {"status": "Pending", "how": "ask"}},
    }});
    let (state_dir, mut conn, reg) = world("ask-move", &config);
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
    let read = json!({"rows": [issue_row("PRJ-2", "In Progress", "indeterminate", None)]});
    Read::keep(&mut conn, &read);

    let mut silent = MockTicketBoard::new();
    silent.expect_move_ticket().times(0);
    let moves = Moves {
        state_dir: &state_dir,
    };
    follow(&moves, &reg, &mut conn, &silent, &read, NOW);
    let line = Moves::line(&conn, "PRJ-2", Some(Step::Pr)).unwrap();
    assert_eq!(line["text"], "its PR opened. Move it to Pending?");
    assert_eq!(line["ask"]["point"], "pr");

    let mut board = MockTicketBoard::new();
    board.expect_check_login().returning(|| Ok(()));
    board
        .expect_read_ticket()
        .returning(|_, _| Ok(ticket_state("In Progress", "indeterminate", "Story")));
    board
        .expect_transitions()
        .returning(|_| Ok(transition_list(&[("21", "Pending", "indeterminate")])));
    board
        .expect_move_ticket()
        .with(
            eq("PRJ-2".parse::<prw_types::TicketKey>().unwrap()),
            eq("21"),
        )
        .times(1)
        .returning(|_, _| Ok(()));

    let (ok, msg) = answer(&moves, &reg, &mut conn, &board, "PRJ-2", "pr", true);
    assert!(ok, "{msg}");
    assert!(Moves::line(&conn, "PRJ-2", Some(Step::Pr)).is_none());
    let _ = fs::remove_dir_all(&state_dir);
}

#[test]
fn a_failed_move_is_one_line_in_errors_and_cleared_by_the_next_good_check() {
    let (state_dir, mut conn, reg) = world("failed-retry", &json!({"me": "me"}));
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
    let read = json!({"rows": [issue_row("PRJ-2", "In Progress", "indeterminate", None)]});

    let mut failing = MockTicketBoard::new();
    failing
        .expect_read_ticket()
        .returning(|_, _| Ok(ticket_state("In Progress", "indeterminate", "Story")));
    failing
        .expect_transitions()
        .returning(|_| Ok(transition_list(&[("21", "Pending", "indeterminate")])));
    failing.expect_move_ticket().times(1).returning(|_, _| {
        Err(Fail::Failed {
            status: Some(500),
            line: "boom".into(),
        })
    });

    let moves = Moves {
        state_dir: &state_dir,
    };
    follow(&moves, &reg, &mut conn, &failing, &read, NOW);
    assert_eq!(prw_errors::Record::list(&conn, false).unwrap().len(), 1);

    let mut good = MockTicketBoard::new();
    good.expect_read_ticket()
        .returning(|_, _| Ok(ticket_state("In Progress", "indeterminate", "Story")));
    good.expect_transitions()
        .returning(|_| Ok(transition_list(&[("21", "Pending", "indeterminate")])));
    good.expect_move_ticket()
        .with(
            eq("PRJ-2".parse::<prw_types::TicketKey>().unwrap()),
            eq("21"),
        )
        .times(1)
        .returning(|_, _| Ok(()));

    follow(&moves, &reg, &mut conn, &good, &read, NOW + 60);
    assert!(prw_errors::Record::list(&conn, false).unwrap().is_empty());
    let _ = fs::remove_dir_all(&state_dir);
}

#[test]
fn qa_note_no_closes_a_subtask_and_steps_keep_its_merge_target() {
    for (note_text, expected_id) in [
        ("For QA\nNo — internal refactor", "31"),
        ("For QA\nRun order flow", "41"),
    ] {
        let config = json!({"me": "me", "tickets": {
            "jira_moves": {"merge": {"status": "Ready to Test", "how": "auto"}},
        }});
        let (state_dir, mut conn, reg) = world(&format!("qa-{expected_id}"), &config);
        add_pr(&conn, 167, "PRJ-2", "merged");
        let read = json!({"rows": [
            issue_row("PRJ-1", "In Progress", "indeterminate", None),
            issue_row("PRJ-2", "Pending", "indeterminate", Some("PRJ-1")),
            issue_row("PRJ-3", "In Progress", "indeterminate", Some("PRJ-1")),
        ]});

        let comment_body = json!({"type": "doc", "version": 1, "content": [
            {"type": "heading", "content": [{"type": "text", "text": "Status"}]},
            {"type": "paragraph", "content": [{"type": "text", "text": note_text}]},
        ]});
        let mut board = MockTicketBoard::new();
        board
            .expect_site()
            .return_const("https://j.test".to_string());
        board.expect_comments().returning(move |_| {
            Ok(vec![Comment::from_rest(&json!({
                "id": "7",
                "body": comment_body,
            }))])
        });
        board
            .expect_read_ticket()
            .returning(|_, _| Ok(ticket_state("Pending", "indeterminate", "Sub-task")));
        board.expect_transitions().returning(|_| {
            Ok(transition_list(&[
                ("31", "Closed", "done"),
                ("41", "Ready to Test", "indeterminate"),
            ]))
        });
        board
            .expect_move_ticket()
            .with(
                eq("PRJ-2".parse::<prw_types::TicketKey>().unwrap()),
                eq(expected_id),
            )
            .times(1)
            .returning(|_, _| Ok(()));

        follow(
            &Moves {
                state_dir: &state_dir,
            },
            &reg,
            &mut conn,
            &board,
            &read,
            NOW,
        );
        let _ = fs::remove_dir_all(&state_dir);
    }
}

fn subtask_world(
    name: &str,
    config: &Value,
    plan: &str,
    parent: Option<&str>,
) -> (StateDir, Db, Registry, Value) {
    let (state_dir, mut conn, reg) = world(name, config);
    let work = state_dir.join("tickets/PRJ-3");
    fs::create_dir_all(&work).unwrap();
    fs::write(work.join("plan.md"), plan).unwrap();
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
        ],
    );
    let finish: &[StepEvent] = if plan.contains("By hand") {
        &[StepEvent::ByHand, StepEvent::Worked]
    } else {
        &[StepEvent::Delivered]
    };
    set_step(&mut conn, &reg, "PRJ-3", finish);
    add_pr(&conn, 168, "PRJ-3", "merged");
    let mut rows = vec![issue_row("PRJ-3", "In Review", "indeterminate", parent)];
    if let Some(story) = parent {
        rows.push(issue_row(story, "In Progress", "indeterminate", None));
    }
    let read = json!({"rows": rows});
    Read::keep(&mut conn, &read);
    (state_dir, conn, reg, read)
}

fn closing_board(posts: usize, edits: Arc<Mutex<Vec<Value>>>) -> MockTicketBoard {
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
        .times(posts)
        .returning(|_, _| Ok(()));
    board.expect_edit_comment().returning(move |key, id, body| {
        assert_eq!(key.as_str(), "PRJ-9");
        assert_eq!(id, "77");
        edits.lock().unwrap().push(Value::clone(body));
        Ok(Comment::default())
    });
    board
}

fn carried(edits: &Arc<Mutex<Vec<Value>>>) -> Vec<String> {
    let nodes = edits.lock().unwrap().last().map_or(Vec::new(), |body| {
        body["content"].as_array().cloned().unwrap_or_default()
    });
    nodes
        .iter()
        .filter_map(|node| node["content"][0]["text"].as_str())
        .filter(|text| text.starts_with("By hand ("))
        .map(str::to_string)
        .collect()
}

#[test]
fn close_moves_the_subtask_carries_its_checks_and_clears_the_note() {
    let (state_dir, mut conn, reg, read) = subtask_world(
        "carry-close",
        &json!({"me": "me"}),
        "# PRJ-3\n\nBy hand: run the nightly job\n",
        Some("PRJ-9"),
    );
    let edits = Arc::new(Mutex::new(Vec::new()));
    let board = closing_board(1, Arc::clone(&edits));
    let moves = Moves {
        state_dir: &state_dir,
    };
    follow(&moves, &reg, &mut conn, &board, &read, NOW);
    let (ok, msg) = answer(&moves, &reg, &mut conn, &board, "PRJ-3", "hand", true);
    assert!(ok, "{msg}");
    assert_eq!(
        carried(&edits),
        vec!["By hand (PRJ-3): run the nightly job"]
    );
    assert!(keep::Keep::on(&conn)
        .note_get(prw_store::door::LEFT_BY_HAND, "PRJ-3")
        .unwrap()
        .is_none());
    assert!(Moves::line(&conn, "PRJ-3", Some(Step::MovingJira)).is_none());
    let _ = fs::remove_dir_all(&state_dir);
}

#[test]
fn not_now_moves_nothing_and_the_ask_does_not_come_back() {
    let (state_dir, mut conn, reg, read) = subtask_world(
        "carry-not-now",
        &json!({"me": "me"}),
        "# PRJ-3\n\nBy hand: run the nightly job\n",
        Some("PRJ-9"),
    );
    let edits = Arc::new(Mutex::new(Vec::new()));
    let board = closing_board(0, Arc::clone(&edits));
    let moves = Moves {
        state_dir: &state_dir,
    };
    follow(&moves, &reg, &mut conn, &board, &read, NOW);
    let (ok, _) = answer(&moves, &reg, &mut conn, &board, "PRJ-3", "hand", false);
    assert!(ok);
    follow(&moves, &reg, &mut conn, &board, &read, NOW + 60);
    let asked = Moves::line(&conn, "PRJ-3", Some(Step::MovingJira));
    assert!(asked.is_none_or(|line| line["ask"]["carry"] != true));
    assert!(edits.lock().unwrap().is_empty());
    let kept = keep::Keep::on(&conn)
        .note_get(prw_store::door::LEFT_BY_HAND, "PRJ-3")
        .unwrap()
        .unwrap();
    assert!(kept.ends_with("run the nightly job"), "{kept}");
    assert_eq!(
        crate::lefthand::LeftByHand::task(&conn, "PRJ-3", Some("done")).unwrap(),
        "Yours: run the nightly job. Then close PRJ-3 in Jira."
    );
    let _ = fs::remove_dir_all(&state_dir);
}

fn goes_to_pending(name: &str, config: &Value, plan: &str, parent: Option<&str>, own: bool) {
    let (state_dir, mut conn, reg, read) = subtask_world(name, config, plan, parent);
    if own {
        let sessions = MockSessions::new();
        let programs = MockPrograms::new();
        let claude = MockProvider::new();
        let notifier = MockNotifier::new();
        Claims {
            run: &crate::ticketrun::TicketRun {
                state_dir: &state_dir,
                sessions: &sessions,
                programs: &programs,
                claude: &claude,
                notifier: &notifier,
                jira: None,
                git: None,
                branches: None,
                reads: None,
            },
        }
        .own(&reg, &mut conn, "PRJ-3", "PR Watch", "check by hand", NOW)
        .unwrap();
    }
    let mut board = MockTicketBoard::new();
    board.expect_site().returning(|| "https://jira.test".into());
    board.expect_comments().returning(|_| Ok(Vec::new()));
    board
        .expect_read_ticket()
        .returning(|_, _| Ok(ticket_state("In Review", "indeterminate", "Story")));
    board
        .expect_transitions()
        .returning(|_| Ok(transition_list(&[("21", "Pending", "indeterminate")])));
    board
        .expect_status_samples()
        .returning(|_, _, _| Ok(Vec::new()));
    board
        .expect_move_ticket()
        .with(
            eq("PRJ-3".parse::<prw_types::TicketKey>().unwrap()),
            eq("21"),
        )
        .times(1)
        .returning(|_, _| Ok(()));
    board.expect_edit_comment().times(0);
    follow(
        &Moves {
            state_dir: &state_dir,
        },
        &reg,
        &mut conn,
        &board,
        &read,
        NOW,
    );
    let _ = fs::remove_dir_all(&state_dir);
}

#[test]
fn a_ticket_with_no_parent_still_goes_to_pending_with_a_part_by_hand() {
    goes_to_pending(
        "carry-no-parent",
        &json!({"me": "me"}),
        "# PRJ-3\n\nBy hand: run the nightly job\n",
        None,
        false,
    );
}

#[test]
fn a_subtask_set_to_move_as_the_row_goes_to_pending() {
    goes_to_pending(
        "carry-opt-out",
        &json!({"me": "me", "tickets": {"jira_moves": {"hand": {"subtask": "row"}}}}),
        "# PRJ-3\n\nBy hand: run the nightly job\n",
        Some("PRJ-9"),
        false,
    );
}

#[test]
fn a_subtask_owed_only_by_a_claim_goes_to_pending_and_carries_nothing() {
    goes_to_pending(
        "carry-claim",
        &json!({"me": "me"}),
        "# PRJ-3\n",
        Some("PRJ-9"),
        true,
    );
}

#[test]
fn fully_automatic_closes_the_subtask_and_carries_its_checks_with_no_ask() {
    let (state_dir, mut conn, reg, read) = subtask_world(
        "carry-full",
        &json!({"me": "me", "tickets": {"auto_full": true}}),
        "# PRJ-3\n\nBy hand: run the nightly job\n",
        Some("PRJ-9"),
    );
    let edits = Arc::new(Mutex::new(Vec::new()));
    let board = closing_board(1, Arc::clone(&edits));
    follow(
        &Moves {
            state_dir: &state_dir,
        },
        &reg,
        &mut conn,
        &board,
        &read,
        NOW,
    );
    assert_eq!(
        carried(&edits),
        vec!["By hand (PRJ-3): run the nightly job"]
    );
    assert!(keep::Keep::on(&conn)
        .note_get(prw_store::door::LEFT_BY_HAND, "PRJ-3")
        .unwrap()
        .is_none());
    let _ = fs::remove_dir_all(&state_dir);
}

#[test]
fn a_subtask_with_no_part_by_hand_closes_by_its_merge_row_and_carries_nothing() {
    let (state_dir, mut conn, reg, read) = subtask_world(
        "carry-none",
        &json!({"me": "me", "tickets": {"auto_full": true}}),
        "# PRJ-3\n",
        Some("PRJ-9"),
    );
    let edits = Arc::new(Mutex::new(Vec::new()));
    let board = closing_board(1, Arc::clone(&edits));
    follow(
        &Moves {
            state_dir: &state_dir,
        },
        &reg,
        &mut conn,
        &board,
        &read,
        NOW,
    );
    assert!(edits.lock().unwrap().is_empty());
    let _ = fs::remove_dir_all(&state_dir);
}

fn steps_done_world(name: &str, status: &str, category: &str) -> (StateDir, Db, Registry, Value) {
    let (state_dir, mut conn, reg) =
        world(name, &json!({"me": "me", "tickets": {"auto_full": true}}));
    let work = state_dir.ticket_work(&"PRJ-3".parse().unwrap());
    fs::create_dir_all(&work).unwrap();
    fs::write(
        work.join("plan.md"),
        "## Steps\n\n- You: Run the nightly job\n",
    )
    .unwrap();
    set_step(&mut conn, &reg, "PRJ-3", &[StepEvent::Plan]);
    let read = json!({"rows": [
        issue_row("PRJ-3", status, category, Some("PRJ-9")),
        issue_row("PRJ-9", "In Progress", "indeterminate", None),
    ]});
    Read::keep(&mut conn, &read);
    let sessions = MockSessions::new();
    let programs = MockPrograms::new();
    let claude = MockProvider::new();
    let notifier = MockNotifier::new();
    let claims = Claims {
        run: &crate::ticketrun::TicketRun {
            state_dir: &state_dir,
            sessions: &sessions,
            programs: &programs,
            claude: &claude,
            notifier: &notifier,
            jira: None,
            git: None,
            branches: None,
            reads: None,
        },
    };
    crate::steps::Steps::own_if_yours(&claims, &reg, &mut conn, "PRJ-3", NOW).unwrap();
    crate::steps::Steps::tick(&conn, "PRJ-3", "Run the nightly job", true).unwrap();
    crate::steps::Steps::press_done(&state_dir, &conn, "PRJ-3").unwrap();
    (state_dir, conn, reg, read)
}

#[test]
fn done_moves_by_the_merge_row_and_clears_the_line() {
    let (state_dir, mut conn, reg, read) =
        steps_done_world("steps-done", "In Review", "indeterminate");
    let board = closing_board(1, Arc::new(Mutex::new(Vec::new())));
    follow(
        &Moves {
            state_dir: &state_dir,
        },
        &reg,
        &mut conn,
        &board,
        &read,
        NOW,
    );
    let plan = crate::plan::Plan::of(&state_dir, "PRJ-3");
    let said = crate::say::OwnerLine {
        state_dir: &state_dir,
        key: "PRJ-3",
        plan: &plan,
        prs: &TicketPrs::read(&conn),
    }
    .of(&conn, None);
    assert_ne!(said["owner"], "You:", "{said}");
    assert_eq!(said["say"], "its steps are done.");
    let _ = fs::remove_dir_all(&state_dir);

    let (state_dir, mut conn, reg, read) = steps_done_world("steps-at", "Closed", "done");
    let mut board = MockTicketBoard::new();
    board.expect_site().returning(|| "https://jira.test".into());
    board.expect_comments().returning(|_| Ok(Vec::new()));
    board
        .expect_read_ticket()
        .returning(|_, _| Ok(ticket_state("Closed", "done", "Sub-task")));
    board.expect_move_ticket().times(0);
    board.expect_edit_comment().times(0);
    follow(
        &Moves {
            state_dir: &state_dir,
        },
        &reg,
        &mut conn,
        &board,
        &read,
        NOW,
    );
    let _ = fs::remove_dir_all(&state_dir);
}

fn pr_moves_made(name: &str, add: impl FnOnce(&mut Db)) -> usize {
    let (state_dir, mut conn, reg) = world(name, &json!({"me": "me"}));
    let steps = [
        StepEvent::Plan,
        StepEvent::Written,
        StepEvent::BuildIt,
        StepEvent::Test,
        StepEvent::PrOpened,
    ];
    set_step(&mut conn, &reg, "PRJ-2", &steps);
    add(&mut conn);
    let read = json!({"rows": [issue_row("PRJ-2", "To Do", "new", None)]});
    let moves = Arc::new(AtomicU32::new(0));
    let counted = Arc::clone(&moves);
    let mut board = MockTicketBoard::new();
    board
        .expect_read_ticket()
        .returning(|_, _| Ok(ticket_state("To Do", "new", "Story")));
    board
        .expect_transitions()
        .returning(|_| Ok(transition_list(&[("21", "Pending", "indeterminate")])));
    board
        .expect_status_samples()
        .returning(|_, _, _| Ok(vec![]));
    board.expect_move_ticket().returning(move |_, _| {
        counted.fetch_add(1, Ordering::SeqCst);
        Ok(())
    });
    let moves_of = Moves {
        state_dir: &state_dir,
    };
    follow(&moves_of, &reg, &mut conn, &board, &read, NOW);
    let _ = fs::remove_dir_all(&state_dir);
    moves.load(Ordering::SeqCst) as usize
}

#[test]
fn the_pr_move_waits_while_its_pr_is_a_draft() {
    let stored =
        |draft| move |conn: &mut Db| add_pr_as(conn, 7, "PRJ-2", "waits_for_approval", draft);
    assert_eq!(pr_moves_made("pr-draft", stored(true)), 0);
    assert_eq!(pr_moves_made("pr-ready", stored(false)), 1);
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
    assert_eq!(pr_moves_made("pr-just-opened", opened), 0);
}

fn qa_can_comment() -> Comment {
    Comment::from_rest(&json!({
        "id": "88",
        "body": {"type": "doc", "version": 1, "content": [
            {"type": "paragraph", "content": [{"type": "text", "text": "Status"}]},
            {"type": "heading", "attrs": {"level": 4}, "content": [{"type": "text", "text": "For QA"}]},
            {"type": "paragraph", "content": [{"type": "text", "text": "Yes, check the new order view."}]}
        ]}
    }))
}

fn teammate_row(key: &str, parent: &str, status: &str, category: &str) -> Value {
    json!({
        "key": key,
        "title": "Teammate work",
        "status": status,
        "category": category,
        "type": "Sub-task",
        "subtask": true,
        "mine": false,
        "assignee": "Ana",
        "parent": {"key": parent, "title": "The story"},
    })
}

fn standin_columns(conn: &Db, at: i64) {
    keep::Keep::on(conn)
        .serve_put(
            "tickets-board-columns",
            &json!({
                "1": {
                    "at": at,
                    "columns": [["To Do"], ["In Progress"], ["Pending"], ["Ready to Test"], ["Testing"], ["Closed"]]
                }
            })
            .to_string(),
        )
        .unwrap();
}

fn with_sprint(mut row: Value) -> Value {
    row["sprint"] = json!({"id": 1, "name": "Sprint 1", "state": "active"});
    row
}

fn add_merged_pr_at(conn: &Db, number: u32, key: &str, merged_at: &str, since: i64) {
    let pr_key = format!("orders#{number}");
    let picture = Picture {
        key: pr_key.clone(),
        mine: true,
        ticket: key.parse().ok(),
        merged: true,
        closed: true,
        merged_at: merged_at.into(),
        ..Picture::default()
    };
    keep::Keep::on(conn)
        .put_picture(PR, &pr_key, NOW, &serde_json::to_string(&picture).unwrap())
        .unwrap();
    conn.write(|tx| tx.exec(
        "INSERT OR REPLACE INTO states (tbl, key, state, version, since, by, why) VALUES (?1, ?2, 'merged', 1, ?3, 'check', 'test')",
        prw_store::store::params![PR, pr_key, since],
    ))
    .unwrap();
}

fn standin_board(
    statuses: Arc<Mutex<std::collections::HashMap<String, (String, String)>>>,
    log: Arc<Mutex<Vec<(String, String)>>>,
) -> MockTicketBoard {
    let mut board = MockTicketBoard::new();
    board.expect_site().returning(|| "https://jira.test".into());
    board
        .expect_comments()
        .returning(|_| Ok(vec![qa_can_comment()]));
    let read_statuses = Arc::clone(&statuses);
    board.expect_read_ticket().returning(move |key, _| {
        let (status, cat) = read_statuses
            .lock()
            .unwrap()
            .get(key.as_str())
            .cloned()
            .unwrap_or_else(|| ("Pending".into(), "indeterminate".into()));
        Ok(ticket_state(&status, &cat, "Sub-task"))
    });
    board.expect_transitions().returning(|_| {
        Ok(transition_list(&[
            ("41", "Ready to Test", "indeterminate"),
            ("51", "Closed", "done"),
        ]))
    });
    board.expect_move_ticket().returning(move |key, id| {
        let (target, cat) = if id == "41" {
            ("Ready to Test", "indeterminate")
        } else {
            ("Closed", "done")
        };
        log.lock()
            .unwrap()
            .push((key.to_string(), target.to_string()));
        statuses
            .lock()
            .unwrap()
            .insert(key.to_string(), (target.to_string(), cat.to_string()));
        Ok(())
    });
    board
}

#[test]
fn standin_moves_last_own_subtask_to_ready_then_closes_after_story_unless_in_testing() {
    let config = json!({
        "me": "me",
        "tickets": {
            "finish_in_jira": true,
            "jira_moves": {
                "merge": {"status": "Closed", "how": "auto"},
                "story": {"status": "Ready to Test", "how": "auto"}
            }
        }
    });
    let (state_dir, mut conn, reg) = world("standin-flow", &config);
    standin_columns(&conn, NOW);
    let to_moving = [
        StepEvent::Plan,
        StepEvent::Written,
        StepEvent::BuildIt,
        StepEvent::Test,
        StepEvent::PrOpened,
        StepEvent::Merged,
        StepEvent::Delivered,
    ];
    set_step(&mut conn, &reg, "ABC-14", &to_moving);
    add_merged_pr_at(&conn, 13, "ABC-13", "2026-12-17T10:00:00Z", NOW - 120);
    add_merged_pr_at(&conn, 14, "ABC-14", "2026-12-17T11:00:00Z", NOW - 60);

    let statuses = Arc::new(Mutex::new(std::collections::HashMap::from([
        (
            "ABC-12".into(),
            ("In Progress".into(), "indeterminate".into()),
        ),
        ("ABC-13".into(), ("Closed".into(), "done".into())),
        ("ABC-14".into(), ("Pending".into(), "indeterminate".into())),
    ])));
    let moved = Arc::new(Mutex::new(Vec::new()));
    let board = standin_board(Arc::clone(&statuses), Arc::clone(&moved));

    let open_read = json!({
        "rows": [
            with_sprint(issue_row("ABC-12", "In Progress", "indeterminate", None)),
            issue_row("ABC-13", "Closed", "done", Some("ABC-12")),
            issue_row("ABC-14", "Pending", "indeterminate", Some("ABC-12")),
        ],
        "family": [teammate_row("ABC-15", "ABC-12", "In Progress", "indeterminate")]
    });
    let moves = Moves {
        state_dir: &state_dir,
    };
    follow(&moves, &reg, &mut conn, &board, &open_read, NOW);
    assert_eq!(
        *moved.lock().unwrap(),
        vec![("ABC-14".to_string(), "Ready to Test".to_string())]
    );
    moved.lock().unwrap().clear();

    let ended_read = json!({
        "rows": [
            with_sprint(issue_row("ABC-12", "In Progress", "indeterminate", None)),
            issue_row("ABC-13", "Closed", "done", Some("ABC-12")),
            issue_row("ABC-14", "Ready to Test", "indeterminate", Some("ABC-12")),
        ],
        "family": [teammate_row("ABC-15", "ABC-12", "Closed", "done")]
    });
    follow(&moves, &reg, &mut conn, &board, &ended_read, NOW + 60);
    assert_eq!(
        *moved.lock().unwrap(),
        vec![
            ("ABC-12".to_string(), "Ready to Test".to_string()),
            ("ABC-14".to_string(), "Closed".to_string()),
        ]
    );
    let _ = fs::remove_dir_all(&state_dir);

    let (state_dir, mut conn, reg) = world("standin-testing", &config);
    standin_columns(&conn, NOW);
    set_step(&mut conn, &reg, "ABC-14", &to_moving);
    add_merged_pr_at(&conn, 13, "ABC-13", "2026-12-17T10:00:00Z", NOW - 120);
    add_merged_pr_at(&conn, 14, "ABC-14", "2026-12-17T11:00:00Z", NOW - 60);
    let statuses = Arc::new(Mutex::new(std::collections::HashMap::from([
        (
            "ABC-12".into(),
            ("In Progress".into(), "indeterminate".into()),
        ),
        ("ABC-13".into(), ("Closed".into(), "done".into())),
        ("ABC-14".into(), ("Testing".into(), "indeterminate".into())),
    ])));
    let moved = Arc::new(Mutex::new(Vec::new()));
    let board = standin_board(Arc::clone(&statuses), Arc::clone(&moved));
    let testing_read = json!({
        "rows": [
            with_sprint(issue_row("ABC-12", "In Progress", "indeterminate", None)),
            issue_row("ABC-13", "Closed", "done", Some("ABC-12")),
            issue_row("ABC-14", "Testing", "indeterminate", Some("ABC-12")),
        ],
        "family": [teammate_row("ABC-15", "ABC-12", "Closed", "done")]
    });
    let moves = Moves {
        state_dir: &state_dir,
    };
    follow(&moves, &reg, &mut conn, &board, &testing_read, NOW);
    assert_eq!(
        *moved.lock().unwrap(),
        vec![("ABC-12".to_string(), "Ready to Test".to_string())]
    );
    let _ = fs::remove_dir_all(&state_dir);
}

#[test]
fn standin_closes_after_story_when_pr_pictures_were_pruned_and_merged_note_remains() {
    let config = json!({
        "me": "me",
        "tickets": {
            "finish_in_jira": true,
            "jira_moves": {
                "merge": {"status": "Closed", "how": "auto"},
                "story": {"status": "Ready to Test", "how": "auto"}
            }
        }
    });
    let (state_dir, mut conn, reg) = world("standin-pruned", &config);
    let day9 = NOW + 9 * 86_400;
    standin_columns(&conn, day9);
    let to_done = [
        StepEvent::Plan,
        StepEvent::Written,
        StepEvent::BuildIt,
        StepEvent::Test,
        StepEvent::PrOpened,
        StepEvent::Merged,
        StepEvent::Delivered,
        StepEvent::InJira,
    ];
    set_step(&mut conn, &reg, "ABC-13", &to_done);
    set_step(&mut conn, &reg, "ABC-14", &to_done);
    keep::Keep::on(&conn)
        .note_put(prw_pr::pictures::MERGED_NOTE, "ABC-13", "1")
        .unwrap();
    keep::Keep::on(&conn)
        .note_put(prw_pr::pictures::MERGED_NOTE, "ABC-14", "1")
        .unwrap();

    let statuses = Arc::new(Mutex::new(std::collections::HashMap::from([
        (
            "ABC-12".into(),
            ("In Progress".into(), "indeterminate".into()),
        ),
        ("ABC-13".into(), ("Closed".into(), "done".into())),
        (
            "ABC-14".into(),
            ("Ready to Test".into(), "indeterminate".into()),
        ),
    ])));
    let moved = Arc::new(Mutex::new(Vec::new()));
    let board = standin_board(Arc::clone(&statuses), Arc::clone(&moved));
    let day9_read = json!({
        "rows": [
            with_sprint(issue_row("ABC-12", "In Progress", "indeterminate", None)),
            issue_row("ABC-13", "Closed", "done", Some("ABC-12")),
            issue_row("ABC-14", "Ready to Test", "indeterminate", Some("ABC-12")),
        ],
        "family": [teammate_row("ABC-15", "ABC-12", "Closed", "done")]
    });
    let moves = Moves {
        state_dir: &state_dir,
    };
    follow(&moves, &reg, &mut conn, &board, &day9_read, day9);
    assert_eq!(
        *moved.lock().unwrap(),
        vec![
            ("ABC-12".to_string(), "Ready to Test".to_string()),
            ("ABC-14".to_string(), "Closed".to_string()),
        ]
    );
    let _ = fs::remove_dir_all(&state_dir);
}
