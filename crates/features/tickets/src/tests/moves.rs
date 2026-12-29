use std::fs;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex};

use mockall::predicate::eq;
use prw_core::jira::metadata::Transition;
use prw_core::jira::ticket::{Comment, Person, Ticket as BoardTicket};
use prw_core::jira::Fail;
use prw_core::table::Who;
use prw_core::ticketboard::{MockTicketBoard, TicketBoard};
use prw_pr::engine::PR;
use prw_pr::picture::Picture;
use prw_pr::pictureshelf::PictureShelf;
use prw_sessions::lane::Direct;
use prw_store::keep;
use prw_store::registry::Registry;
use prw_store::store::{self, Db};
use prw_store::testhelp::TestDb;
use prw_types::statedir::StateDir;
use serde_json::{json, Value};

use super::{Moves, NONE};
use crate::claims::Claims;
use crate::event::StepEvent;
use crate::prs::Pr;
use crate::read::Read;
use crate::standing::{Round, Slot};
use crate::step::{self, Column, Step};
use crate::storyrows::StoryRows;
use crate::ticket::Ticket;
use prw_types::fresh_dir;

fn with_claims<R>(
    state_dir: &StateDir,
    board: &dyn TicketBoard,
    run: impl FnOnce(&Claims<'_>) -> R,
) -> R {
    let parts = crate::runparts::RunParts::new();
    run(&parts.run(state_dir, Some(board)).claims())
}

static RUN: AtomicU32 = AtomicU32::new(0);
const NOW: i64 = 1_762_074_000;

fn world(name: &str, config: &Value) -> (StateDir, Db, Registry) {
    let dir = fresh_dir(&format!(
        "prw-moves-{}-{name}",
        RUN.fetch_add(1, Ordering::SeqCst)
    ));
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
        json!({"key": "PRJ-2", "fields": {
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
    Read::keep(&mut conn, Arc::new(read.clone()));
    keep::Keep::on(&conn)
        .note_put(prw_jira::OWN, "PRJ-9 77", "1")
        .unwrap();

    let edits = Arc::new(Mutex::new(Vec::new()));
    let edits_ref = Arc::clone(&edits);
    let mut board = quiet();
    board.expect_me().returning(|| Ok(Person::default()));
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

fn carry_of_by_hand(name: &str, merged: bool, patch: impl FnOnce(&mut Value)) -> bool {
    let (state_dir, mut conn, reg) = world(name, &json!({"me": "me"}));
    let work = state_dir.join("tickets/PRJ-3");
    fs::create_dir_all(&work).unwrap();
    fs::write(
        work.join("plan.md"),
        "# PRJ-3\n\nBy hand: run the nightly job\n",
    )
    .unwrap();
    let mut events = vec![StepEvent::Plan, StepEvent::Written, StepEvent::BuildIt];
    events.extend([StepEvent::Test, StepEvent::PrOpened]);
    if merged {
        events.extend([StepEvent::Merged, StepEvent::ByHand, StepEvent::Worked]);
    }
    set_step(&mut conn, &reg, "PRJ-3", &events);
    add_pr_as(
        &conn,
        168,
        "PRJ-3",
        if merged { "merged" } else { "open" },
        false,
    );
    let mut subtask = issue_row("PRJ-3", "In Review", "indeterminate", Some("PRJ-9"));
    patch(&mut subtask);
    let read = json!({"rows": [subtask, issue_row("PRJ-9", "In Progress", "indeterminate", None)]});
    Read::keep(&mut conn, Arc::new(read.clone()));
    let rows = StoryRows::of(&read);
    let delivered = crate::localwork::LocalWork::delivered(&state_dir, &conn, &rows.all);
    let round = Round::new(rows, Pr::by_ticket_as(&conn, false), delivered);
    let moves = Moves {
        state_dir: &state_dir,
    };
    let carries = moves.carries(&conn, &round, "PRJ-3");
    if !carries {
        assert_eq!(
            moves.handed(&conn, &quiet(), &round, "PRJ-3").ok(),
            Some(None)
        );
    }
    let _ = fs::remove_dir_all(&state_dir);
    carries
}

#[test]
fn blocked_or_unmerged_subtask_never_carries_by_hand_into_for_qa() {
    assert!(carry_of_by_hand("carry-open", true, |_| {}));
    assert!(!carry_of_by_hand("carry-blocked", true, |row| {
        row["blockedBy"] = json!([{"key": "PRJ-8", "word": "is blocked by", "status": "To Do"}]);
    }));
    assert!(!carry_of_by_hand("carry-unmerged", false, |_| {}));
}

#[test]
fn blocked_status_or_flagged_subtask_never_carries_by_hand_into_for_qa() {
    assert!(!carry_of_by_hand("carry-blocked-status", true, |row| {
        row["status"] = json!("Blocked");
    }));
    assert!(!carry_of_by_hand("carry-flagged", true, |row| {
        row["flagged"] = json!(true);
    }));
}

fn no_code_at_moving_jira(name: &str, key: &str, result: &str) -> (StateDir, Db, Registry) {
    let (state_dir, mut conn, reg) = world(
        name,
        &json!({"me": "me", "tickets": {"jira_moves": {
            "merge": {"status": "Closed", "how": "auto"},
            "story": {"status": "Ready to Test", "how": "auto"},
        }}}),
    );
    let work = state_dir.ticket_work(&key.parse().unwrap());
    fs::create_dir_all(&work).unwrap();
    fs::write(work.join("plan.md"), "## Steps\n\n- You: Sign the form\n").unwrap();
    let parts = json!({"parts": [{"part": "Sign the form", "result": result, "why": "seen"}]});
    fs::write(work.join("local.json"), parts.to_string()).unwrap();
    set_step(
        &mut conn,
        &reg,
        key,
        &[StepEvent::Plan, StepEvent::ByHand, StepEvent::Worked],
    );
    (state_dir, conn, reg)
}

fn quiet() -> MockTicketBoard {
    MockTicketBoard::new()
}

fn no_code_board(status: &'static str, kind: &'static str) -> MockTicketBoard {
    no_code_board_reading(status, kind, || {})
}

fn no_code_board_reading(
    status: &'static str,
    kind: &'static str,
    on_read: impl Fn() + Clone + Send + 'static,
) -> MockTicketBoard {
    let mut board = quiet();
    board.expect_site().return_const("https://j.test");
    board.expect_check_login().returning(|| Ok(()));
    let on_ticket = on_read.clone();
    board.expect_read_ticket().returning(move |_, _| {
        on_ticket();
        Ok(ticket_state(status, "indeterminate", kind))
    });
    board.expect_transitions().returning(|_| {
        Ok(transition_list(&[
            ("21", "Ready to Test", "indeterminate"),
            ("31", "Closed", "done"),
            ("41", "Pending", "indeterminate"),
        ]))
    });
    board
        .expect_status_samples()
        .returning(|_, _, _| Ok(Vec::new()));
    let body = prw_core::jira::adf::to_adf("#### Status\n\n#### For QA\nYes: open the cart.");
    board.expect_comments().returning(move |_| {
        on_read();
        Ok(vec![Comment {
            id: "5".into(),
            body: body.clone(),
            ..Comment::default()
        }])
    });
    board
}

#[test]
fn a_no_code_ticket_at_moving_jira_is_moved_by_the_moves_settings() {
    for (name, key, parent, result, way) in [
        ("no-code-sub", "ABC-13", Some("ABC-12"), "pass", "31"),
        ("no-code-lone", "ABC-12", None, "pass", "21"),
    ] {
        let (state_dir, mut conn, reg) = no_code_at_moving_jira(name, key, result);
        let mut rows = vec![issue_row(key, "In Progress", "indeterminate", parent)];
        if let Some(parent) = parent {
            rows.push(issue_row(parent, "In Progress", "indeterminate", None));
            rows.push(issue_row(
                "ABC-14",
                "In Progress",
                "indeterminate",
                Some(parent),
            ));
        }
        let read = json!({"rows": rows});
        Read::keep(&mut conn, Arc::new(read.clone()));
        let kind = if parent.is_some() {
            "Sub-task"
        } else {
            "Story"
        };
        let mut board = no_code_board("In Progress", kind);
        board
            .expect_move_ticket()
            .with(eq(key.parse::<prw_types::TicketKey>().unwrap()), eq(way))
            .times(1)
            .returning(|_, _| Ok(()));
        let moves = Moves {
            state_dir: &state_dir,
        };
        let lines = with_claims(&state_dir, &board, |claims| {
            moves.follow(&reg, &mut conn, &board, claims, &read, NOW)
        });
        assert_eq!(
            Ticket::of(&conn, key).kept_state(),
            Some("done"),
            "{name}: {lines:?}"
        );
        assert_eq!(Claims::own_task(&conn, key), None, "{name}");
        let _ = fs::remove_dir_all(&state_dir);
    }
}

#[test]
fn a_no_code_ticket_asks_in_words_that_name_no_pr() {
    let (state_dir, mut conn, reg) = no_code_at_moving_jira("no-code-ask", "ABC-12", "pass");
    fs::write(state_dir.config(), json!({"me": "me"}).to_string()).unwrap();
    let read = json!({"rows": [issue_row("ABC-12", "In Progress", "indeterminate", None)]});
    Read::keep(&mut conn, Arc::new(read.clone()));
    let board = no_code_board("In Progress", "Story");
    let moves = Moves {
        state_dir: &state_dir,
    };
    with_claims(&state_dir, &board, |claims| {
        moves.follow(&reg, &mut conn, &board, claims, &read, NOW);
    });
    let line = Moves::line(&conn, "ABC-12", Some(Step::MovingJira)).unwrap();
    assert_eq!(
        line["text"],
        "its steps are done. Move it to Ready to Test?"
    );
    let _ = fs::remove_dir_all(&state_dir);
}

fn asked_then_follow_again(
    name: &str,
    meanwhile: fn(&StateDir, &Registry, &mut Db),
) -> (StateDir, Db, Value) {
    let (state_dir, mut conn, reg) = no_code_at_moving_jira(name, "ABC-12", "pass");
    let reg = Arc::new(reg);
    fs::write(state_dir.config(), json!({"me": "me"}).to_string()).unwrap();
    let read = json!({"rows": [issue_row("ABC-12", "In Progress", "indeterminate", None)]});
    Read::keep(&mut conn, Arc::new(read.clone()));
    let moves = Moves {
        state_dir: &state_dir,
    };
    let first = no_code_board("In Progress", "Story");
    with_claims(&state_dir, &first, |claims| {
        moves.follow(&reg, &mut conn, &first, claims, &read, NOW);
    });
    let asked = Moves::flag(&conn, "ABC-12").unwrap();
    assert_eq!(asked["state"], "asked");

    let db = state_dir.db();
    let dir = state_dir.clone();
    let reg_in = Arc::clone(&reg);
    let answered = Arc::new(AtomicU32::new(0));
    let mut second = no_code_board_reading("In Progress", "Story", move || {
        if answered.fetch_add(1, Ordering::SeqCst) == 0 {
            meanwhile(&dir, &reg_in, &mut store::open(&db).unwrap());
        }
    });
    second.expect_move_ticket().times(0);
    with_claims(&state_dir, &second, |claims| {
        moves.follow(&reg, &mut conn, &second, claims, &read, NOW + 60);
    });
    (state_dir, conn, asked)
}

fn declined_by_you(state_dir: &StateDir, reg: &Registry, conn: &mut Db) {
    let asked = Moves::flag(conn, "ABC-12").unwrap();
    let (ok, why) = Moves { state_dir }.declined(
        reg,
        conn,
        Slot {
            key: "ABC-12",
            point: "story",
        },
        &asked,
    );
    assert!(ok, "{why}");
}

fn moved_by_you(_: &StateDir, _: &Registry, conn: &mut Db) {
    keep::Keep::on(conn)
        .note_del(crate::standing::KIND, "ABC-12")
        .unwrap();
}

#[test]
fn a_no_pressed_while_the_check_reads_jira_stays() {
    let (state_dir, conn, _) = asked_then_follow_again("no-meanwhile", declined_by_you);
    assert_eq!(Ticket::of(&conn, "ABC-12").step(), Some(Step::Done));
    assert_eq!(Moves::flag(&conn, "ABC-12"), None);
    assert!(Moves::line(&conn, "ABC-12", Some(Step::Done)).is_none());
    let _ = fs::remove_dir_all(&state_dir);
}

#[test]
fn a_yes_pressed_while_the_check_reads_jira_leaves_no_question() {
    let (state_dir, conn, _) = asked_then_follow_again("yes-meanwhile", moved_by_you);
    assert_eq!(Moves::flag(&conn, "ABC-12"), None);
    assert!(Moves::line(&conn, "ABC-12", Some(Step::MovingJira)).is_none());
    let _ = fs::remove_dir_all(&state_dir);
}

#[test]
fn a_question_nobody_answers_is_asked_again_as_it_was() {
    let (state_dir, conn, asked) = asked_then_follow_again("nobody-meanwhile", |_, _, _| {});
    assert_eq!(Moves::flag(&conn, "ABC-12"), Some(asked));
    let line = Moves::line(&conn, "ABC-12", Some(Step::MovingJira)).unwrap();
    assert_eq!(
        line["text"],
        "its steps are done. Move it to Ready to Test?"
    );
    let _ = fs::remove_dir_all(&state_dir);
}

#[test]
fn a_move_note_named_by_key_and_point_is_cleared_by_one_follow() {
    let (state_dir, mut conn, reg) = no_code_at_moving_jira("old-note", "ABC-12", "pass");
    fs::write(state_dir.config(), json!({"me": "me"}).to_string()).unwrap();
    let read = json!({"rows": [issue_row("ABC-12", "In Progress", "indeterminate", None)]});
    Read::keep(&mut conn, Arc::new(read.clone()));
    keep::Keep::on(&conn)
        .note_put(
            crate::standing::KIND,
            "ABC-12:merge",
            &json!({"state": "asked"}).to_string(),
        )
        .unwrap();
    let board = no_code_board("In Progress", "Story");
    with_claims(&state_dir, &board, |claims| {
        Moves {
            state_dir: &state_dir,
        }
        .follow(&reg, &mut conn, &board, claims, &read, NOW);
    });
    assert_eq!(
        keep::Keep::on(&conn)
            .note_get(crate::standing::KIND, "ABC-12:merge")
            .unwrap(),
        None
    );
    let _ = fs::remove_dir_all(&state_dir);
}

#[test]
fn a_no_code_subtask_with_a_yours_part_moves_to_hand_and_leaves_its_story_alone() {
    let (state_dir, mut conn, reg) = no_code_at_moving_jira("no-code-yours", "ABC-13", "yours");
    fs::write(
        state_dir.config(),
        json!({"me": "me", "tickets": {"jira_moves": {
            "hand": {"status": "Pending", "how": "auto", "subtask": "row"},
            "merge": {"status": "Closed", "how": "auto"},
            "story": {"status": "Ready to Test", "how": "auto"},
        }}})
        .to_string(),
    )
    .unwrap();
    let read = json!({"rows": [
        issue_row("ABC-12", "In Progress", "indeterminate", None),
        issue_row("ABC-13", "In Progress", "indeterminate", Some("ABC-12")),
    ]});
    Read::keep(&mut conn, Arc::new(read.clone()));

    let mut board = no_code_board("In Progress", "Sub-task");
    board
        .expect_move_ticket()
        .with(
            eq("ABC-13".parse::<prw_types::TicketKey>().unwrap()),
            eq("41"),
        )
        .times(1)
        .returning(|_, _| Ok(()));
    let moves = Moves {
        state_dir: &state_dir,
    };
    let lines = with_claims(&state_dir, &board, |claims| {
        claims
            .own(&reg, &mut conn, "ABC-13", "local", "Sign the form", NOW)
            .unwrap();
        moves.follow(&reg, &mut conn, &board, claims, &read, NOW)
    });
    assert!(
        lines.iter().all(|line| !line.contains("Ready to Test")),
        "{lines:?}"
    );
    assert_eq!(Ticket::of(&conn, "ABC-13").kept_state(), Some("done"));
    let _ = fs::remove_dir_all(&state_dir);
}

#[test]
fn pressing_done_on_a_no_code_ticket_at_done_moves_it_out_of_pending() {
    let (state_dir, mut conn, reg) = no_code_at_moving_jira("press-done-sub", "ABC-13", "yours");
    fs::write(
        state_dir.config(),
        json!({"me": "me", "tickets": {"jira_moves": {
            "hand": {"status": "Pending", "how": "auto", "subtask": "row"},
            "merge": {"status": "Closed", "how": "auto"},
            "story": {"status": "Ready to Test", "how": "auto"},
        }}})
        .to_string(),
    )
    .unwrap();
    let initial = json!({"rows": [
        issue_row("ABC-12", "In Progress", "indeterminate", None),
        issue_row("ABC-13", "In Progress", "indeterminate", Some("ABC-12")),
    ]});
    Read::keep(&mut conn, Arc::new(initial.clone()));
    let mut first = no_code_board("In Progress", "Sub-task");
    first
        .expect_move_ticket()
        .with(
            eq("ABC-13".parse::<prw_types::TicketKey>().unwrap()),
            eq("41"),
        )
        .times(1)
        .returning(|_, _| Ok(()));
    let moves = Moves {
        state_dir: &state_dir,
    };
    with_claims(&state_dir, &first, |claims| {
        claims
            .own(&reg, &mut conn, "ABC-13", "local", "Sign the form", NOW)
            .unwrap();
        moves.follow(&reg, &mut conn, &first, claims, &initial, NOW);
    });
    assert_eq!(Ticket::of(&conn, "ABC-13").kept_state(), Some("done"));

    crate::steps::Steps::tick(&conn, "ABC-13", "Sign the form", true).unwrap();
    crate::steps::Steps::press_done(&state_dir, &conn, "ABC-13").unwrap();
    let pending = json!({"rows": [
        issue_row("ABC-12", "In Progress", "indeterminate", None),
        issue_row("ABC-13", "Pending", "indeterminate", Some("ABC-12")),
    ]});
    Read::keep(&mut conn, Arc::new(pending.clone()));
    let mut second = no_code_board("Pending", "Sub-task");
    second
        .expect_move_ticket()
        .with(
            eq("ABC-13".parse::<prw_types::TicketKey>().unwrap()),
            eq("31"),
        )
        .times(1)
        .returning(|_, _| Ok(()));
    second
        .expect_move_ticket()
        .with(
            eq("ABC-12".parse::<prw_types::TicketKey>().unwrap()),
            eq("21"),
        )
        .times(1)
        .returning(|_, _| Ok(()));
    with_claims(&state_dir, &second, |claims| {
        moves.follow(&reg, &mut conn, &second, claims, &pending, NOW + 60);
    });
    let _ = fs::remove_dir_all(&state_dir);

    let (state_dir, mut conn, reg) = no_code_at_moving_jira("press-done-lone", "ABC-12", "yours");
    let initial = json!({"rows": [issue_row("ABC-12", "In Progress", "indeterminate", None)]});
    Read::keep(&mut conn, Arc::new(initial.clone()));
    let mut first = no_code_board("In Progress", "Story");
    first
        .expect_move_ticket()
        .with(
            eq("ABC-12".parse::<prw_types::TicketKey>().unwrap()),
            eq("41"),
        )
        .times(1)
        .returning(|_, _| Ok(()));
    let moves = Moves {
        state_dir: &state_dir,
    };
    with_claims(&state_dir, &first, |claims| {
        claims
            .own(&reg, &mut conn, "ABC-12", "local", "Sign the form", NOW)
            .unwrap();
        moves.follow(&reg, &mut conn, &first, claims, &initial, NOW);
    });
    assert_eq!(Ticket::of(&conn, "ABC-12").kept_state(), Some("done"));

    crate::steps::Steps::tick(&conn, "ABC-12", "Sign the form", true).unwrap();
    crate::steps::Steps::press_done(&state_dir, &conn, "ABC-12").unwrap();
    let pending = json!({"rows": [issue_row("ABC-12", "Pending", "indeterminate", None)]});
    Read::keep(&mut conn, Arc::new(pending.clone()));
    let mut second = no_code_board("Pending", "Story");
    second
        .expect_move_ticket()
        .with(
            eq("ABC-12".parse::<prw_types::TicketKey>().unwrap()),
            eq("21"),
        )
        .times(1)
        .returning(|_, _| Ok(()));
    with_claims(&state_dir, &second, |claims| {
        moves.follow(&reg, &mut conn, &second, claims, &pending, NOW + 60);
    });
    let _ = fs::remove_dir_all(&state_dir);
}

fn pr_owed(
    name: &str,
    status: &str,
    category: &str,
    add: impl FnOnce(&mut Db),
) -> Vec<(String, &'static str)> {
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
    let read = json!({"rows": [issue_row("PRJ-2", status, category, None)]});
    let round = Round::new(
        StoryRows::of(&read),
        Pr::by_ticket_as(&conn, false),
        Pr::merged_notes(&conn),
    );
    let owed = round
        .owed(&state_dir, &conn, "PRJ-2", Column::PrOpened, None)
        .into_iter()
        .map(|one| (one.issue, one.point))
        .collect();
    let _ = fs::remove_dir_all(&state_dir);
    owed
}

#[test]
fn the_pr_move_waits_while_its_pr_is_a_draft() {
    let stored =
        |draft| move |conn: &mut Db| add_pr_as(conn, 7, "PRJ-2", "waits_for_approval", draft);
    assert_eq!(
        pr_owed("pr-draft-open", "To Do", "new", stored(true)),
        vec![("PRJ-2".into(), "start")]
    );
    assert_eq!(
        pr_owed(
            "pr-draft-started",
            "In Progress",
            "indeterminate",
            stored(true)
        ),
        Vec::new()
    );
    assert_eq!(
        pr_owed("pr-ready", "To Do", "new", stored(false)),
        vec![("PRJ-2".into(), "pr")]
    );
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
    assert_eq!(
        pr_owed("pr-just-opened-open", "To Do", "new", opened),
        vec![("PRJ-2".into(), "start")]
    );
    assert_eq!(
        pr_owed(
            "pr-just-opened-started",
            "In Progress",
            "indeterminate",
            opened
        ),
        Vec::new()
    );
}

#[test]
fn only_a_finished_subtask_at_done_reads_its_merge_time() {
    let (state_dir, mut conn, reg) = world("merge-times", &json!({"me": "me"}));
    let merged_and_moved = [
        StepEvent::Plan,
        StepEvent::Written,
        StepEvent::BuildIt,
        StepEvent::Test,
        StepEvent::PrOpened,
        StepEvent::Merged,
        StepEvent::Delivered,
        StepEvent::InJira,
    ];
    set_step(&mut conn, &reg, "ABC-9", &merged_and_moved);
    set_step(&mut conn, &reg, "ABC-10", &merged_and_moved);
    set_step(
        &mut conn,
        &reg,
        "ABC-11",
        &[
            StepEvent::Plan,
            StepEvent::Written,
            StepEvent::BuildIt,
            StepEvent::Test,
            StepEvent::PrOpened,
            StepEvent::Merged,
            StepEvent::ByHand,
        ],
    );
    add_pr_as(&conn, 9, "ABC-9", "merged", false);
    add_pr_as(&conn, 10, "ABC-10", "merged", false);
    add_pr_as(&conn, 11, "ABC-11", "merged", false);
    let read = json!({"rows": [
        issue_row("ABC-1", "In Progress", "indeterminate", None),
        issue_row("ABC-9", "Ready to Test", "indeterminate", Some("ABC-1")),
        issue_row("ABC-10", "Ready to Test", "indeterminate", Some("ABC-1")),
        issue_row("ABC-11", "In Progress", "indeterminate", Some("ABC-1")),
    ]});
    let round = Round::new(
        StoryRows::of(&read),
        Pr::by_ticket_as(&conn, false),
        Pr::merged_notes(&conn),
    );
    let shelf = PictureShelf::new();
    let moves = Moves {
        state_dir: &state_dir,
    };
    let rows = moves.move_rows(&conn, &round, &shelf);
    let of = |key: &str| *rows.iter().find(|row| row.key == key).unwrap();
    assert_eq!(of("ABC-11").step, Some(Step::Local));
    assert!(of("ABC-11").finished);
    assert_eq!(of("ABC-11").merged_at, None);
    assert_eq!(of("ABC-1").merged_at, None);
    assert_eq!(of("ABC-9").step, Some(Step::Done));
    assert!(of("ABC-9").merged_at.is_some());
    assert!(of("ABC-10").merged_at.is_some());
    assert_eq!(shelf.parses(), 2);
    let _ = fs::remove_dir_all(&state_dir);
}

#[test]
fn a_ticket_stuck_at_your_call_asks_jira_for_a_way_once_in_15_minutes() {
    let (state_dir, mut conn, reg) = no_code_at_moving_jira("stuck-asks", "ABC-12", "pass");
    let moves_to = json!({"story": {"status": "Verified", "how": "auto"}});
    fs::write(
        state_dir.config(),
        json!({"me": "me", "tickets": {"jira_moves": moves_to}}).to_string(),
    )
    .unwrap();
    let read = json!({"rows": [issue_row("ABC-12", "In Progress", "indeterminate", None)]});
    Read::keep(&mut conn, Arc::new(read.clone()));
    let asked = Arc::new(AtomicU32::new(0));
    let reads = Arc::clone(&asked);
    let mut board = no_code_board_reading("In Progress", "Story", move || {
        reads.fetch_add(1, Ordering::SeqCst);
    });
    board.expect_move_ticket().times(0);
    let moves = Moves {
        state_dir: &state_dir,
    };
    let follow = |conn: &mut Db, now: i64| {
        with_claims(&state_dir, &board, |claims| {
            moves.follow(&reg, conn, &board, claims, &read, now);
        });
    };
    follow(&mut conn, NOW - 3600);
    assert_eq!(Moves::flag(&conn, "ABC-12").unwrap()["state"], "stuck");
    assert_eq!(Ticket::of(&conn, "ABC-12").step(), Some(Step::YourCall));
    asked.store(0, Ordering::SeqCst);
    let mut counts = Vec::new();
    for now in [NOW, NOW + 60, NOW + 15 * 60] {
        follow(&mut conn, now);
        counts.push(asked.load(Ordering::SeqCst));
    }
    assert_eq!(counts, [1, 1, 2]);
    assert_eq!(Ticket::of(&conn, "ABC-12").step(), Some(Step::YourCall));
    let _ = fs::remove_dir_all(&state_dir);
}

#[test]
fn a_dash_in_the_settings_is_a_row_with_no_status() {
    let config = json!({"tickets": {"jira_moves": {
        "hand": {"status": NONE, "how": "auto"},
        "merge": {"status": "Closed", "how": "ask"}
    }}});
    let (state_dir, _conn, _reg) = world("dash-row", &config);
    let rows = Moves {
        state_dir: &state_dir,
    }
    .rows();
    let row = |point: &str| {
        rows.iter()
            .find(|(name, _)| *name == point)
            .unwrap()
            .1
            .clone()
    };
    assert_eq!(row("hand"), (None, "auto".to_string()));
    assert_eq!(
        row("merge"),
        (Some("Closed".to_string()), "ask".to_string())
    );
}

#[test]
fn an_owed_move_keeps_its_note_and_asks_jira_nothing_while_the_pull_requests_cannot_be_read() {
    let (state_dir, mut conn, reg) = world("prs-unread", &json!({"me": "me"}));
    add_pr_as(&conn, 7, "PRJ-2", "merged", false);
    let read = json!({"rows": [issue_row("PRJ-2", "In Progress", "indeterminate", None)]});
    Read::keep(&mut conn, Arc::new(read.clone()));
    let moves = Moves {
        state_dir: &state_dir,
    };
    let follow = |conn: &mut Db, board: &MockTicketBoard| {
        with_claims(&state_dir, board, |claims| {
            moves.follow(&reg, conn, board, claims, &read, NOW)
        })
    };
    follow(&mut conn, &no_code_board("In Progress", "Story"));
    let asked = Moves::flag(&conn, "PRJ-2").unwrap();
    assert_eq!(asked["state"], "asked");

    for table in ["pictures", "serve"] {
        let gone = format!("{table}_gone");
        TestDb::rename_table(&state_dir.db(), table, &gone).unwrap();
        let (lines, logged) = prw_core::log::captured(|| follow(&mut conn, &quiet()));
        TestDb::rename_table(&state_dir.db(), &gone, table).unwrap();

        assert_eq!(lines, Vec::<String>::new());
        assert_eq!(
            Moves::flag(&conn, "PRJ-2").as_ref(),
            Some(&asked),
            "{table}"
        );
        assert_eq!(
            logged,
            [format!("moving tickets in Jira waits: the pull requests cannot be read: pr-watch.db: no such table: {table}")]
        );
    }
    let _ = fs::remove_dir_all(&state_dir);
}

#[test]
fn a_draft_prs_ticket_is_not_moved_while_the_pull_requests_cannot_be_read() {
    let (state_dir, mut conn, reg) = world("draft-unread", &json!({"me": "me"}));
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
    add_pr_as(&conn, 7, "PRJ-2", "waits_for_approval", true);
    let read = json!({"rows": [issue_row("PRJ-2", "In Progress", "indeterminate", None)]});
    Read::keep(&mut conn, Arc::new(read.clone()));
    TestDb::rename_table(&state_dir.db(), "pictures", "pictures_gone").unwrap();

    let mut board = no_code_board("In Progress", "Story");
    board.expect_move_ticket().times(0);
    let lines = with_claims(&state_dir, &board, |claims| {
        Moves {
            state_dir: &state_dir,
        }
        .follow(&reg, &mut conn, &board, claims, &read, NOW)
    });

    assert_eq!(lines, Vec::<String>::new());
    let _ = fs::remove_dir_all(&state_dir);
}

#[test]
fn unfinished_yielded_subtask_with_by_hand_moves_to_pending_never_closed() {
    let (state_dir, mut conn, reg) = world(
        "yield-unfinished",
        &json!({"me": "me", "tickets": {"auto_full": true}}),
    );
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
        &[StepEvent::Plan, StepEvent::Written, StepEvent::BuildIt],
    );
    let read = json!({"rows": [
        issue_row("PRJ-3", "In Progress", "indeterminate", Some("PRJ-9")),
        issue_row("PRJ-9", "In Progress", "indeterminate", None),
    ]});
    Read::keep(&mut conn, Arc::new(read.clone()));
    keep::Keep::on(&conn)
        .note_put(prw_jira::OWN, "PRJ-9 77", "1")
        .unwrap();

    let mut board = quiet();
    board.expect_me().returning(|| Ok(Person::default()));
    board.expect_site().returning(|| "https://jira.test".into());
    board.expect_check_login().returning(|| Ok(()));
    board
        .expect_read_ticket()
        .returning(|_, _| Ok(ticket_state("In Progress", "indeterminate", "Sub-task")));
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
            eq("21"),
        )
        .times(1)
        .returning(|_, _| Ok(()));
    board.expect_edit_comment().times(0);

    with_claims(&state_dir, &board, |claims| {
        claims
            .own(
                &reg,
                &mut conn,
                "PRJ-3",
                "session:t",
                "needs manual setup",
                NOW,
            )
            .unwrap();
        Moves {
            state_dir: &state_dir,
        }
        .follow(&reg, &mut conn, &board, claims, &read, NOW);
    });

    let _ = fs::remove_dir_all(&state_dir);
}
