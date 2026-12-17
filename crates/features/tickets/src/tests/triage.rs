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

static RUN: AtomicU32 = AtomicU32::new(0);
const NOW: i64 = 1_762_074_000;

fn world(name: &str) -> (StateDir, Db) {
    let dir = std::env::temp_dir().join(format!(
        "prw-triage-{}-{}-{name}",
        std::process::id(),
        RUN.fetch_add(1, Ordering::SeqCst)
    ));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    let state_dir = StateDir::new(dir);
    let conn = store::open(&state_dir.db()).unwrap();
    (state_dir, conn)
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
        "descriptionDoc": null,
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
        "descriptionDoc": null,
    })
}

fn data(family: &[Value]) -> Value {
    json!({"meId": "me-id", "rows": [story()], "family": family})
}

#[test]
fn an_untouched_storys_unassigned_subtasks_are_sorted_once_and_yours_is_assigned_with_one_put() {
    let (state_dir, mut conn) = world("once");
    let rules = state_dir.join("instructions");
    fs::create_dir_all(&rules).unwrap();
    fs::write(
        rules.join("list.json"),
        r#"{"items": [{"id": 1, "where": "", "kind": "text", "value": "team"}]}"#,
    )
    .unwrap();
    fs::write(rules.join("team.md"), "Pipeline subtasks are devops'\n").unwrap();

    let read = data(&[sub("PRJ-11", ""), sub("PRJ-12", ""), sub("PRJ-13", "Ana")]);
    let mut claude = MockProvider::new();
    claude
        .expect_turn()
        .times(1)
        .withf(|turn| {
            turn.prompt.contains("Pipeline subtasks are devops'")
                && turn.prompt.matches("- PRJ-13:").count() == 1
        })
        .returning(|_| {
            Ok(
                r#"Sorted: {"PRJ-11": {"for": "you", "who": "", "after": []},
                "PRJ-12": {"for": "other", "who": "devops", "after": ["PRJ-11", "PRJ-99"]}}"#
                    .into(),
            )
        });

    let mut board = MockTicketBoard::new();
    board
        .expect_read_ticket()
        .with(
            eq("PRJ-11".parse::<prw_types::TicketKey>().unwrap()),
            eq(TicketScope::Assignee),
        )
        .returning(|_, _| Ok(Ticket::stub("PRJ-11".parse().unwrap())));
    board
        .expect_assign_ticket()
        .with(
            eq("PRJ-11".parse::<prw_types::TicketKey>().unwrap()),
            eq("me-id".parse::<prw_types::AccountId>().unwrap()),
        )
        .times(1)
        .returning(|_, _| Ok(()));

    let notifier = MockNotifier::new();
    Triage::follow(
        &state_dir, &mut conn, &board, &claude, &notifier, &read, NOW,
    );
    assert_eq!(
        Triage::words(&conn, &TicketPrs::read(&conn), &read)["PRJ-12"],
        "For devops"
    );
    assert_eq!(Triage::after(&conn)["PRJ-12"], vec!["PRJ-11".to_string()]);

    Triage::follow(
        &state_dir,
        &mut conn,
        &board,
        &claude,
        &notifier,
        &read,
        NOW + 60,
    );
    let _ = fs::remove_dir_all(&state_dir);
}

