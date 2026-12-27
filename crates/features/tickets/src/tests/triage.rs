use std::fs;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{mpsc, Arc};
use std::time::Duration;

use mockall::predicate::eq;
use prw_core::cli::provider::MockProvider;
use prw_core::jira::ticket::Ticket;
use prw_core::jira::Fail;
use prw_core::notifier::MockNotifier;
use prw_core::ticketboard::{MockTicketBoard, TicketScope};
use prw_core::TurnError;
use prw_pr::engine::PR;
use prw_pr::picture::Picture;
use prw_store::keep;
use prw_store::store::{self, Db};
use prw_store::testhelp::TestDb;
use prw_types::statedir::StateDir;
use serde_json::{json, Value};

use super::{Triage, TriageParts};
use crate::prs::TicketPrs;
use crate::runparts::RunParts;
use crate::sorting::Sorting;
use crate::ticketrun::TicketRun;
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

#[derive(Clone, Copy)]
enum Door {
    Follow,
    App,
    Last,
}

struct Sorter {
    claude: Arc<MockProvider>,
    sorting: Sorting,
    notifier: MockNotifier,
}

impl Sorter {
    fn new(setup_claude: impl FnOnce(&mut MockProvider)) -> Sorter {
        let mut claude = MockProvider::new();
        setup_claude(&mut claude);
        let claude = Arc::new(claude);
        Sorter {
            sorting: Sorting::new(Arc::clone(&claude) as _),
            claude,
            notifier: MockNotifier::new(),
        }
    }

    fn check(
        &self,
        state_dir: &StateDir,
        conn: &mut Db,
        read: &Value,
        setup_board: impl FnOnce(&mut MockTicketBoard),
    ) -> Vec<String> {
        self.through(state_dir, conn, read, Door::Follow, setup_board)
    }

    fn through(
        &self,
        state_dir: &StateDir,
        conn: &mut Db,
        read: &Value,
        door: Door,
        setup_board: impl FnOnce(&mut MockTicketBoard),
    ) -> Vec<String> {
        let mut board = MockTicketBoard::new();
        setup_board(&mut board);
        let held = RunParts::new();
        let run = TicketRun {
            claude: &*self.claude,
            sorting: &self.sorting,
            notifier: &self.notifier,
            ..held.run(state_dir, Some(&board))
        };
        match door {
            Door::Follow => {
                let parts = TriageParts {
                    state_dir,
                    claude: &*self.claude,
                    notifier: &self.notifier,
                    sorting: &self.sorting,
                };
                Triage::follow(&parts, conn, &board, read, NOW)
            }
            Door::App => {
                let shelf = prw_pr::pictureshelf::PictureShelf::new();
                Triage::follow_on(&run, conn, &board, read, NOW, &shelf)
            }
            Door::Last => Triage::finish_on(&run, conn, &board, read, NOW),
        }
    }

    fn two_checks(
        &self,
        state_dir: &StateDir,
        conn: &mut Db,
        read: &Value,
        setup_board: impl FnOnce(&mut MockTicketBoard),
    ) -> Vec<String> {
        let started = self.check(state_dir, conn, read, |_| {});
        assert!(started.is_empty(), "{started:?}");
        assert!(self.sorting.busy());
        self.sorting.settle();
        self.check(state_dir, conn, read, setup_board)
    }
}

