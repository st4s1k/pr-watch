use std::fs;
use std::sync::atomic::{AtomicU32, Ordering};

use mockall::predicate::eq;
use prw_core::cli::provider::MockProvider;
use prw_core::jira::ticket::Ticket;
use prw_core::jira::Fail;
use prw_core::notifier::MockNotifier;
use prw_core::ticketboard::{MockTicketBoard, TicketScope};
use prw_pr::engine::PR;
use prw_pr::picture::Picture;
use prw_store::keep;
use prw_store::store::{self, Db};
use prw_types::statedir::StateDir;
use serde_json::{json, Value};

use super::Triage;
use crate::prs::TicketPrs;
use prw_types::fresh_dir;

static RUN: AtomicU32 = AtomicU32::new(0);
const NOW: i64 = 1_762_074_000;

fn world(name: &str) -> (StateDir, Db) {
    let dir = fresh_dir(&format!(
        "prw-triage-{}-{name}",
        RUN.fetch_add(1, Ordering::SeqCst)
    ));
    let state_dir = StateDir::new(dir);
    let conn = store::open(&state_dir.db()).unwrap();
    (state_dir, conn)
}

fn doc(text: &str) -> Value {
    json!({"type": "doc", "version": 1, "content": [{"type": "paragraph", "content": [{"type": "text", "text": text}]}]})
}

fn story() -> Value {
    json!({
        "key": "PRJ-1",
        "title": "Add the gift flag to orders",
        "status": "To Do",
        "category": "new",
        "subtask": false,
        "mine": true,
        "assignee": "Me",
        "descriptionDoc": doc("Story details"),
    })
}

fn sub(key: &str, assignee: &str) -> Value {
    json!({
        "key": key,
        "title": "A part",
        "status": "To Do",
        "category": "new",
        "subtask": true,
        "mine": false,
        "assignee": assignee,
        "parent": {"key": "PRJ-1", "title": "Add the gift flag to orders"},
        "descriptionDoc": doc("Subtask details"),
    })
}

fn data(family: &[Value]) -> Value {
    json!({"meId": "me-id", "rows": [story()], "family": family})
}

fn follow_with(
    state_dir: &StateDir,
    conn: &mut Db,
    read: &Value,
    setup_claude: impl FnOnce(&mut MockProvider),
    setup_board: impl FnOnce(&mut MockTicketBoard),
) -> Vec<String> {
    let mut claude = MockProvider::new();
    setup_claude(&mut claude);
    let mut board = MockTicketBoard::new();
    setup_board(&mut board);
    let notifier = MockNotifier::new();
    Triage::follow(state_dir, conn, &board, &claude, &notifier, read, NOW)
}

#[test]
fn follow_wires_sort_assign_pr_gate_folder_reads_and_error_retry() {
    let (state_dir, mut conn) = world("once");
    let rules = state_dir.join("instructions");
    fs::create_dir_all(&rules).unwrap();
    fs::write(
        rules.join("list.json"),
        r#"{"items": [{"id": 1, "where": "", "kind": "text", "value": "team"}]}"#,
    )
    .unwrap();
    fs::write(rules.join("team.md"), "Pipeline subtasks are devops'\n").unwrap();
    let tickets = state_dir.join("acme-tickets");
    let folder = tickets.join("orders").join("PRJ-1");
    fs::create_dir_all(&folder).unwrap();
    fs::write(
        state_dir.config(),
        json!({"tickets_dir": tickets.display().to_string()}).to_string(),
    )
    .unwrap();
    let read = data(&[sub("PRJ-11", ""), sub("PRJ-12", ""), sub("PRJ-13", "Ana")]);
    let (named, given) = (folder.display().to_string(), tickets.clone());
    follow_with(
        &state_dir,
        &mut conn,
        &read,
        |claude| {
            claude
                .expect_turn()
                .times(1)
                .withf(move |turn| {
                    turn.prompt.contains("Pipeline subtasks are devops'")
                        && turn.prompt.contains(&named)
                        && turn.prompt.contains("Story details")
                        && turn.prompt.contains("Subtask details")
                        && turn.reads == [given.clone()]
                        && turn.prompt.matches("- PRJ-13:").count() == 1
                })
                .returning(|_| {
                    Ok(r#"{"PRJ-11": {"for": "you", "who": "", "after": []},
                        "PRJ-12": {"for": "other", "who": "devops", "after": ["PRJ-11"]}}"#
                        .into())
                });
        },
        |board| {
            board
                .expect_read_ticket()
                .with(
                    eq("PRJ-11".parse::<prw_types::TicketKey>().unwrap()),
                    eq(TicketScope::Assignee),
                )
                .returning(|_, _| Ok(Ticket::stub("PRJ-11".parse().unwrap())));
            board
                .expect_assign_ticket()
                .times(1)
                .returning(|_, _| Ok(()));
        },
    );
    assert_eq!(
        Triage::words(&conn, &TicketPrs::read(&conn), &read)["PRJ-12"],
        "For devops"
    );
    assert_eq!(Triage::after(&conn)["PRJ-12"], ["PRJ-11"]);
    follow_with(
        &state_dir,
        &mut conn,
        &read,
        |c| {
            c.expect_turn().times(0);
        },
        |_| {},
    );
    let _ = fs::remove_dir_all(&state_dir);
}

