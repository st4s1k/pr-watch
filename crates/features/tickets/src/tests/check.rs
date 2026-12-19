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

fn with_check<R>(state_dir: &StateDir, now: i64, run: impl FnOnce(&Check<'_>) -> R) -> R {
    let sessions = MockSessions::new();
    let programs = MockPrograms::new();
    let claude = MockProvider::new();
    let notifier = MockNotifier::new();
    let check = Check {
        run: &crate::ticketrun::TicketRun {
            state_dir,
            sessions: &sessions,
            programs: &programs,
            claude: &claude,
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

    let mut board = MockTicketBoard::new();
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
        check.run(&Registry::default(), &mut conn, &board)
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
        check.run(&Registry::default(), &mut conn, &board)
    });
    assert_eq!(failed.state, "failed");
    assert!(failed.lines[0].0.contains("no list of issues"));
    assert_eq!(Record::list(&conn, false).unwrap().len(), 1);
    let _ = std::fs::remove_dir_all(&path);
}

#[test]
fn fetch_now_reads_jira_without_writing_and_apply_fetched_saves_and_closes_done_questions() {
    let dir = std::env::temp_dir().join(format!("prw-check-fetch-now-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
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

    let mut board = MockTicketBoard::new();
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

    let kept = Check::read_kept(&conn);
    assert!(!Check::is_young(&kept, now));
    with_check(&state_dir, now, |check| {
        let fetched = check.fetch_now(&kept, &board).expect("fetched");
        assert_eq!(Read::kept(&conn)["rows"], Value::Null);
        check.apply_fetched(&mut conn, fetched);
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

    let mut board = MockTicketBoard::new();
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
            has_points: false,
        })
    });

    let round_one = RoundMe::new();
    let p1 = round_one.get(&board).unwrap();
    assert_eq!(p1.display_name, "Me");
    let data = Read::fetch_with(
        &board,
        &Value::Null,
        1_000_000,
        &Testing::default(),
        Some(&round_one),
    )
    .unwrap();
    assert_eq!(data["me"], "Me");

    let round_two = RoundMe::new();
    let p2 = round_two.get(&board).unwrap();
    assert_eq!(p2.display_name, "Me");
}
