use prw_core::cli::provider::MockProvider;
use prw_core::jira::ticket::{IssueType, Person, Ticket, TicketList, TicketStatus};
use prw_core::notifier::MockNotifier;
use prw_core::programs::MockPrograms;
use prw_core::sessions::MockSessions;
use prw_core::ticketboard::MockTicketBoard;
use prw_errors::Record;
use prw_types::statedir::StateDir;
use serde_json::json;

use super::*;
use crate::step::Step;
use prw_types::fresh_dir;

mod unmoved;

fn with_check_mocks<R>(
    state_dir: &StateDir,
    now: i64,
    setup: impl FnOnce(&mut MockSessions, &mut MockPrograms),
    run: impl FnOnce(&Check<'_>) -> R,
) -> R {
    let mut sessions = MockSessions::new();
    let mut programs = MockPrograms::new();
    setup(&mut sessions, &mut programs);
    let claude = MockProvider::new();
    let notifier = MockNotifier::new();
    let check = Check {
        run: &crate::ticketrun::TicketRun {
            state_dir,
            sessions: &sessions,
            programs: &programs,
            claude: &claude,
            sorting: &crate::runparts::RunParts::sorting(),
            notifier: &notifier,
            jira: None,
            git: None,
            branches: None,
            reads: None,
        },
        now,
    };
    run(&check)
}

fn with_check_sessions<R>(
    state_dir: &StateDir,
    now: i64,
    setup: impl FnOnce(&mut MockSessions),
    run: impl FnOnce(&Check<'_>) -> R,
) -> R {
    with_check_mocks(state_dir, now, |sessions, _| setup(sessions), run)
}

fn with_check<R>(state_dir: &StateDir, now: i64, run: impl FnOnce(&Check<'_>) -> R) -> R {
    with_check_sessions(state_dir, now, |_| {}, run)
}

fn run_as_the_app_does(
    check: &Check<'_>,
    reg: &Registry,
    conn: &mut Db,
    board: &dyn TicketBoard,
) -> JiraStep {
    let prefetched = match Check::login_for_round(board) {
        Err(stop) => stop,
        Ok(()) => Check::fetch_for_round(
            check.run.state_dir,
            Check::read_kept(conn),
            board,
            None,
            None,
            check.now,
        ),
    };
    check.run_with(
        reg,
        conn,
        board,
        RoundContext {
            prefetched,
            branches: None,
            pictures: None,
        },
    )
}

pub(crate) fn mock_board() -> MockTicketBoard {
    MockTicketBoard::new()
}

#[test]
fn run_wires_skipped_login_failed_read_and_drops_old_owes() {
    let path = std::env::temp_dir().join(format!("prw-check-skip-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&path);
    let state_dir = StateDir::new(&path);
    let mut conn = prw_store::store::open(&state_dir.join("pr-watch.db")).unwrap();
    let now = 1_000_000_000;
    let owes = |id: &str, at: i64| {
        let note = json!({"at": at, "keys": ["PRJ-2"], "from": 0}).to_string();
        prw_store::keep::Keep::on(&conn)
            .note_put("owes", id, &note)
            .unwrap();
    };
    owes("PRJ-2-orders-build", now - 30 * clock::DAY - 1);
    owes("PRJ-3-orders-build", now - 29 * clock::DAY);

    let mut board = mock_board();
    let calls = std::sync::atomic::AtomicU32::new(0);
    board.expect_check_login().returning(move || {
        if calls.fetch_add(1, std::sync::atomic::Ordering::SeqCst) == 0 {
            Err(Fail::NoSite("any".into()))
        } else {
            Ok(())
        }
    });
    board
        .expect_site()
        .return_const("https://j.test".to_string());
    board.expect_all_statuses().returning(|| Ok(Vec::new()));
    board.expect_me().returning(|| {
        Ok(Person {
            account_id: "me".parse().ok(),
            display_name: "Me".into(),
            ..Person::default()
        })
    });
    board.expect_my_tickets().returning(|_| {
        Err(Fail::Failed {
            status: None,
            line: "Jira's search answered with no list of issues".into(),
        })
    });

    let skipped = with_check(&state_dir, now, |check| {
        run_as_the_app_does(check, &Registry::default(), &mut conn, &board)
    });
    assert_eq!(skipped.summary, "not set up");
    let kept: Vec<String> = prw_store::keep::Keep::on(&conn)
        .notes("owes")
        .unwrap()
        .into_iter()
        .map(|(id, _)| id)
        .collect();
    assert_eq!(kept, ["PRJ-3-orders-build"]);

    let failed = with_check(&state_dir, now, |check| {
        run_as_the_app_does(check, &Registry::default(), &mut conn, &board)
    });
    assert_eq!(failed.state, "failed");
    assert!(failed.lines[0].0.contains("no list of issues"));
    assert_eq!(Record::list(&conn, false).unwrap().len(), 1);
    let _ = std::fs::remove_dir_all(&path);
}

#[test]
fn fetch_now_reads_jira_without_writing_and_apply_fetched_saves_and_closes_done_questions() {
    let dir = fresh_dir("prw-check-fetch-now");
    let state_dir = StateDir::new(&dir);
    let mut conn = prw_store::store::open(&state_dir.db()).unwrap();
    let now = 1_762_074_000;
    crate::question::Question::add(
        &mut conn,
        "PRJ-9",
        &crate::question::NewQuestion {
            role: "architect",
            blocks: "none",
            parts: &json!({"title": "Old note"}),
            pr: None,
            decision: None,
            note: true,
        },
        100,
    )
    .unwrap();

    let mut board = mock_board();
    board.expect_check_login().returning(|| Ok(()));
    board
        .expect_site()
        .return_const("https://j.test".to_string());
    board.expect_all_statuses().returning(|| {
        Ok(vec![prw_core::jira::metadata::StatusSpec {
            id: "1".into(),
            name: "Ready for QA".into(),
            category: "In Progress".into(),
        }])
    });
    board.expect_me().returning(|| {
        Ok(Person {
            account_id: "me".parse().ok(),
            display_name: "Me".into(),
            ..Person::default()
        })
    });
    board.expect_my_tickets().returning(|_| {
        let mut ticket = Ticket::stub("PRJ-9".parse().unwrap());
        ticket.summary = "Closed".into();
        ticket.issue_type = IssueType {
            name: "Story".into(),
            subtask: false,
        };
        ticket.status = TicketStatus {
            name: "Done".into(),
            category: "done".into(),
        };
        Ok(TicketList {
            tickets: vec![ticket],
            ..TicketList::default()
        })
    });
    board.expect_subtasks_of().returning(|_| Ok(Vec::new()));
    board
        .expect_descriptions()
        .returning(|_| Ok(std::collections::HashMap::new()));

    let kept = Check::read_kept(&conn);
    assert!(!Check::is_young(&kept, now));
    with_check(&state_dir, now, |check| {
        let fetched = check.fetch_now(kept, &board).expect("fetched");
        assert_eq!(Read::kept(&conn)["rows"], Value::Null);
        Check::apply_fetched_at(check.run.state_dir, check.now, &mut conn, fetched);
    });

    let saved = Check::read_kept(&conn);
    assert!(Check::is_young(&saved, now + 5));
    assert_eq!(Read::kept(&conn)["rows"][0]["key"], "PRJ-9");
    assert_eq!(Testing::kept(&conn)["names"][0], "Ready for QA");
    assert_eq!(
        crate::question::Question::all(&conn, "PRJ-9")[0]["decided"],
        json!("Ticket closed in Jira")
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn round_me_calls_myself_once_across_reads_and_again_next_round() {
    use prw_core::ticketboard::RoundMe;

    let mut board = mock_board();
    board.expect_me().times(2).returning(|| {
        Ok(Person {
            account_id: "me-id".parse().ok(),
            display_name: "Me".into(),
            ..Person::default()
        })
    });
    board
        .expect_site()
        .return_const("https://j.test".to_string());
    board.expect_my_tickets().returning(|_| {
        Ok(TicketList {
            tickets: Vec::new(),
            has_sprints: false,
        })
    });

    let round_one = RoundMe::new();
    let p1 = round_one.get(&board).unwrap();
    assert_eq!(p1.display_name, "Me");
    let data = Read::fetch_with(
        &board,
        std::sync::Arc::new(Value::Null),
        1_000_000,
        &Testing::default(),
        Some(&round_one),
    )
    .unwrap()
    .whole();
    assert_eq!(data["me"], "Me");

    let round_two = RoundMe::new();
    let p2 = round_two.get(&board).unwrap();
    assert_eq!(p2.display_name, "Me");
}

#[cfg(unix)]
#[test]
fn handover_limited_logs_failure_once_per_session_and_why_leaving_old_live() {
    use std::os::unix::fs::PermissionsExt;

    use prw_core::cli::Cli;
    use prw_core::config::Settings;
    use prw_core::session::StartError;
    use prw_sessions::record::Claim;
    use prw_sessions::Session;

    let dir = fresh_dir("prw-check-handover-fail");
    let state_dir = StateDir::new(dir.join("state"));
    std::fs::create_dir_all(&state_dir).unwrap();
    Settings::put(
        &state_dir,
        &["sessions", "usage_fallback"],
        serde_json::json!(true),
    )
    .unwrap();
    let mut conn = prw_store::store::open(&state_dir.db()).unwrap();

    let bin = dir.join("bin");
    std::fs::create_dir_all(&bin).unwrap();
    let agy = bin.join("agy");
    std::fs::write(&agy, "#!/bin/sh\necho 'Gemini 4 Neon'\n").unwrap();
    std::fs::set_permissions(&agy, std::fs::Permissions::from_mode(0o755)).unwrap();
    let prev_path = std::env::var_os("PATH");
    let prev_places = std::env::var_os("PRW_PLACES");
    let prev_home = std::env::var_os("HOME");
    std::env::set_var("PATH", &bin);
    std::env::set_var("PRW_PLACES", &bin);
    std::env::set_var("HOME", &dir);
    prw_core::cli::providers::Providers::clear_cache();

    let work = dir.join("work");
    std::fs::create_dir_all(&work).unwrap();
    let skill_dir = state_dir.session_skills().join("skills/prw-pr-implement");
    std::fs::create_dir_all(&skill_dir).unwrap();
    std::fs::write(
        skill_dir.join("SKILL.md"),
        "---\nname: prw-pr-implement\n---\nbody\n",
    )
    .unwrap();
    let conv: prw_types::ConversationId = "conv-handover-fail".parse().unwrap();
    let slug: String = work
        .display()
        .to_string()
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
        .collect();
    let log_dir = dir.join(".claude/projects").join(slug);
    std::fs::create_dir_all(&log_dir).unwrap();
    std::fs::write(
        log_dir.join(format!("{conv}.jsonl")),
        "{\"type\":\"assistant\",\"isApiErrorMessage\":true,\"message\":{\"role\":\"assistant\",\"content\":[{\"type\":\"text\",\"text\":\"You've hit your session limit · resets 9pm (UTC)\"}]}}\n",
    )
    .unwrap();

    let session = prw_sessions::record::Record {
        kind: Kind::Build,
        key: prw_sessions::SessionKey::parse("PRJ-55"),
        job: "build".into(),
        conversation: Some(conv),
        state: "starting".into(),
        cli: Cli::Claude,
        folder: work.display().to_string(),
        ..prw_sessions::record::Record::new("PRJ-55-build".parse().unwrap())
    };
    assert_eq!(
        prw_sessions::record::Record::claim(&mut conn, &session, false).unwrap(),
        Claim::Placed(session.id.clone())
    );
    prw_sessions::record::Record::set_state(&mut conn, &session.id, Session::Working).unwrap();

    with_check_sessions(
        &state_dir,
        1_762_074_000,
        |sessions| {
            sessions
                .expect_start()
                .times(2)
                .returning(|_, _, _, _| Err(StartError::EndedAtOnce("agy down".into())));
            sessions.expect_end().times(0);
        },
        |check| {
            let launcher = check.run.launcher();
            let live = prw_sessions::record::Record::live(&conn).unwrap_or_default();
            let first = Check::handover_limited(&mut conn, &launcher, &live, 1_762_074_000);
            assert_eq!(first.len(), 1, "{first:?}");
            assert!(first[0].contains("PRJ-55:"), "{}", first[0]);
            assert!(first[0].contains("could not go on with"), "{}", first[0]);
            assert!(first[0].contains("agy down"), "{}", first[0]);
            assert_eq!(
                prw_sessions::record::Record::get(&conn, &session.id)
                    .unwrap()
                    .unwrap()
                    .state,
                "working"
            );
            assert!(
                prw_sessions::planhold::PlanHold::until(&conn, Cli::Claude, 1_762_074_000)
                    .unwrap()
                    .is_none()
            );

            let live = prw_sessions::record::Record::live(&conn).unwrap_or_default();
            let second = Check::handover_limited(&mut conn, &launcher, &live, 1_762_074_060);
            assert!(second.is_empty(), "{second:?}");
        },
    );

    match prev_path {
        Some(v) => std::env::set_var("PATH", v),
        None => std::env::remove_var("PATH"),
    }
    match prev_places {
        Some(v) => std::env::set_var("PRW_PLACES", v),
        None => std::env::remove_var("PRW_PLACES"),
    }
    match prev_home {
        Some(v) => std::env::set_var("HOME", v),
        None => std::env::remove_var("HOME"),
    }
    prw_core::cli::providers::Providers::clear_cache();
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn one_jira_check_over_five_stories_and_fifteen_prs_parses_each_picture_once() {
    let dir = fresh_dir("prw-check-shelf");
    let state_dir = StateDir::new(&dir);
    std::fs::write(
        state_dir.config(),
        json!({
            "me": "me",
            "repos": [{"name": "orders", "repo": "acme/orders"}]
        })
        .to_string(),
    )
    .unwrap();
    let mut conn = prw_store::store::open(&state_dir.db()).unwrap();
    let mut reg = Registry::default();
    prw_pr::register(&mut reg);
    crate::register(&mut reg);
    let now = 1_762_074_000;

    let mut issues = Vec::new();
    let mut pr_num = 1u64;
    for story in 1..=5u64 {
        let ticket = format!("PRJ-{}", 100 + story);
        issues.push(Ticket {
            summary: format!("Story {story}"),
            status: TicketStatus {
                name: "In Progress".into(),
                category: "indeterminate".into(),
            },
            issue_type: IssueType {
                name: "Story".into(),
                subtask: false,
            },
            assignee: Some(Person {
                account_id: "me".parse().ok(),
                display_name: "Me".into(),
                ..Person::default()
            }),
            ..Ticket::stub(ticket.parse().unwrap())
        });
        for _ in 0..3 {
            let key = format!("orders#{pr_num}");
            let pic = prw_pr::picture::Picture {
                key: key.clone(),
                mine: true,
                ticket: Some(ticket.parse().unwrap()),
                head: format!("aaaa{pr_num:03}").parse().ok(),
                branch: format!("feat-{pr_num}"),
                base: "main".into(),
                main: "main".into(),
                ..prw_pr::picture::Picture::default()
            };
            prw_store::keep::Keep::on(&conn)
                .put_picture(
                    prw_pr::engine::PR,
                    &key,
                    now,
                    &serde_json::to_string(&pic).unwrap(),
                )
                .unwrap();
            pr_num += 1;
        }
    }

    let mut board = mock_board();
    board.expect_check_login().returning(|| Ok(()));
    board
        .expect_site()
        .return_const("https://j.test".to_string());
    board.expect_all_statuses().returning(|| Ok(Vec::new()));
    board.expect_me().returning(|| {
        Ok(Person {
            account_id: "me".parse().ok(),
            display_name: "Me".into(),
            ..Person::default()
        })
    });
    board.expect_my_tickets().returning(move |_| {
        Ok(TicketList {
            tickets: issues.clone(),
            ..TicketList::default()
        })
    });
    board.expect_comments().returning(|_| Ok(Vec::new()));
    board.expect_subtasks_of().returning(|_| Ok(Vec::new()));
    board
        .expect_descriptions()
        .returning(|_| Ok(std::collections::HashMap::new()));

    crate::prs::reset_picture_parses();
    let step = with_check_sessions(
        &state_dir,
        now,
        |sessions| {
            sessions.expect_list().returning(Vec::new);
        },
        |check| run_as_the_app_does(check, &reg, &mut conn, &board),
    );
    assert_eq!(step.state, "done");
    assert_eq!(crate::prs::picture_parses(), 15);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn follow_all_reads_live_sessions_once_for_multiple_done_tickets() {
    let dir = std::env::temp_dir().join(format!(
        "prw-check-live-sessions-once-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&dir);
    let state_dir = StateDir::new(&dir);
    let mut conn = prw_store::store::open(&state_dir.db()).unwrap();
    let mut reg = Registry::default();
    reg.add(prw_core::state::table_of::<crate::step::Step>());
    let now = 1_700_000_000;

    let parts = json!({"title": "A note"});
    for key in ["KIT-11", "KIT-12", "KIT-13", "KIT-14"] {
        crate::question::Question::add(
            &mut conn,
            key,
            &crate::question::NewQuestion {
                role: "architect",
                blocks: "none",
                parts: &parts,
                pr: None,
                decision: None,
                note: true,
            },
            100,
        )
        .unwrap();
    }

    let live_id: prw_types::SessionId = "KIT-13-orders-build".parse().unwrap();
    let live = prw_sessions::record::Record {
        kind: Kind::Build,
        key: prw_sessions::SessionKey::parse("KIT-13"),
        host: Some(live_id.clone()),
        ..prw_sessions::record::Record::new(live_id)
    };
    prw_sessions::record::Record::claim(&mut conn, &live, false).unwrap();

    let data = json!({
        "rows": [
            {"key": "KIT-11", "category": "done"},
            {"key": "KIT-12", "category": "done"},
            {"key": "KIT-13", "category": "done"},
            {"key": "KIT-14", "category": "done"}
        ]
    });
    let mut board = mock_board();
    board.expect_comments().returning(|_| Ok(Vec::new()));
    board.expect_subtasks_of().returning(|_| Ok(Vec::new()));
    board
        .expect_descriptions()
        .returning(|_| Ok(std::collections::HashMap::new()));
    let shelf = prw_pr::pictureshelf::PictureShelf::new();

    with_check_mocks(
        &state_dir,
        now,
        |sessions, programs| {
            sessions.expect_info().returning(|_| Ok(json!({})));
            sessions.expect_screen().returning(|_| Ok(json!({})));
            sessions.expect_end().returning(|_| Ok(()));
            sessions.expect_list().returning(Vec::new);
            programs
                .expect_docker_prune()
                .returning(|_| Ok(String::new()));
        },
        |check| {
            Read::keep(&mut conn, Arc::new(data.clone()));
            prw_types::loads::Loads::reset();
            check.follow_all(&reg, &mut conn, &board, &data, None, &shelf);
            let reads_4 = prw_types::loads::Loads::count(prw_types::loads::Load::Live);

            assert_eq!(Others::questions(&conn, &["KIT-11"]).len(), 0);
            assert_eq!(Others::questions(&conn, &["KIT-12"]).len(), 0);
            assert_eq!(Others::questions(&conn, &["KIT-13"]).len(), 1);
            assert_eq!(Others::questions(&conn, &["KIT-14"]).len(), 0);

            let more_data = json!({
                "rows": [
                    {"key": "KIT-11", "category": "done"},
                    {"key": "KIT-12", "category": "done"},
                    {"key": "KIT-13", "category": "done"},
                    {"key": "KIT-14", "category": "done"},
                    {"key": "KIT-15", "category": "done"},
                    {"key": "KIT-16", "category": "done"},
                    {"key": "KIT-17", "category": "done"}
                ]
            });
            Read::keep(&mut conn, Arc::new(more_data.clone()));
            prw_types::loads::Loads::reset();
            check.follow_all(&reg, &mut conn, &board, &more_data, None, &shelf);
            let reads_7 = prw_types::loads::Loads::count(prw_types::loads::Load::Live);

            assert_eq!(reads_7, reads_4);
        },
    );

    drop(conn);
    let _ = std::fs::remove_dir_all(&dir);
}

struct Followed {
    step: Option<Step>,
    lines: Vec<String>,
    logged: Vec<String>,
}

fn follow_a_plan_with_no_agent_step(
    name: &str,
    set_up: impl FnOnce(&StateDir, &mut Db),
) -> Followed {
    let dir = fresh_dir(name);
    let state_dir = StateDir::new(&dir);
    std::fs::write(state_dir.config(), json!({"me": "me"}).to_string()).unwrap();
    let mut conn = prw_store::store::open(&state_dir.db()).unwrap();
    let mut reg = Registry::default();
    prw_pr::register(&mut reg);
    crate::register(&mut reg);
    let now = 1_762_074_000;
    prw_store::door::Call {
        tbl: flow::TABLE,
        key: "PRJ-21",
        event: "plan",
        by: "session:PRJ-21-plan",
        version: None,
        why: Some("plan"),
        job_kind: None,
    }
    .send(&mut conn, &reg, now)
    .unwrap();
    let work = state_dir.ticket_work(&"PRJ-21".parse().unwrap());
    std::fs::create_dir_all(&work).unwrap();
    std::fs::write(work.join("plan.md"), "## Steps\n\n- You: Sign the form\n").unwrap();
    set_up(&state_dir, &mut conn);

    let data = Arc::new(json!({"rows": [{
        "key": "PRJ-21", "title": "t", "mine": true, "components": [],
        "status": "In Progress", "category": "indeterminate"
    }]}));
    let mut board = mock_board();
    board.expect_comments().returning(|_| Ok(Vec::new()));
    board.expect_subtasks_of().returning(|_| Ok(Vec::new()));
    board
        .expect_descriptions()
        .returning(|_| Ok(std::collections::HashMap::new()));
    let shelf = prw_pr::pictureshelf::PictureShelf::new();
    Read::keep(&mut conn, Arc::clone(&data));
    let (lines, logged) = with_check_sessions(
        &state_dir,
        now,
        |sessions| {
            sessions.expect_info().returning(|_| Ok(json!({})));
            sessions.expect_list().returning(Vec::new);
            sessions.expect_start().returning(|_, _, _, _| Ok(()));
            sessions.expect_screen().returning(|_| Ok(json!({})));
        },
        |check| log::captured(|| check.follow_all(&reg, &mut conn, &board, &data, None, &shelf)),
    );
    let step = crate::ticket::Ticket::of(&conn, "PRJ-21").step();
    drop(conn);
    let _ = std::fs::remove_dir_all(&dir);
    Followed {
        step,
        lines,
        logged,
    }
}

const NO_AGENT_STEP: &str = "its plan has no step for an agent";

#[test]
fn a_failed_sessions_read_follows_nothing() {
    let followed = follow_a_plan_with_no_agent_step("prw-check-unread", |state_dir, conn| {
        let id: prw_types::SessionId = "PRJ-21-plan".parse().unwrap();
        let live = prw_sessions::record::Record {
            kind: Kind::Plan,
            key: prw_sessions::SessionKey::parse("PRJ-21"),
            host: Some(id.clone()),
            ..prw_sessions::record::Record::new(id)
        };
        prw_sessions::record::Record::claim(conn, &live, false).unwrap();
        prw_store::testhelp::TestDb::rename_table(&state_dir.db(), "sessions", "sessions_gone")
            .unwrap();
    });

    assert_eq!(followed.step, Some(Step::Plan), "{:?}", followed.lines);
    assert!(
        !followed
            .lines
            .iter()
            .any(|line| line.contains(NO_AGENT_STEP)),
        "{:?}",
        followed.lines
    );
    let said: Vec<&String> = followed
        .logged
        .iter()
        .filter(|line| line.contains("nothing followed in this check"))
        .collect();
    assert_eq!(said.len(), 1, "{:?}", followed.logged);
    assert!(said[0].contains("no such table"), "{said:?}");
}

#[test]
fn a_sessions_read_that_works_follows_as_before() {
    let followed = follow_a_plan_with_no_agent_step("prw-check-no-session", |_, _| {});

    assert_eq!(followed.step, Some(Step::Local));
    assert!(
        followed
            .lines
            .iter()
            .any(|line| line.contains(NO_AGENT_STEP)),
        "{:?}",
        followed.lines
    );
}

#[test]
fn a_check_round_reads_its_own_kept_tickets_read_without_parsing_it() {
    let dir = fresh_dir("prw-check-no-parse");
    let state_dir = StateDir::new(&dir);
    std::fs::write(state_dir.config(), json!({"me": "me"}).to_string()).unwrap();
    let mut conn = prw_store::store::open(&state_dir.db()).unwrap();
    let mut reg = Registry::default();
    prw_pr::register(&mut reg);
    crate::register(&mut reg);
    let now = 1_762_074_000;
    let issues: Vec<Ticket> = (1..=3u64)
        .map(|story| Ticket {
            summary: format!("Story {story}"),
            status: TicketStatus {
                name: "In Progress".into(),
                category: "indeterminate".into(),
            },
            issue_type: IssueType {
                name: "Story".into(),
                subtask: false,
            },
            assignee: Some(Person {
                account_id: "me".parse().ok(),
                display_name: "Me".into(),
                ..Person::default()
            }),
            ..Ticket::stub(format!("PRJ-{}", 100 + story).parse().unwrap())
        })
        .collect();
    let mut board = mock_board();
    board.expect_check_login().returning(|| Ok(()));
    board
        .expect_site()
        .return_const("https://j.test".to_string());
    board.expect_all_statuses().returning(|| Ok(Vec::new()));
    board.expect_me().returning(|| {
        Ok(Person {
            account_id: "me".parse().ok(),
            display_name: "Me".into(),
            ..Person::default()
        })
    });
    board.expect_my_tickets().returning(move |_| {
        Ok(TicketList {
            tickets: issues.clone(),
            ..TicketList::default()
        })
    });
    board.expect_comments().returning(|_| Ok(Vec::new()));
    board.expect_subtasks_of().returning(|_| Ok(Vec::new()));
    board
        .expect_descriptions()
        .returning(|_| Ok(std::collections::HashMap::new()));

    crate::read::reset_kept_parses();
    let step = with_check_sessions(
        &state_dir,
        now,
        |sessions| {
            sessions.expect_list().returning(Vec::new);
        },
        |check| run_as_the_app_does(check, &reg, &mut conn, &board),
    );

    assert_eq!(step.state, "done");
    assert_eq!(step.summary, "3 tickets");
    assert_eq!(Read::kept(&conn)["rows"].as_array().map(Vec::len), Some(3));
    assert_eq!(crate::read::kept_parses(), 0);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn login_for_round_skips_without_site_or_login_and_fails_on_any_other_answer() {
    let answer = |login: Result<(), Fail>| {
        let mut board = mock_board();
        board.expect_check_login().return_once(move || login);
        Check::login_for_round(&board)
    };
    assert!(matches!(
        answer(Err(Fail::NoSite("any".into()))),
        Err(RoundFetch::Skipped("not set up"))
    ));
    assert!(matches!(
        answer(Err(Fail::NoLogin("any".into()))),
        Err(RoundFetch::Skipped(
            "no Jira login: paste a token in Settings › Jira"
        ))
    ));
    let refused = Fail::Failed {
        status: Some(500),
        line: "boom".into(),
    };
    match answer(Err(refused.clone())) {
        Err(RoundFetch::Failed { fail, seconds }) => {
            assert_eq!(fail, refused);
            assert!(seconds.abs() < f64::EPSILON);
        }
        _ => panic!("a login check that fails for another reason must fail the step"),
    }
    assert!(matches!(answer(Ok(())), Ok(())));
}

fn follow_a_ticket_not_yours(name: &str, cut: &[(&str, &str)]) -> (Option<Step>, Vec<String>) {
    let dir = fresh_dir(name);
    let state_dir = StateDir::new(&dir);
    std::fs::write(
        state_dir.config(),
        json!({"me": "me", "repos": [{"repo": "acme/orders", "name": "orders"}]}).to_string(),
    )
    .unwrap();
    let mut conn = prw_store::store::open(&state_dir.db()).unwrap();
    let mut reg = Registry::default();
    prw_pr::register(&mut reg);
    crate::register(&mut reg);
    let now = 1_762_074_000;
    for (event, by) in [("plan", "session:PRJ-22-plan"), ("claimed", "you")] {
        prw_store::door::Call {
            tbl: flow::TABLE,
            key: "PRJ-22",
            event,
            by,
            version: None,
            why: Some(event),
            job_kind: None,
        }
        .send(&mut conn, &reg, now)
        .unwrap();
    }
    let step_of = |conn: &Db| crate::ticket::Ticket::of(conn, "PRJ-22").step();
    assert_eq!(step_of(&conn), Some(Step::NotYours));

    let data = Arc::new(json!({"rows": [{
        "key": "PRJ-22", "title": "t", "mine": true, "components": [],
        "status": "In Progress", "category": "indeterminate"
    }]}));
    let mut board = mock_board();
    board.expect_comments().returning(|_| Ok(Vec::new()));
    board.expect_subtasks_of().returning(|_| Ok(Vec::new()));
    board
        .expect_descriptions()
        .returning(|_| Ok(std::collections::HashMap::new()));
    Read::keep(&mut conn, Arc::clone(&data));
    let asked = ["PRJ-22".parse().unwrap()];
    let by_repo = std::collections::HashMap::from([("orders".into(), vec!["main".into()])]);
    let cut = cut
        .iter()
        .map(|(repo, why)| ((*repo).to_string(), (*why).to_string()))
        .collect();
    let read = PrefetchedBranches {
        asked: &asked,
        by_repo: &by_repo,
        cut: &cut,
    };
    let shelf = prw_pr::pictureshelf::PictureShelf::new();
    let lines = with_check_sessions(
        &state_dir,
        now,
        |sessions| {
            sessions.expect_list().returning(Vec::new);
        },
        |check| check.follow_all(&reg, &mut conn, &board, &data, Some(&read), &shelf),
    );
    let step = step_of(&conn);
    drop(conn);
    let _ = std::fs::remove_dir_all(&dir);
    (step, lines)
}

#[test]
fn a_ticket_not_yours_stays_there_when_the_branch_list_was_cut() {
    let (step, lines) =
        follow_a_ticket_not_yours("prw-check-branches-cut", &[("orders", "HTTP 502")]);

    assert_eq!(step, Some(Step::NotYours), "{lines:?}");
    assert!(
        lines
            .iter()
            .any(|line| line.starts_with("PRJ-22: stays where it is")
                && line.contains("orders: HTTP 502")),
        "{lines:?}"
    );
}

#[test]
fn a_ticket_not_yours_goes_to_plan_when_the_branch_list_was_read_and_names_nobody() {
    let (step, lines) = follow_a_ticket_not_yours("prw-check-branches-read", &[]);

    assert_eq!(step, Some(Step::Plan), "{lines:?}");
}

const FIRST_ROUND: i64 = 1_762_074_000;

fn rounds_after_a_read_of_one_ticket(
    name: &str,
    first: &Value,
    rounds: Vec<(i64, Vec<Ticket>)>,
) -> (Vec<JiraStep>, Value) {
    let dir = fresh_dir(name);
    let state_dir = StateDir::new(&dir);
    std::fs::write(state_dir.config(), json!({"me": "me"}).to_string()).unwrap();
    let mut conn = prw_store::store::open(&state_dir.db()).unwrap();
    let mut reg = Registry::default();
    prw_pr::register(&mut reg);
    crate::register(&mut reg);
    let mut read = json!({
        "site": "https://j.test",
        "at": "2025-11-02T08:00:00Z",
        "rows": [{"key": "PRJ-1", "category": "indeterminate", "subtask": false}],
        "family": []
    });
    for (name, value) in first.as_object().unwrap() {
        read[name] = value.clone();
    }
    Read::keep(&mut conn, Arc::new(read));
    let (seconds, answers): (Vec<i64>, Vec<Vec<Ticket>>) = rounds.into_iter().unzip();
    let mut answers = answers.into_iter();
    let mut board = mock_board();
    board.expect_check_login().returning(|| Ok(()));
    board
        .expect_site()
        .return_const("https://j.test".to_string());
    board.expect_all_statuses().returning(|| Ok(Vec::new()));
    board.expect_me().returning(|| {
        Ok(Person {
            account_id: "me".parse().ok(),
            display_name: "Me".into(),
            ..Person::default()
        })
    });
    board.expect_my_tickets().returning(move |_| {
        Ok(TicketList {
            tickets: answers.next().unwrap(),
            ..TicketList::default()
        })
    });
    board.expect_comments().returning(|_| Ok(Vec::new()));
    board.expect_subtasks_of().returning(|_| Ok(Vec::new()));
    board
        .expect_descriptions()
        .returning(|_| Ok(std::collections::HashMap::new()));

    let steps = seconds
        .into_iter()
        .map(|after| {
            with_check_sessions(
                &state_dir,
                FIRST_ROUND + after,
                |sessions| {
                    sessions.expect_list().returning(Vec::new);
                },
                |check| run_as_the_app_does(check, &reg, &mut conn, &board),
            )
        })
        .collect();
    let kept = Value::clone(&Read::kept(&conn));
    drop(conn);
    let _ = std::fs::remove_dir_all(&dir);
    (steps, kept)
}

fn states(steps: &[JiraStep]) -> Vec<(&str, &str)> {
    steps
        .iter()
        .map(|step| (step.state, step.summary.as_str()))
        .collect()
}

const REFUSED: (&str, &str) = ("failed", "Jira did not answer");

#[test]
fn three_empty_answers_within_two_minutes_keep_the_tickets() {
    let (steps, kept) = rounds_after_a_read_of_one_ticket(
        "prw-check-empty-fast",
        &json!({}),
        vec![(0, Vec::new()), (60, Vec::new()), (120, Vec::new())],
    );

    assert_eq!(states(&steps), [REFUSED, REFUSED, REFUSED]);
    assert_eq!(kept["rows"][0]["key"], "PRJ-1");
}

#[test]
fn three_empty_answers_over_15_minutes_empty_the_kept_read() {
    let (steps, kept) = rounds_after_a_read_of_one_ticket(
        "prw-check-empty-three",
        &json!({}),
        vec![(0, Vec::new()), (300, Vec::new()), (900, Vec::new())],
    );

    assert_eq!(states(&steps), [REFUSED, REFUSED, ("done", "0 tickets")]);
    assert_eq!(kept["rows"], json!([]));
    assert!(kept.get("failedAt").is_none(), "{kept}");
}

#[test]
fn a_read_with_a_ticket_starts_the_row_of_empty_answers_again() {
    let ticket = Ticket {
        status: TicketStatus {
            name: "In Progress".into(),
            category: "indeterminate".into(),
        },
        ..Ticket::stub("PRJ-1".parse().unwrap())
    };
    let (steps, kept) = rounds_after_a_read_of_one_ticket(
        "prw-check-empty-row-broken",
        &json!({}),
        vec![
            (0, Vec::new()),
            (60, Vec::new()),
            (1260, vec![ticket]),
            (1320, Vec::new()),
        ],
    );

    assert_eq!(
        states(&steps),
        [REFUSED, REFUSED, ("done", "1 tickets"), REFUSED]
    );
    assert_eq!(
        steps[3].lines[0].0,
        "Jira answered with no tickets, after a read of 1"
    );
    assert_eq!(kept["rows"][0]["key"], "PRJ-1");
}

#[test]
fn a_kept_count_with_no_time_starts_its_row_now() {
    let (steps, kept) = rounds_after_a_read_of_one_ticket(
        "prw-check-empty-no-time",
        &json!({"emptyReads": 2}),
        vec![(0, Vec::new())],
    );

    assert_eq!(states(&steps), [REFUSED]);
    assert_eq!(kept["emptySince"], FIRST_ROUND);
}

#[test]
fn a_failed_first_read_keeps_the_site_that_failed_until_a_read_works() {
    let dir = fresh_dir("prw-check-failed-site");
    let state_dir = StateDir::new(&dir);
    let mut conn = prw_store::store::open(&state_dir.db()).unwrap();
    let mut board = mock_board();
    let mut logins = vec![Err(Fail::Refused("Jira refused the login".into()))].into_iter();
    board
        .expect_check_login()
        .returning(move || logins.next().unwrap_or(Ok(())));
    board
        .expect_site()
        .return_const("https://j.test".to_string());
    board.expect_all_statuses().returning(|| Ok(Vec::new()));
    board.expect_me().returning(|| Ok(Person::default()));
    let mut reads = vec![Err(Fail::Failed {
        status: Some(500),
        line: "HTTP 500".into(),
    })]
    .into_iter();
    board
        .expect_my_tickets()
        .returning(move |_| reads.next().unwrap_or_else(|| Ok(TicketList::default())));
    board
        .expect_descriptions()
        .returning(|_| Ok(std::collections::HashMap::new()));

    with_check(&state_dir, FIRST_ROUND, |check| {
        run_as_the_app_does(check, &Registry::default(), &mut conn, &board)
    });
    let refused = Read::kept(&conn);
    assert_eq!(refused["failedSite"], "https://j.test");
    assert_eq!(refused["refused"], true);

    Read::keep(&mut conn, Arc::new(json!({})));
    let mut read_now = |now| {
        with_check(&state_dir, now, |check| {
            let fetched = check
                .fetch_now(Check::read_kept(&conn), &board)
                .expect("fetched");
            Check::apply_fetched_at(&state_dir, now, &mut conn, fetched);
        });
        Read::kept(&conn)
    };
    let failed = read_now(FIRST_ROUND + 60);
    assert_eq!(failed["failedSite"], "https://j.test");
    assert_eq!(failed["refused"], false);

    let good = read_now(FIRST_ROUND + 120);
    assert_eq!(good["site"], "https://j.test");
    assert!(good.get("failedSite").is_none(), "{good}");
    assert!(good.get("failedAt").is_none(), "{good}");
    let _ = std::fs::remove_dir_all(&dir);
}
