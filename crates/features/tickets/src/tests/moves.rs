use std::fs;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex};

use mockall::predicate::eq;
use prw_core::claudelink::MockClaudeLink;
use prw_core::jira::Fail;
use prw_core::jirarest::{JiraRest, MockJiraRest};
use prw_core::keep;
use prw_core::notifier::MockNotifier;
use prw_core::programs::MockPrograms;
use prw_core::sessions::MockSessions;
use prw_core::statedir::StateDir;
use prw_core::store::{self, Connection};
use prw_core::table::{Registry, Who};
use prw_core::ticketboard::MockTicketBoard;
use prw_pr::engine::PR;
use prw_pr::picture::Picture;
use serde_json::{json, Value};

use super::Moves;
use crate::claims::Claims;
use crate::event::StepEvent;
use crate::read::Read;
use crate::standing::Slot;
use crate::step::{self, Step};
use crate::ticket::Ticket;

fn follow(
    moves: &Moves<'_>,
    reg: &Registry,
    conn: &mut Connection,
    jira: &dyn JiraRest,
    read: &Value,
    now: i64,
) -> Vec<String> {
    let sessions = MockSessions::new();
    let programs = MockPrograms::new();
    let claude = MockClaudeLink::new();
    let notifier = MockNotifier::new();
    let board = MockTicketBoard::new();
    let claims = Claims {
        state_dir: moves.state_dir,
        sessions: &sessions,
        programs: &programs,
        claude: &claude,
        notifier: &notifier,
        jira: Some(&board),
        git: None,
        branches: None,
        reads: None,
    };
    moves.follow(reg, conn, &board, jira, &claims, read, now)
}

fn answer(
    moves: &Moves<'_>,
    reg: &Registry,
    conn: &mut Connection,
    jira: Result<&dyn JiraRest, &Fail>,
    key: &str,
    point: &str,
    yes: bool,
) -> (bool, String) {
    let sessions = MockSessions::new();
    let programs = MockPrograms::new();
    let claude = MockClaudeLink::new();
    let notifier = MockNotifier::new();
    let board = MockTicketBoard::new();
    let claims = Claims {
        state_dir: moves.state_dir,
        sessions: &sessions,
        programs: &programs,
        claude: &claude,
        notifier: &notifier,
        jira: jira.is_ok().then_some(&board),
        git: None,
        branches: None,
        reads: None,
    };
    moves.answer(reg, conn, &board, jira, &claims, Slot { key, point }, yes)
}

static RUN: AtomicU32 = AtomicU32::new(0);
const NOW: i64 = 1_762_074_000;