fn sorted_lines(lines: &[String]) -> usize {
    lines
        .iter()
        .filter(|line| line.contains(": sorted its subtasks: "))
        .count()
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
    let (named, given) = (folder.display().to_string(), folder.clone());
    let sorter = Sorter::new(|claude| {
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
                    && turn.name == "PR Watch · sorting subtasks"
                    && turn.limit == Duration::from_secs(180)
            })
            .returning(|_| {
                Ok(r#"{"PRJ-11": {"for": "you", "who": "", "after": []},
                    "PRJ-12": {"for": "other", "who": "devops", "after": ["PRJ-11"]}}"#
                    .into())
            });
    });
    let lines = sorter.two_checks(&state_dir, &mut conn, &read, |board| {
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
                mockall::predicate::always(),
            )
            .times(1)
            .returning(|_, _| Ok(()));
    });
    assert!(
        lines.contains(&"PRJ-11: assigned to you".to_string()),
        "{lines:?}"
    );
    assert_eq!(sorted_lines(&lines), 1, "{lines:?}");
    assert_eq!(Triage::kept(&conn)["PRJ-11"]["for"], "you");
    assert_eq!(Triage::kept(&conn)["PRJ-12"]["who"], "devops");
    assert_eq!(
        Triage::words(&conn, &TicketPrs::read(&conn), &read)["PRJ-12"],
        "For devops"
    );
    assert_eq!(Triage::after(&conn)["PRJ-12"], ["PRJ-11"]);
    assert!(!sorter.sorting.busy());
    let later = sorter.check(&state_dir, &mut conn, &read, |board| {
        board.expect_read_ticket().times(0);
        board.expect_assign_ticket().times(0);
    });
    assert_eq!(sorted_lines(&later), 0, "{later:?}");
    assert!(!sorter.sorting.busy());
    let _ = fs::remove_dir_all(&state_dir);
}

#[test]
fn follow_skips_assign_when_pr_arrives_during_turn() {
    let (state_dir, mut conn) = world("pr-arrives");
    let read = data(&[sub("PRJ-11", "")]);
    let db = state_dir.db();
    let sorter = Sorter::new(|claude| {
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
    });
    let lines = sorter.two_checks(&state_dir, &mut conn, &read, |board| {
        board.expect_read_ticket().times(0);
        board.expect_assign_ticket().times(0);
    });
    assert_eq!(lines, ["PRJ-1: sorted its subtasks: PRJ-11 for you"]);
    assert_eq!(Triage::kept(&conn)["PRJ-11"]["for"], "you");
    let _ = fs::remove_dir_all(&state_dir);
}