#[test]
fn a_subtask_jira_says_someone_has_by_now_is_not_assigned_and_a_story_with_a_pr_is_not_sorted() {
    let (state_dir, mut conn) = world("taken");
    let read = data(&[sub("PRJ-11", "")]);

    let mut claude = MockProvider::new();
    claude
        .expect_turn()
        .times(1)
        .returning(|_| Ok(r#"{"PRJ-11": {"for": "you"}}"#.into()));
    let mut board = MockTicketBoard::new();
    board.expect_read_ticket().returning(|_, _| {
        Ok(Ticket::from_rest(
            &json!({"key": "PRJ-11", "fields": {"assignee": {"accountId": "ana-id"}}}),
            None,
            &[],
            false,
        )
        .unwrap())
    });
    board.expect_assign_ticket().times(0);

    let notifier = MockNotifier::new();
    Triage::follow(
        &state_dir, &mut conn, &board, &claude, &notifier, &read, NOW,
    );
    let _ = fs::remove_dir_all(&state_dir);

    let (state_dir, mut conn) = world("with-pr");
    let picture = Picture {
        mine: true,
        ticket: "PRJ-1".parse().ok(),
        ..Picture::default()
    };
    keep::Keep::on(&conn)
        .put_picture(
            PR,
            "orders#40",
            NOW,
            &serde_json::to_string(&picture).unwrap(),
        )
        .unwrap();
    let mut no_claude = MockProvider::new();
    no_claude.expect_turn().times(0);
    let mut no_board = MockTicketBoard::new();
    no_board.expect_assign_ticket().times(0);

    let notifier = MockNotifier::new();
    Triage::follow(
        &state_dir, &mut conn, &no_board, &no_claude, &notifier, &read, NOW,
    );
    let _ = fs::remove_dir_all(&state_dir);
}

#[test]
fn a_pr_that_arrives_while_the_turn_sorts_keeps_the_subtask_unassigned() {
    for mine in [true, false] {
        let (state_dir, mut conn) = world("pr-in-turn");
        let read = data(&[sub("PRJ-11", "")]);
        let db = state_dir.db();
        let mut claude = MockProvider::new();
        claude.expect_turn().times(1).returning(move |_| {
            let picture = Picture {
                mine,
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
        let mut board = MockTicketBoard::new();
        board.expect_read_ticket().times(0);
        board.expect_assign_ticket().times(0);

        let lines = Triage::follow(
            &state_dir,
            &mut conn,
            &board,
            &claude,
            &MockNotifier::new(),
            &read,
            NOW,
        );
        assert_eq!(lines, ["PRJ-1: sorted its subtasks: PRJ-11 for you"]);
        let _ = fs::remove_dir_all(&state_dir);
    }
}

#[test]
fn an_answer_that_does_not_read_is_unsure_and_a_failed_write_is_in_errors_and_tried_again() {
    let (state_dir, mut conn) = world("unsure");
    let read = data(&[sub("PRJ-11", ""), sub("PRJ-12", "")]);

    let mut claude = MockProvider::new();
    claude
        .expect_turn()
        .times(1)
        .returning(|_| Ok(r#"{"PRJ-11": {"for": "you"}, "PRJ-12": {"for": "maybe"}}"#.into()));
    let mut board = MockTicketBoard::new();
    board
        .expect_read_ticket()
        .returning(|_, _| Ok(Ticket::stub("PRJ-11".parse().unwrap())));
    board
        .expect_assign_ticket()
        .with(
            eq("PRJ-11".parse::<prw_types::TicketKey>().unwrap()),
            eq("me-id".parse::<prw_types::AccountId>().unwrap()),
        )
        .times(2)
        .returning(|_, _| {
            Err(Fail::Failed {
                status: Some(500),
                line: "server error".into(),
            })
        });

    let notifier = MockNotifier::new();
    Triage::follow(
        &state_dir, &mut conn, &board, &claude, &notifier, &read, NOW,
    );
    assert_eq!(
        Triage::words(&conn, &TicketPrs::read(&conn), &read)["PRJ-12"],
        "Unsure if yours: assign it in Jira if it is"
    );
    let errors = prw_errors::Record::list(&conn, false).unwrap();
    assert_eq!(errors.len(), 1);
    assert_eq!(
        errors[0].message,
        "My tickets' sorting of a story's subtasks failed"
    );

    Triage::follow(
        &state_dir,
        &mut conn,
        &board,
        &claude,
        &notifier,
        &read,
        NOW + 60,
    );
    let _ = fs::remove_dir_all(&state_dir);
}

#[cfg(unix)]
#[test]
fn triage_sort_uses_only_signed_in_provider_when_cli_is_unset() {
    use std::os::unix::fs::PermissionsExt;

    let (state_dir, mut conn) = world("agy-only-sort");
    let bin = state_dir.join("bin");
    fs::create_dir_all(&bin).unwrap();
    let fake_agy = bin.join("agy");
    fs::write(&fake_agy, "#!/bin/sh\necho 'Gemini 4 Neon'\n").unwrap();
    fs::set_permissions(&fake_agy, fs::Permissions::from_mode(0o755)).unwrap();

    let prev_path = std::env::var_os("PATH");
    let prev_places = std::env::var_os("PRW_PLACES");
    std::env::set_var("PATH", &bin);
    std::env::set_var("PRW_PLACES", &bin);
    prw_core::cli::providers::Providers::clear_cache();

    let read = data(&[sub("PRJ-11", "")]);
    let mut claude = MockProvider::new();
    claude.expect_turn().times(1).returning(|turn| {
        assert_eq!(turn.cli, prw_core::cli::Cli::Agy);
        Ok(r#"{"PRJ-11": {"for": "you"}}"#.into())
    });
    let mut board = MockTicketBoard::new();
    board.expect_read_ticket().returning(|_, _| {
        Ok(Ticket::from_rest(
            &json!({"key": "PRJ-11", "fields": {"assignee": {"accountId": "me-id"}}}),
            None,
            &[],
            false,
        )
        .unwrap())
    });

    Triage::follow(
        &state_dir,
        &mut conn,
        &board,
        &claude,
        &prw_core::notifier::MockNotifier::new(),
        &read,
        NOW,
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
    let mut claude = MockProvider::new();
    claude
        .expect_turn()
        .times(1)
        .withf(|turn| {
            turn.cli == prw_core::cli::Cli::Claude
                && turn.flags.model == "fable"
                && turn.flags.effort == "high"
        })
        .returning(|_| Ok(r#"{"PRJ-21": {"for": "unsure", "who": "", "after": []}}"#.into()));
    let board = MockTicketBoard::new();
    Triage::follow(
        &state_dir,
        &mut conn,
        &board,
        &claude,
        &prw_core::notifier::MockNotifier::new(),
        &read,
        NOW,
    );

    keep::Keep::on(&conn)
        .note_put("plan-until", "claude", &(NOW + 3600).to_string())
        .unwrap();
    let read2 = data(&[sub("PRJ-22", "")]);
    let mut claude2 = MockProvider::new();
    claude2
        .expect_turn()
        .times(1)
        .withf(|turn| turn.cli == prw_core::cli::Cli::Agy)
        .returning(|_| Ok(r#"{"PRJ-22": {"for": "unsure", "who": "", "after": []}}"#.into()));
    Triage::follow(
        &state_dir,
        &mut conn,
        &board,
        &claude2,
        &prw_core::notifier::MockNotifier::new(),
        &read2,
        NOW,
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

#[test]
fn the_sorting_prompt_names_the_storys_ticket_folder_and_the_turn_may_read_the_tickets() {
    let (state_dir, mut conn) = world("ticket-folder");
    let tickets = state_dir.join("acme-tickets");
    let folder = tickets.join("orders").join("PRJ-1");
    fs::create_dir_all(&folder).unwrap();
    fs::write(folder.join("WORK.md"), "notes\n").unwrap();
    fs::write(
        state_dir.config(),
        json!({"tickets_dir": tickets.display().to_string()}).to_string(),
    )
    .unwrap();
    let read = data(&[sub("PRJ-11", "")]);
    let mut claude = MockProvider::new();
    let (named, given) = (folder.display().to_string(), tickets.clone());
    claude
        .expect_turn()
        .times(1)
        .withf(move |turn| turn.prompt.contains(&named) && turn.reads == [given.clone()])
        .returning(|_| Ok(r#"{"PRJ-11": {"for": "other", "who": "devops"}}"#.into()));

    Triage::follow(
        &state_dir,
        &mut conn,
        &MockTicketBoard::new(),
        &claude,
        &MockNotifier::new(),
        &read,
        NOW,
    );

    assert_eq!(
        Triage::words(&conn, &TicketPrs::read(&conn), &read)["PRJ-11"],
        "For devops"
    );
    let _ = fs::remove_dir_all(&state_dir);
}