fn world(name: &str, config: &Value) -> (StateDir, Connection, Registry) {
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

fn set_step(conn: &mut Connection, reg: &Registry, key: &str, events: &[StepEvent]) {
    for event in events {
        let who = if *event == StepEvent::BuildIt {
            Who::You
        } else if *event == StepEvent::Merged || *event == StepEvent::Delivered {
            Who::Check
        } else {
            Who::Session("t")
        };
        Ticket::of(conn, key)
            .advance((conn, reg), (*event, "test"), who, NOW)
            .unwrap();
    }
}

fn add_pr(conn: &Connection, number: u32, key: &str, state: &str) {
    let pr_key = format!("orders#{number}");
    let picture = Picture {
        mine: true,
        ticket: key.into(),
        merged: state == "merged",
        closed: state == "closed",
        ..Picture::default()
    };
    keep::Keep::on(conn)
        .put_picture(PR, &pr_key, NOW, &serde_json::to_string(&picture).unwrap())
        .unwrap();
    conn.execute(
        "INSERT OR REPLACE INTO states (tbl, key, state, version, since, by, why) VALUES (?1, ?2, ?3, 1, ?4, 'check', 'test')",
        rusqlite::params![PR, pr_key, state, NOW - 60],
    )
    .unwrap();
}

fn transition_list(items: &[(&str, &str, &str)]) -> Value {
    json!({"transitions": items.iter().map(|(id, name, cat)| {
        json!({"id": id, "name": name, "to": {"name": name, "statusCategory": {"key": cat}}})
    }).collect::<Vec<_>>()})
}

#[test]
fn reopen_moves_closed_ticket_and_refuses_open_or_missing_jira() {
    let (state_dir, _, _) = world("reopen", &json!({"me": "me"}));
    let missing = Fail::NoLogin("no login".into());
    assert!(Moves {
        state_dir: &state_dir
    }
    .reopen(Err(&missing), "PRJ-2")
    .is_err());

    let mut jira = MockJiraRest::new();
    jira.expect_get().returning(|path| {
        if path.ends_with("/transitions") {
            Ok(transition_list(&[("31", "Reopened", "new")]))
        } else {
            Ok(json!({"fields": {
                "status": {"name": "Closed", "statusCategory": {"key": "done"}},
                "issuetype": {"name": "Story"},
                "project": {"key": "PRJ"},
            }}))
        }
    });
    jira.expect_post()
        .with(
            eq("/rest/api/3/issue/PRJ-2/transitions"),
            eq(json!({"transition": {"id": "31"}})),
        )
        .times(1)
        .returning(|_, _| Ok(Value::Null));

    let said = Moves {
        state_dir: &state_dir,
    }
    .reopen(Ok(&jira), "PRJ-2")
    .unwrap();
    assert_eq!(said, "Moved to Reopened");

    let mut not_done = MockJiraRest::new();
    not_done.expect_get().returning(|_| {
        Ok(json!({"fields": {
            "status": {"name": "In Progress", "statusCategory": {"key": "indeterminate"}},
            "issuetype": {"name": "Story"},
            "project": {"key": "PRJ"},
        }}))
    });
    not_done.expect_post().times(0);
    let said = Moves {
        state_dir: &state_dir,
    }
    .reopen(Ok(&not_done), "PRJ-2")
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

    let posted = Arc::new(Mutex::new(Vec::<String>::new()));
    let posted_ref = Arc::clone(&posted);
    let mut jira = MockJiraRest::new();
    jira.expect_get().returning(|path| {
        if path.ends_with("/transitions") {
            Ok(transition_list(&[("11", "In Progress", "indeterminate")]))
        } else {
            Ok(json!({"fields": {
                "status": {"name": "To Do", "statusCategory": {"key": "new"}},
                "issuetype": {"name": "Sub-task"},
                "project": {"key": "PRJ"},
            }}))
        }
    });
    jira.expect_post().times(2).returning(move |path, _| {
        posted_ref.lock().unwrap().push(path.to_string());
        Ok(Value::Null)
    });

    let moves = Moves {
        state_dir: &state_dir,
    };
    follow(&moves, &reg, &mut conn, &jira, &read, NOW);
    let mut paths = posted.lock().unwrap().clone();
    paths.sort();
    assert_eq!(
        paths,
        [
            "/rest/api/3/issue/PRJ-1/transitions",
            "/rest/api/3/issue/PRJ-2/transitions",
        ]
    );

    let in_progress = json!({"rows": [
        issue_row("PRJ-1", "In Progress", "indeterminate", None),
        issue_row("PRJ-2", "In Progress", "indeterminate", Some("PRJ-1")),
    ]});
    let mut second = MockJiraRest::new();
    second.expect_get().returning(|_| {
        Ok(json!({"fields": {
            "status": {"name": "In Progress", "statusCategory": {"key": "indeterminate"}},
            "issuetype": {"name": "Sub-task"},
            "project": {"key": "PRJ"},
        }}))
    });
    second.expect_post().times(0);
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

    let mut jira = MockJiraRest::new();
    jira.expect_get().returning(|path| {
        if path.ends_with("/transitions") {
            Ok(transition_list(&[("11", "In Progress", "indeterminate")]))
        } else {
            Ok(json!({"fields": {
                "status": {"name": "To Do", "statusCategory": {"key": "new"}},
                "issuetype": {"name": "Sub-task"},
                "project": {"key": "PRJ"},
            }}))
        }
    });
    jira.expect_post()
        .with(
            eq("/rest/api/3/issue/PRJ-2/transitions"),
            eq(json!({"transition": {"id": "11"}})),
        )
        .times(1)
        .returning(|_, _| Ok(Value::Null));

    follow(
        &Moves {
            state_dir: &state_dir,
        },
        &reg,
        &mut conn,
        &jira,
        &read,
        NOW,
    );
    let _ = fs::remove_dir_all(&state_dir);
}

#[test]
fn with_the_start_row_at_a_dash_a_started_session_moves_nothing() {
    let config =
        json!({"me": "me", "tickets": {"jira_moves": {"start": {"status": "—", "how": "auto"}}}});
    let (state_dir, mut conn, reg) = world("start-dash", &config);
    set_step(&mut conn, &reg, "PRJ-2", &[StepEvent::Plan]);
    let read = json!({"rows": [issue_row("PRJ-2", "To Do", "new", None)]});

    let mut jira = MockJiraRest::new();
    jira.expect_post().times(0);

    follow(
        &Moves {
            state_dir: &state_dir,
        },
        &reg,
        &mut conn,
        &jira,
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
    let mut jira = MockJiraRest::new();
    jira.expect_get().returning(move |path| {
        if path.contains("?fields=status") {
            Ok(json!({"fields": {
                "status": {"name": "To Do", "statusCategory": {"key": "new"}},
                "issuetype": {"name": "Story"},
                "project": {"key": "PRJ"},
            }}))
        } else if path == "/rest/api/3/issue/PRJ-2/transitions" {
            if step_ref.fetch_add(1, Ordering::SeqCst) == 0 {
                Ok(transition_list(&[("11", "In Progress", "indeterminate")]))
            } else {
                Ok(transition_list(&[("21", "Pending", "indeterminate")]))
            }
        } else if path == "/rest/api/3/issue/PRJ-9/transitions" {
            Ok(transition_list(&[("21", "Pending", "indeterminate")]))
        } else {
            Ok(Value::Null)
        }
    });
    jira.expect_search().returning(|_| {
        Ok(json!({"issues": [{"key": "PRJ-9", "fields": {"status": {"name": "In Progress"}}}]}))
    });
    jira.expect_post().times(2).returning(move |_, body| {
        calls_ref
            .lock()
            .unwrap()
            .push(body["transition"]["id"].as_str().unwrap().to_string());
        Ok(Value::Null)
    });

    follow(
        &Moves {
            state_dir: &state_dir,
        },
        &reg,
        &mut conn,
        &jira,
        &read,
        NOW,
    );
    assert_eq!(*calls.lock().unwrap(), vec!["11", "21"]);
    let _ = fs::remove_dir_all(&state_dir);
}

fn blocked_world(name: &str) -> (StateDir, Connection, Registry, Value) {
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

fn blocked_jira(transitions: Vec<(&'static str, &'static str, &'static str)>) -> MockJiraRest {
    let mut jira = MockJiraRest::new();
    jira.expect_get().returning(move |path| {
        if path.ends_with("/transitions") {
            Ok(transition_list(&transitions))
        } else {
            Ok(json!({"fields": {
                "status": {"name": "Blocked", "statusCategory": {"key": "indeterminate"}},
                "issuetype": {"name": "Story"},
                "project": {"key": "PRJ"},
            }}))
        }
    });
    jira.expect_search()
        .returning(|_| Ok(json!({"issues": []})));
    jira
}

#[test]
fn no_way_goes_to_your_call_recovers_on_way_or_hand_move_and_not_now_gives_done() {
    let (state_dir, mut conn, reg, blocked_read) = blocked_world("your-call");
    let mut no_way = blocked_jira(vec![("31", "Closed", "done")]);
    no_way.expect_post().times(0);

    let moves = Moves {
        state_dir: &state_dir,
    };
    follow(&moves, &reg, &mut conn, &no_way, &blocked_read, NOW);
    assert_eq!(Ticket::of(&conn, "PRJ-2").step(), Some(Step::YourCall));
    let line = Moves::line(&conn, "PRJ-2", Some(Step::YourCall)).unwrap();
    assert_eq!(line["text"], "Jira has no way from Blocked to Pending.");
    assert_eq!(line["ask"]["point"], "hand");

    let mut has_way = blocked_jira(vec![("51", "Pending", "indeterminate")]);
    has_way.expect_post().times(0);
    follow(&moves, &reg, &mut conn, &has_way, &blocked_read, NOW + 60);
    assert_eq!(Ticket::of(&conn, "PRJ-2").step(), Some(Step::MovingJira));

    let mut moves_on_way = blocked_jira(vec![("51", "Pending", "indeterminate")]);
    moves_on_way
        .expect_post()
        .with(
            eq("/rest/api/3/issue/PRJ-2/transitions"),
            eq(json!({"transition": {"id": "51"}})),
        )
        .times(1)
        .returning(|_, _| Ok(Value::Null));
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
    let missing = Fail::NoLogin("unused".into());
    let (ok, _) = answer(
        &not_now_moves,
        &not_now_reg,
        &mut not_now_conn,
        Err(&missing),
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

    let mut silent = MockJiraRest::new();
    silent.expect_post().times(0);
    let moves = Moves {
        state_dir: &state_dir,
    };
    follow(&moves, &reg, &mut conn, &silent, &read, NOW);
    let line = Moves::line(&conn, "PRJ-2", Some(Step::Pr)).unwrap();
    assert_eq!(line["text"], "its PR opened. Move it to Pending?");
    assert_eq!(line["ask"]["point"], "pr");

    let mut jira = MockJiraRest::new();
    jira.expect_get().returning(|path| {
        if path.ends_with("/transitions") {
            Ok(transition_list(&[("21", "Pending", "indeterminate")]))
        } else {
            Ok(json!({"fields": {
                "status": {"name": "In Progress", "statusCategory": {"key": "indeterminate"}},
                "issuetype": {"name": "Story"},
                "project": {"key": "PRJ"},
            }}))
        }
    });
    jira.expect_post()
        .with(
            eq("/rest/api/3/issue/PRJ-2/transitions"),
            eq(json!({"transition": {"id": "21"}})),
        )
        .times(1)
        .returning(|_, _| Ok(Value::Null));

    let (ok, msg) = answer(&moves, &reg, &mut conn, Ok(&jira), "PRJ-2", "pr", true);
    assert!(ok, "{msg}");
    assert!(Moves::line(&conn, "PRJ-2", Some(Step::Pr)).is_none());
    let _ = fs::remove_dir_all(&state_dir);
}

#[test]
fn a_failed_move_is_one_line_in_errors_and_tried_again_at_the_next_check() {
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

    let mut failing = MockJiraRest::new();
    failing.expect_get().returning(|path| {
        if path.ends_with("/transitions") {
            Ok(transition_list(&[("21", "Pending", "indeterminate")]))
        } else {
            Ok(json!({"fields": {
                "status": {"name": "In Progress", "statusCategory": {"key": "indeterminate"}},
                "issuetype": {"name": "Story"},
                "project": {"key": "PRJ"},
            }}))
        }
    });
    failing.expect_post().times(1).returning(|_, _| {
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

    let mut good = MockJiraRest::new();
    good.expect_get().returning(|path| {
        if path.ends_with("/transitions") {
            Ok(transition_list(&[("21", "Pending", "indeterminate")]))
        } else {
            Ok(json!({"fields": {
                "status": {"name": "In Progress", "statusCategory": {"key": "indeterminate"}},
                "issuetype": {"name": "Story"},
                "project": {"key": "PRJ"},
            }}))
        }
    });
    good.expect_post()
        .with(
            eq("/rest/api/3/issue/PRJ-2/transitions"),
            eq(json!({"transition": {"id": "21"}})),
        )
        .times(1)
        .returning(|_, _| Ok(Value::Null));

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
        let mut jira = MockJiraRest::new();
        jira.expect_site()
            .return_const("https://j.test".to_string());
        jira.expect_get().returning(move |path| {
            if path.contains("/comment") {
                Ok(json!({"total": 1, "comments": [{"id": "7", "body": comment_body}]}))
            } else if path.ends_with("/transitions") {
                Ok(transition_list(&[
                    ("31", "Closed", "done"),
                    ("41", "Ready to Test", "indeterminate"),
                ]))
            } else {
                Ok(json!({"fields": {
                    "status": {"name": "Pending", "statusCategory": {"key": "indeterminate"}},
                    "issuetype": {"name": "Sub-task"},
                    "project": {"key": "PRJ"},
                }}))
            }
        });
        jira.expect_post()
            .with(
                eq("/rest/api/3/issue/PRJ-2/transitions"),
                eq(json!({"transition": {"id": expected_id}})),
            )
            .times(1)
            .returning(|_, _| Ok(Value::Null));

        follow(
            &Moves {
                state_dir: &state_dir,
            },
            &reg,
            &mut conn,
            &jira,
            &read,
            NOW,
        );
        let _ = fs::remove_dir_all(&state_dir);
    }
}

const CARRY_ASK: &str = "Close PRJ-3? Its by-hand checks go to its story's For QA.";

fn subtask_world(
    name: &str,
    config: &Value,
    plan: &str,
    parent: Option<&str>,
) -> (StateDir, Connection, Registry, Value) {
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

fn closing_jira(posts: usize, edits: Arc<Mutex<Vec<Value>>>) -> MockJiraRest {
    let mut jira = MockJiraRest::new();
    jira.expect_site().returning(|| "https://jira.test".into());
    jira.expect_get().returning(|path| {
        if path.ends_with("/transitions") {
            Ok(transition_list(&[
                ("21", "Pending", "indeterminate"),
                ("31", "Closed", "done"),
            ]))
        } else if path.contains("/comment") {
            Ok(json!({"total": 1, "comments": [{"id": "77", "body": {"type": "doc", "version": 1, "content": [
                {"type": "paragraph", "content": [{"type": "text", "text": "Status"}]},
                {"type": "heading", "attrs": {"level": 4}, "content": [{"type": "text", "text": "For QA"}]},
                {"type": "paragraph", "content": [{"type": "text", "text": "No: not yet"}]},
            ]}}]}))
        } else {
            Ok(json!({"fields": {
                "status": {"name": "In Review", "statusCategory": {"key": "indeterminate"}},
                "issuetype": {"name": "Sub-task"},
                "project": {"key": "PRJ"},
            }}))
        }
    });
    jira.expect_search()
        .returning(|_| Ok(json!({"issues": []})));
    jira.expect_post()
        .with(
            eq("/rest/api/3/issue/PRJ-3/transitions"),
            eq(json!({"transition": {"id": "31"}})),
        )
        .times(posts)
        .returning(|_, _| Ok(Value::Null));
    jira.expect_put().returning(move |path, body| {
        assert_eq!(path, "/rest/api/3/issue/PRJ-9/comment/77");
        edits.lock().unwrap().push(body.clone());
        Ok(Value::Null)
    });
    jira
}

fn carried(edits: &Arc<Mutex<Vec<Value>>>) -> Vec<String> {
    let nodes = edits.lock().unwrap().last().map_or(Vec::new(), |body| {
        body["body"]["content"]
            .as_array()
            .cloned()
            .unwrap_or_default()
    });
    nodes
        .iter()
        .filter_map(|node| node["content"][0]["text"].as_str())
        .filter(|text| text.starts_with("By hand ("))
        .map(str::to_string)
        .collect()
}

#[test]
fn a_merged_subtask_with_a_part_by_hand_is_asked_to_close_not_moved_to_pending() {
    let (state_dir, mut conn, reg, read) = subtask_world(
        "carry-ask",
        &json!({"me": "me"}),
        "# PRJ-3\n\nBy hand: run the nightly job\n",
        Some("PRJ-9"),
    );
    let edits = Arc::new(Mutex::new(Vec::new()));
    let jira = closing_jira(0, Arc::clone(&edits));
    let moves = Moves {
        state_dir: &state_dir,
    };
    follow(&moves, &reg, &mut conn, &jira, &read, NOW);
    let line = Moves::line(&conn, "PRJ-3", Some(Step::MovingJira)).unwrap();
    assert_eq!(line["text"], CARRY_ASK);
    assert_eq!(line["ask"]["carry"], true);
    assert!(edits.lock().unwrap().is_empty());
    let _ = fs::remove_dir_all(&state_dir);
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
    let jira = closing_jira(1, Arc::clone(&edits));
    let moves = Moves {
        state_dir: &state_dir,
    };
    follow(&moves, &reg, &mut conn, &jira, &read, NOW);
    let (ok, msg) = answer(&moves, &reg, &mut conn, Ok(&jira), "PRJ-3", "hand", true);
    assert!(ok, "{msg}");
    assert_eq!(
        carried(&edits),
        vec!["By hand (PRJ-3): run the nightly job"]
    );
    assert!(keep::Keep::on(&conn)
        .note_get(prw_core::door::LEFT_BY_HAND, "PRJ-3")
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
    let jira = closing_jira(0, Arc::clone(&edits));
    let moves = Moves {
        state_dir: &state_dir,
    };
    follow(&moves, &reg, &mut conn, &jira, &read, NOW);
    let (ok, _) = answer(&moves, &reg, &mut conn, Ok(&jira), "PRJ-3", "hand", false);
    assert!(ok);
    follow(&moves, &reg, &mut conn, &jira, &read, NOW + 60);
    let asked = Moves::line(&conn, "PRJ-3", Some(Step::MovingJira));
    assert!(asked.is_none_or(|line| line["ask"]["carry"] != true));
    assert!(edits.lock().unwrap().is_empty());
    let kept = keep::Keep::on(&conn)
        .note_get(prw_core::door::LEFT_BY_HAND, "PRJ-3")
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
        let claude = MockClaudeLink::new();
        let notifier = MockNotifier::new();
        Claims {
            state_dir: &state_dir,
            sessions: &sessions,
            programs: &programs,
            claude: &claude,
            notifier: &notifier,
            jira: None,
            git: None,
            branches: None,
            reads: None,
        }
        .own(&reg, &mut conn, "PRJ-3", "PR Watch", "check by hand", NOW)
        .unwrap();
    }
    let mut jira = closing_jira(0, Arc::new(Mutex::new(Vec::new())));
    jira.checkpoint();
    jira.expect_site().returning(|| "https://jira.test".into());
    jira.expect_get().returning(|path| {
        if path.ends_with("/transitions") {
            Ok(transition_list(&[("21", "Pending", "indeterminate")]))
        } else {
            Ok(json!({"fields": {
                "status": {"name": "In Review", "statusCategory": {"key": "indeterminate"}},
                "issuetype": {"name": "Story"},
                "project": {"key": "PRJ"},
            }}))
        }
    });
    jira.expect_search()
        .returning(|_| Ok(json!({"issues": []})));
    jira.expect_post()
        .with(
            eq("/rest/api/3/issue/PRJ-3/transitions"),
            eq(json!({"transition": {"id": "21"}})),
        )
        .times(1)
        .returning(|_, _| Ok(Value::Null));
    jira.expect_put().times(0);
    follow(
        &Moves {
            state_dir: &state_dir,
        },
        &reg,
        &mut conn,
        &jira,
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
    let jira = closing_jira(1, Arc::clone(&edits));
    follow(
        &Moves {
            state_dir: &state_dir,
        },
        &reg,
        &mut conn,
        &jira,
        &read,
        NOW,
    );
    assert_eq!(
        carried(&edits),
        vec!["By hand (PRJ-3): run the nightly job"]
    );
    assert!(keep::Keep::on(&conn)
        .note_get(prw_core::door::LEFT_BY_HAND, "PRJ-3")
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
    let jira = closing_jira(1, Arc::clone(&edits));
    follow(
        &Moves {
            state_dir: &state_dir,
        },
        &reg,
        &mut conn,
        &jira,
        &read,
        NOW,
    );
    assert!(edits.lock().unwrap().is_empty());
    let _ = fs::remove_dir_all(&state_dir);
}

fn steps_done_world(
    name: &str,
    status: &str,
    category: &str,
) -> (StateDir, Connection, Registry, Value) {
    let (state_dir, mut conn, reg) =
        world(name, &json!({"me": "me", "tickets": {"auto_full": true}}));
    let work = state_dir.ticket_work("PRJ-3");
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
    let claude = MockClaudeLink::new();
    let notifier = MockNotifier::new();
    let claims = Claims {
        state_dir: &state_dir,
        sessions: &sessions,
        programs: &programs,
        claude: &claude,
        notifier: &notifier,
        jira: None,
        git: None,
        branches: None,
        reads: None,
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
    let jira = closing_jira(1, Arc::new(Mutex::new(Vec::new())));
    follow(
        &Moves {
            state_dir: &state_dir,
        },
        &reg,
        &mut conn,
        &jira,
        &read,
        NOW,
    );
    let plan = crate::plan::Plan::of(&state_dir, "PRJ-3");
    let said = crate::say::OwnerLine {
        state_dir: &state_dir,
        key: "PRJ-3",
        plan: &plan,
        prs: &[],
    }
    .of(&conn);
    assert_ne!(said["owner"], "You:", "{said}");
    assert_eq!(said["say"], "its steps are done.");
    let _ = fs::remove_dir_all(&state_dir);

    let (state_dir, mut conn, reg, read) = steps_done_world("steps-at", "Closed", "done");
    let mut jira = MockJiraRest::new();
    jira.expect_site().returning(|| "https://jira.test".into());
    jira.expect_get().returning(|_| {
        Ok(json!({"fields": {
            "status": {"name": "Closed", "statusCategory": {"key": "done"}},
            "issuetype": {"name": "Sub-task"},
            "project": {"key": "PRJ"},
        }}))
    });
    jira.expect_search()
        .returning(|_| Ok(json!({"issues": []})));
    jira.expect_post().times(0);
    jira.expect_put().times(0);
    follow(
        &Moves {
            state_dir: &state_dir,
        },
        &reg,
        &mut conn,
        &jira,
        &read,
        NOW,
    );
    let _ = fs::remove_dir_all(&state_dir);
}