#[test]
fn follow_marks_unsure_and_records_assign_write_error() {
    let (state_dir, mut conn) = world("unsure-retry");
    let read = data(&[sub("PRJ-11", ""), sub("PRJ-12", "")]);
    let sorter = Sorter::new(|claude| {
        claude
            .expect_turn()
            .times(1)
            .returning(|_| Ok(r#"{"PRJ-11": {"for": "you"}, "PRJ-12": {"for": "maybe"}}"#.into()));
    });
    sorter.two_checks(&state_dir, &mut conn, &read, |board| {
        board
            .expect_read_ticket()
            .returning(|_, _| Ok(Ticket::stub("PRJ-11".parse().unwrap())));
        board.expect_assign_ticket().times(1).returning(|_, _| {
            Err(Fail::Failed {
                status: Some(500),
                line: "server error".into(),
            })
        });
    });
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
    let (release, held) = mpsc::sync_channel::<()>(1);
    let sorter = Sorter::new(|claude| {
        claude.expect_turn().times(1).returning(move |_| {
            held.recv().ok();
            Ok(r#"{"PRJ-11": {"for": "you"}}"#.into())
        });
    });
    let lines = sorter.check(&state_dir, &mut conn, &read, |board| {
        board.expect_read_ticket().times(0);
    });
    assert!(lines.is_empty(), "{lines:?}");
    assert!(sorter.sorting.busy());
    assert_eq!(Triage::kept(&conn), json!({}));
    assert!(Triage::after(&conn).is_empty());
    release.send(()).unwrap();
    sorter.sorting.settle();
    let _ = fs::remove_dir_all(&state_dir);
}

#[test]
fn a_failed_sort_keeps_the_old_order_and_is_asked_again() {
    let (state_dir, mut conn) = world("failed-sort");
    let read = data(&[sub("PRJ-11", ""), sub("PRJ-12", "")]);
    let before = json!({"PRJ-11": {"for": "other", "who": "devops", "after": ["PRJ-12"], "at": "2026-11-01T10:00:00Z"}});
    keep::Keep::on(&conn)
        .serve_put("tickets-triage", &before.to_string())
        .unwrap();
    let calls = Arc::new(AtomicU32::new(0));
    let counted = Arc::clone(&calls);
    let sorter = Sorter::new(|claude| {
        claude
            .expect_turn()
            .times(3)
            .withf(|turn| turn.prompt.contains("- PRJ-12:"))
            .returning(move |_| match counted.fetch_add(1, Ordering::SeqCst) {
                0 => Err(TurnError::Said("the model is busy".into())),
                _ => Ok("  ".into()),
            });
    });
    let warning = |conn: &Db| {
        let records = prw_errors::Record::list(conn, false).unwrap();
        assert_eq!(records.len(), 1, "{records:?}");
        let one = &records[0];
        assert_eq!(
            one.message,
            "My tickets' sorting of a story's subtasks failed"
        );
        assert_eq!(
            one.fix_hint.as_deref(),
            Some("My tickets sorts again at the next read of Jira.")
        );
        one.detail.clone().unwrap_or_default()
    };
    let failed = sorter.two_checks(&state_dir, &mut conn, &read, |_| {});
    assert_eq!(sorted_lines(&failed), 0, "{failed:?}");
    assert_eq!(Triage::kept(&conn), before);
    assert_eq!(Triage::after(&conn)["PRJ-11"], ["PRJ-12"]);
    assert_eq!(warning(&conn), "the model is busy");
    assert!(sorter.sorting.busy());
    sorter.sorting.settle();
    let empty = sorter.check(&state_dir, &mut conn, &read, |_| {});
    assert_eq!(sorted_lines(&empty), 0, "{empty:?}");
    assert_eq!(Triage::kept(&conn), before);
    assert_eq!(
        warning(&conn),
        "PRJ-1: the sorting turn gave no answer; it is asked again later"
    );
    assert!(sorter.sorting.busy());
    sorter.sorting.settle();
    assert_eq!(calls.load(Ordering::SeqCst), 3);
    let _ = fs::remove_dir_all(&state_dir);
}

#[test]
fn a_failed_sorts_warning_stays_open_while_its_retry_runs() {
    let (state_dir, mut conn) = world("retry-runs");
    let read = data(&[sub("PRJ-11", "")]);
    let (release, held) = mpsc::sync_channel::<()>(1);
    let calls = Arc::new(AtomicU32::new(0));
    let counted = Arc::clone(&calls);
    let sorter = Sorter::new(|claude| {
        claude.expect_turn().times(2).returning(move |_| {
            if counted.fetch_add(1, Ordering::SeqCst) == 0 {
                return Err(TurnError::Said("the model is busy".into()));
            }
            held.recv().ok();
            Ok(r#"{"PRJ-11": {"for": "unsure"}}"#.into())
        });
    });
    let open = |conn: &Db| prw_errors::Record::list(conn, false).unwrap().len();
    sorter.two_checks(&state_dir, &mut conn, &read, |_| {});
    assert_eq!(open(&conn), 1);
    assert!(sorter.sorting.busy());
    let meanwhile = sorter.check(&state_dir, &mut conn, &read, |_| {});
    assert!(meanwhile.is_empty(), "{meanwhile:?}");
    assert_eq!(
        open(&conn),
        1,
        "the warning was marked fixed before the retry answered"
    );
    release.send(()).unwrap();
    sorter.sorting.settle();
    let answered = sorter.check(&state_dir, &mut conn, &read, |_| {});
    assert_eq!(answered, ["PRJ-1: sorted its subtasks: PRJ-11 unsure"]);
    assert_eq!(open(&conn), 0);
    assert_eq!(calls.load(Ordering::SeqCst), 2);
    let _ = fs::remove_dir_all(&state_dir);
}

#[test]
fn one_sorting_turn_at_a_time() {
    let (state_dir, mut conn) = world("one-turn");
    let read = data(&[sub("PRJ-11", "")]);
    let (release, held) = mpsc::sync_channel::<()>(1);
    let (entered, came) = mpsc::sync_channel::<()>(1);
    let calls = Arc::new(AtomicU32::new(0));
    let counted = Arc::clone(&calls);
    let sorter = Sorter::new(|claude| {
        claude.expect_turn().returning(move |_| {
            counted.fetch_add(1, Ordering::SeqCst);
            entered.send(()).ok();
            held.recv().ok();
            Ok(r#"{"PRJ-11": {"for": "unsure"}}"#.into())
        });
    });
    let first = sorter.check(&state_dir, &mut conn, &read, |_| {});
    came.recv().unwrap();
    let second = sorter.check(&state_dir, &mut conn, &read, |_| {});
    assert!(
        first.is_empty() && second.is_empty(),
        "{first:?} {second:?}"
    );
    assert!(sorter.sorting.busy());
    release.send(()).unwrap();
    sorter.sorting.settle();
    let third = sorter.check(&state_dir, &mut conn, &read, |_| {});
    assert_eq!(third, ["PRJ-1: sorted its subtasks: PRJ-11 unsure"]);
    sorter.sorting.settle();
    assert!(!sorter.sorting.busy());
    assert_eq!(calls.load(Ordering::SeqCst), 1);
    let _ = fs::remove_dir_all(&state_dir);
}

#[test]
fn a_check_with_no_next_check_uses_the_answer_it_waited_for() {
    let (state_dir, mut conn) = world("last-check");
    let read = data(&[sub("PRJ-11", ""), sub("PRJ-12", "")]);
    let sorter = Sorter::new(|claude| {
        claude.expect_turn().times(1).returning(|_| {
            Ok(r#"{"PRJ-11": {"for": "you", "after": []},
                "PRJ-12": {"for": "other", "who": "devops", "after": ["PRJ-11"]}}"#
                .into())
        });
    });
    let started = sorter.through(&state_dir, &mut conn, &read, Door::App, |_| {});
    assert!(started.is_empty(), "{started:?}");
    assert!(sorter.sorting.busy());
    sorter.sorting.settle();
    let lines = sorter.through(&state_dir, &mut conn, &read, Door::Last, |board| {
        board
            .expect_read_ticket()
            .times(1)
            .returning(|_, _| Ok(Ticket::stub("PRJ-11".parse().unwrap())));
        board
            .expect_assign_ticket()
            .with(
                eq("PRJ-11".parse::<prw_types::TicketKey>().unwrap()),
                mockall::predicate::always(),
            )
            .times(1)
            .returning(|_, _| Ok(()));
    });
    assert_eq!(sorted_lines(&lines), 1, "{lines:?}");
    assert!(
        lines.contains(&"PRJ-11: assigned to you".to_string()),
        "{lines:?}"
    );
    assert_eq!(Triage::kept(&conn)["PRJ-11"]["for"], "you");
    assert_eq!(Triage::kept(&conn)["PRJ-12"]["who"], "devops");
    assert_eq!(Triage::after(&conn)["PRJ-12"], ["PRJ-11"]);
    assert!(!sorter.sorting.busy());
    assert!(prw_errors::Record::list(&conn, false).unwrap().is_empty());
    let _ = fs::remove_dir_all(&state_dir);
}

#[test]
fn a_check_with_no_next_check_starts_no_second_turn() {
    let (state_dir, mut conn) = world("last-check-two-stories");
    let mut second = story();
    second["key"] = json!("PRJ-2");
    let mut other = sub("PRJ-21", "");
    other["parent"] = json!({"key": "PRJ-2", "title": "Add the gift flag to orders"});
    let read =
        json!({"meId": "me-id", "rows": [story(), second], "family": [sub("PRJ-11", ""), other]});
    let calls = Arc::new(AtomicU32::new(0));
    let counted = Arc::clone(&calls);
    let sorter = Sorter::new(|claude| {
        claude.expect_turn().returning(move |turn| {
            counted.fetch_add(1, Ordering::SeqCst);
            Ok(if turn.prompt.contains("- PRJ-11:") {
                r#"{"PRJ-11": {"for": "unsure"}}"#.into()
            } else {
                r#"{"PRJ-21": {"for": "unsure"}}"#.into()
            })
        });
    });
    sorter.through(&state_dir, &mut conn, &read, Door::App, |_| {});
    sorter.sorting.settle();
    let lines = sorter.through(&state_dir, &mut conn, &read, Door::Last, |_| {});
    assert_eq!(sorted_lines(&lines), 1, "{lines:?}");
    assert!(!sorter.sorting.busy());
    assert_eq!(calls.load(Ordering::SeqCst), 1);
    sorter.through(&state_dir, &mut conn, &read, Door::App, |_| {});
    assert!(
        sorter.sorting.busy(),
        "the app's follow starts the next turn"
    );
    sorter.sorting.settle();
    assert_eq!(calls.load(Ordering::SeqCst), 2);
    let _ = fs::remove_dir_all(&state_dir);
}

#[test]
fn a_check_with_no_next_check_warns_of_a_failed_sort_and_starts_no_retry() {
    let (state_dir, mut conn) = world("last-check-failed");
    let read = data(&[sub("PRJ-11", "")]);
    let sorter = Sorter::new(|claude| {
        claude
            .expect_turn()
            .times(1)
            .returning(|_| Err(TurnError::Said("the model is busy".into())));
    });
    sorter.through(&state_dir, &mut conn, &read, Door::App, |_| {});
    sorter.sorting.settle();
    let lines = sorter.through(&state_dir, &mut conn, &read, Door::Last, |_| {});
    assert_eq!(sorted_lines(&lines), 0, "{lines:?}");
    assert_eq!(Triage::kept(&conn), json!({}));
    let records = prw_errors::Record::list(&conn, false).unwrap();
    assert_eq!(records.len(), 1, "{records:?}");
    assert_eq!(
        records[0].message,
        "My tickets' sorting of a story's subtasks failed"
    );
    assert_eq!(records[0].detail.as_deref(), Some("the model is busy"));
    assert_eq!(
        records[0].fix_hint.as_deref(),
        Some("My tickets sorts again at the next read of Jira.")
    );
    assert!(!sorter.sorting.busy());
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
    let sorter = Sorter::new(|claude| {
        claude
            .expect_turn()
            .times(1)
            .withf(|turn| {
                turn.cli == prw_core::cli::Cli::Claude
                    && turn.flags.model == "fable"
                    && turn.flags.effort == "high"
            })
            .returning(|_| Ok(r#"{"PRJ-21": {"for": "unsure", "who": "", "after": []}}"#.into()));
        claude
            .expect_turn()
            .times(1)
            .withf(|turn| turn.cli == prw_core::cli::Cli::Agy)
            .returning(|_| Ok(r#"{"PRJ-22": {"for": "unsure", "who": "", "after": []}}"#.into()));
    });
    let read = data(&[sub("PRJ-21", "")]);
    let first = sorter.two_checks(&state_dir, &mut conn, &read, |_| {});
    assert_eq!(first, ["PRJ-1: sorted its subtasks: PRJ-21 unsure"]);
    keep::Keep::on(&conn)
        .note_put("plan-until", "claude", &(NOW + 3600).to_string())
        .unwrap();
    let read2 = data(&[sub("PRJ-22", "")]);
    let second = sorter.two_checks(&state_dir, &mut conn, &read2, |_| {});
    assert_eq!(second, ["PRJ-1: sorted its subtasks: PRJ-22 unsure"]);
    fs::write(
        state_dir.config(),
        r#"{"sessions":{"cli":"claude","usage_fallback":false,"provider_rules":[{"session":"plan","cli":"claude","model":"fable","effort":"high"}]}}"#,
    )
    .unwrap();
    let read3 = data(&[sub("PRJ-23", "")]);
    let held = sorter.check(&state_dir, &mut conn, &read3, |_| {});
    assert!(held.is_empty(), "{held:?}");
    assert!(!sorter.sorting.busy());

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
fn a_story_whose_claim_cannot_be_read_is_not_sorted_and_neither_is_any_while_the_read_fails() {
    use prw_store::testhelp::TestDb;

    let (state_dir, conn) = world("claim-unread");
    let story = story();
    let sorted = || Triage::stories(&conn, &TicketPrs::default(), &[&story]).len();
    assert_eq!(sorted(), 1, "free before");

    TestDb::rename_table(&state_dir.db(), "serve", "serve_gone").unwrap();
    let unread = sorted();
    TestDb::rename_table(&state_dir.db(), "serve_gone", "serve").unwrap();
    assert_eq!(unread, 0, "the read failed");

    keep::Keep::on(&conn)
        .note_put(prw_store::claimed::NOTE, "PRJ-1", "not json")
        .unwrap();
    assert_eq!(sorted(), 0, "the note is damaged");
}

#[test]
fn a_story_with_a_subtask_in_progress_is_left_out_of_sorting() {
    let (_state_dir, conn) = world("sub-in-progress");
    let busy = story();
    let mut busy_sub = sub("PRJ-11", "");
    busy_sub["category"] = json!(crate::read::PROGRESS);
    let mut clean = story();
    clean["key"] = json!("PRJ-2");
    let mut clean_sub = sub("PRJ-21", "");
    clean_sub["parent"]["key"] = json!("PRJ-2");

    let found = Triage::stories(
        &conn,
        &TicketPrs::default(),
        &[&busy, &busy_sub, &clean, &clean_sub],
    );
    let keys: Vec<&str> = found.iter().map(|s| s.key).collect();
    assert_eq!(keys, ["PRJ-2"]);
}

#[test]
fn subtasks_with_an_open_pr_are_not_sorted_nor_assigned_while_the_pull_requests_cannot_be_read() {
    let (state_dir, mut conn) = world("prs-unread");
    let read = data(&[sub("PRJ-11", ""), sub("PRJ-12", "")]);
    for (ticket, pr) in [("PRJ-11", "orders#41"), ("PRJ-12", "orders#42")] {
        let picture = Picture {
            mine: true,
            ticket: ticket.parse().ok(),
            ..Picture::default()
        };
        keep::Keep::on(&conn)
            .put_picture(PR, pr, NOW, &serde_json::to_string(&picture).unwrap())
            .unwrap();
    }
    Triage::put(&mut conn, &json!({"PRJ-11": {"for": "you"}}));
    let sorter = Sorter::new(|claude| {
        claude.expect_turn().returning(|_| Ok("{}".into()));
    });

    TestDb::rename_table(&state_dir.db(), "pictures", "pictures_gone").unwrap();
    let assigned = Arc::new(AtomicU32::new(0));
    let assigns = Arc::clone(&assigned);
    let (lines, logged) = prw_core::log::captured(|| {
        sorter.check(&state_dir, &mut conn, &read, |board| {
            board
                .expect_read_ticket()
                .returning(|key, _| Ok(Ticket::stub(key.clone())));
            board.expect_assign_ticket().returning(move |_, _| {
                assigns.fetch_add(1, Ordering::SeqCst);
                Ok(())
            });
        })
    });

    assert!(!sorter.sorting.busy(), "sorted");
    assert_eq!(assigned.load(Ordering::SeqCst), 0, "assigned");
    assert_eq!(lines, Vec::<String>::new());
    assert_eq!(
        logged,
        ["sorting subtasks waits: the pull requests cannot be read: pr-watch.db: no such table: pictures"]
    );
    let _ = fs::remove_dir_all(&state_dir);
}

#[test]
fn triage_sorts_two_unstarted_subtasks_under_a_started_story_without_changing_story_step() {
    let (state_dir, mut conn) = world("started-story");
    let mut reg = prw_store::registry::Registry::default();
    crate::step::register(&mut reg);
    for (event, by) in [
        ("plan", "session:API-10-plan"),
        ("written", "session:API-10-plan"),
        ("build_it", "you"),
        ("test", "session:API-10-build"),
        ("pr_opened", "session:API-10-build"),
    ] {
        prw_store::door::Call {
            tbl: crate::flow::TABLE,
            key: "API-10",
            event,
            by,
            version: None,
            why: Some(event),
            job_kind: None,
        }
        .send(&mut conn, &reg, NOW)
        .unwrap();
    }
    assert_eq!(
        crate::ticket::Ticket::of(&conn, "API-10").step(),
        Some(crate::step::Step::Pr)
    );
    let head = json!({
        "key": "API-10",
        "title": "Add export endpoint",
        "status": "In Progress",
        "category": "indeterminate",
        "subtask": false,
        "mine": true,
        "assignee": "Me",
        "descriptionDoc": doc("Story details"),
    });
    let mk_sub = |key: &str| {
        json!({
            "key": key,
            "title": format!("Part {key}"),
            "status": "To Do",
            "category": "new",
            "subtask": true,
            "mine": true,
            "assignee": "Me",
            "parent": {"key": "API-10", "title": "Add export endpoint"},
            "descriptionDoc": doc("Subtask details"),
        })
    };
    let read = json!({
        "meId": "me-id",
        "rows": [head, mk_sub("API-11"), mk_sub("API-12")],
        "family": []
    });
    let sorter = Sorter::new(|claude| {
        claude
            .expect_turn()
            .times(1)
            .withf(|turn| turn.prompt.contains("- API-11:") && turn.prompt.contains("- API-12:"))
            .returning(|_| {
                Ok(
                    r#"{"API-11": {"for": "you", "who": "", "after": ["API-12"]},
                    "API-12": {"for": "you", "who": "", "after": []}}"#
                        .into(),
                )
            });
    });
    let lines = sorter.two_checks(&state_dir, &mut conn, &read, |board| {
        board.expect_read_ticket().times(0);
        board.expect_assign_ticket().times(0);
    });
    assert_eq!(sorted_lines(&lines), 1, "{lines:?}");
    assert_eq!(Triage::after(&conn)["API-11"], ["API-12"]);
    assert_eq!(
        crate::ticket::Ticket::of(&conn, "API-10").step(),
        Some(crate::step::Step::Pr)
    );
    let _ = fs::remove_dir_all(&state_dir);
}

#[test]
fn sort_turn_uses_scratch_folder_and_only_story_notes_dir_in_reads() {
    let (state_dir, mut conn) = world("isolated-sort");
    let tickets = state_dir.join("acme-tickets");
    let story_dir = tickets.join("orders").join("PRJ-1");
    let sibling_dir = tickets.join("orders").join("PRJ-2");
    fs::create_dir_all(&story_dir).unwrap();
    fs::create_dir_all(&sibling_dir).unwrap();
    fs::write(
        state_dir.config(),
        json!({"tickets_dir": tickets.display().to_string()}).to_string(),
    )
    .unwrap();
    let read = data(&[sub("PRJ-11", "")]);
    let state_path = state_dir.to_path_buf();
    let expected_story = story_dir.clone();
    let sorter = Sorter::new(|claude| {
        claude
            .expect_turn()
            .times(1)
            .withf(move |turn| {
                turn.folder != state_path.as_path()
                    && turn.reads == [expected_story.clone()]
                    && !turn.no_tools
            })
            .returning(|_| Ok(r#"{"PRJ-11": {"for": "unsure", "who": "", "after": []}}"#.into()));
    });
    sorter.two_checks(&state_dir, &mut conn, &read, |_| {});

    let (state_dir2, mut conn2) = world("isolated-sort-no-notes");
    let state_path2 = state_dir2.to_path_buf();
    let sorter2 = Sorter::new(|claude| {
        claude
            .expect_turn()
            .times(1)
            .withf(move |turn| {
                turn.folder != state_path2.as_path() && turn.reads.is_empty() && turn.no_tools
            })
            .returning(|_| Ok(r#"{"PRJ-11": {"for": "unsure", "who": "", "after": []}}"#.into()));
    });
    sorter2.two_checks(&state_dir2, &mut conn2, &read, |_| {});
    let _ = fs::remove_dir_all(&state_dir);
    let _ = fs::remove_dir_all(&state_dir2);
}