#[test]
fn follow_skips_assign_when_pr_arrives_during_turn() {
    let (state_dir, mut conn) = world("pr-arrives");
    let read = data(&[sub("PRJ-11", "")]);
    let db = state_dir.db();
    let lines = follow_with(
        &state_dir,
        &mut conn,
        &read,
        |claude| {
            claude.expect_turn().times(1).returning(move |_| {
                let picture = Picture {
                    mine: false,
                    author: "ana".into(),
                    ticket: "PRJ-11".parse().ok(),
                    ..Picture::default()
                };
                keep::Keep::on(&store::open(&db).unwrap())
                    .put_picture(
                        PR,
                        "orders#41",
                        NOW,
                        &serde_json::to_string(&picture).unwrap(),
                    )
                    .unwrap();
                Ok(r#"{"PRJ-11": {"for": "you"}}"#.into())
            });
        },
        |board| {
            board.expect_read_ticket().times(0);
            board.expect_assign_ticket().times(0);
        },
    );
    assert_eq!(lines, ["PRJ-1: sorted its subtasks: PRJ-11 for you"]);
    let _ = fs::remove_dir_all(&state_dir);
}

#[test]
fn follow_marks_unsure_and_records_assign_write_error() {
    let (state_dir, mut conn) = world("unsure-retry");
    let read = data(&[sub("PRJ-11", ""), sub("PRJ-12", "")]);
    follow_with(
        &state_dir,
        &mut conn,
        &read,
        |claude| {
            claude.expect_turn().times(1).returning(|_| {
                Ok(r#"{"PRJ-11": {"for": "you"}, "PRJ-12": {"for": "maybe"}}"#.into())
            });
        },
        |board| {
            board
                .expect_read_ticket()
                .returning(|_, _| Ok(Ticket::stub("PRJ-11".parse().unwrap())));
            board.expect_assign_ticket().times(1).returning(|_, _| {
                Err(Fail::Failed {
                    status: Some(500),
                    line: "server error".into(),
                })
            });
        },
    );
    assert_eq!(
        Triage::words(&conn, &TicketPrs::read(&conn), &read)["PRJ-12"],
        "Unsure if yours: assign it in Jira if it is"
    );
    assert_eq!(prw_errors::Record::list(&conn, false).unwrap().len(), 1);
    let _ = fs::remove_dir_all(&state_dir);
}

#[test]
fn a_check_whose_sort_takes_long_ends_at_once() {
    let (state_dir, mut conn) = world("long-sort");
    let read = data(&[sub("PRJ-11", "")]);
    let (release, held) = std::sync::mpsc::channel::<()>();
    let mut claude = MockProvider::new();
    claude.expect_turn().times(1).returning(move |_| {
        held.recv().ok();
        Ok(r#"{"PRJ-11": {"for": "you"}}"#.into())
    });
    let mut board = MockTicketBoard::new();
    board.expect_read_ticket().times(0);
    let notifier = MockNotifier::new();
    let (done, ended) = std::sync::mpsc::channel();
    std::thread::scope(|scope| {
        let conn = &mut conn;
        let (state_dir, read, board, claude, notifier) =
            (&state_dir, &read, &board, &claude, &notifier);
        scope.spawn(move || {
            let began = std::time::Instant::now();
            let lines = Triage::follow(state_dir, conn, board, claude, notifier, read, NOW);
            done.send((lines, began.elapsed())).ok();
        });
        let got = ended.recv_timeout(std::time::Duration::from_secs(10));
        release.send(()).ok();
        let (lines, took) = got.expect("the follow still waits for the sorting turn");
        eprintln!("the follow took {took:?}");
        assert!(lines.is_empty());
    });
    assert!(Triage::after(&conn).is_empty());
    let _ = fs::remove_dir_all(&state_dir);
}

#[cfg(unix)]
#[test]
fn triage_applies_plan_rule_model_effort_and_falls_back_on_usage_hold() {
    use std::os::unix::fs::PermissionsExt;

    let (state_dir, mut conn) = world("rule-and-fallback");
    let bin = state_dir.join("bin");
    fs::create_dir_all(&bin).unwrap();
    let fake_agy = bin.join("agy");
    fs::write(
        &fake_agy,
        "#!/bin/sh\nif [ \"$1\" = \"usage\" ]; then\n  echo '{\"command\":{\"data\":{\"groups\":[{\"name\":\"Gemini Models\",\"description\":\"\",\"buckets\":[{\"id\":\"g-5h\",\"name\":\"5h\",\"window\":\"5h\",\"remaining_fraction\":0.9,\"reset_time\":\"\"}]}]}}}'\nelse\n  echo 'gemini-4-neon  Gemini 4 Neon'\nfi\n",
    )
    .unwrap();
    fs::set_permissions(&fake_agy, fs::Permissions::from_mode(0o755)).unwrap();
    let fake_claude = bin.join("claude");
    fs::write(&fake_claude, "#!/bin/sh\necho '{\"loggedIn\":true}'\n").unwrap();
    fs::set_permissions(&fake_claude, fs::Permissions::from_mode(0o755)).unwrap();

    let prev_path = std::env::var_os("PATH");
    let prev_places = std::env::var_os("PRW_PLACES");
    std::env::set_var("PATH", &bin);
    std::env::set_var("PRW_PLACES", &bin);
    prw_core::cli::providers::Providers::clear_cache();

    fs::write(
        state_dir.config(),
        r#"{"sessions":{"cli":"claude","usage_fallback":true,"provider_rules":[{"session":"plan","cli":"claude","model":"fable","effort":"high"}]}}"#,
    )
    .unwrap();
    let read = data(&[sub("PRJ-21", "")]);
    follow_with(
        &state_dir,
        &mut conn,
        &read,
        |claude| {
            claude
                .expect_turn()
                .times(1)
                .withf(|turn| {
                    turn.cli == prw_core::cli::Cli::Claude
                        && turn.flags.model == "fable"
                        && turn.flags.effort == "high"
                })
                .returning(|_| {
                    Ok(r#"{"PRJ-21": {"for": "unsure", "who": "", "after": []}}"#.into())
                });
        },
        |_| {},
    );
    keep::Keep::on(&conn)
        .note_put("plan-until", "claude", &(NOW + 3600).to_string())
        .unwrap();
    let read2 = data(&[sub("PRJ-22", "")]);
    follow_with(
        &state_dir,
        &mut conn,
        &read2,
        |claude| {
            claude
                .expect_turn()
                .times(1)
                .withf(|turn| turn.cli == prw_core::cli::Cli::Agy)
                .returning(|_| {
                    Ok(r#"{"PRJ-22": {"for": "unsure", "who": "", "after": []}}"#.into())
                });
        },
        |_| {},
    );

    match prev_path {
        Some(v) => std::env::set_var("PATH", v),
        None => std::env::remove_var("PATH"),
    }
    match prev_places {
        Some(v) => std::env::set_var("PRW_PLACES", v),
        None => std::env::remove_var("PRW_PLACES"),
    }
    prw_core::cli::providers::Providers::clear_cache();
    let _ = fs::remove_dir_all(&state_dir);
}
