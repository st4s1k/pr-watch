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

fn errors_after(name: &str, fail: &Fail) -> usize {
    let path = std::env::temp_dir().join(format!("prw-check-read-{}-{name}", std::process::id()));
    let state_dir = StateDir::new(&path);
    let mut conn = prw_store::store::open(&state_dir.join("pr-watch.db")).unwrap();
    let sessions = MockSessions::new();
    let programs = MockPrograms::new();
    let claude = MockProvider::new();
    let notifier = MockNotifier::new();
    let check = Check {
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
        now: 1_000_000,
    };
    let step = check.failed_read(&mut conn, fail, clock::begin());
    assert_eq!(step.state, "failed");
    Record::list(&conn, false).unwrap().len()
}

fn failed(line: &str) -> Fail {
    Fail::Failed {
        status: None,
        line: line.into(),
    }
}

fn read_now(check: &Check<'_>, conn: &mut Db, board: &dyn TicketBoard) {
    let kept = Check::read_kept(conn);
    if let Some(fetched) = check.fetch_now(&kept, board) {
        check.apply_fetched(conn, fetched);
    }
}

fn opened(check: &Check<'_>, conn: &mut Db, board: &dyn TicketBoard) {
    if !Check::is_young(&Check::read_kept(conn), check.now) {
        read_now(check, conn, board);
    }
}

#[test]
fn an_answer_cut_off_part_way_is_a_pause_not_an_error() {
    let line = "the answer from https://x.atlassian.net was cut off: error decoding response body for url (https://x.atlassian.net/rest/api/3/search/jql)";
    let fail = Fail::Network {
        reach: prw_core::reach::Reach::Lost,
        line: line.into(),
    };
    assert_eq!(errors_after("cut", &fail), 0);
}

#[test]
fn jira_failure_kinds_report_errors_only_when_not_a_network_drop() {
    use prw_core::process::STOPPED;
    use prw_core::reach::Reach;
    let cases = [
        (
            "timeout",
            Fail::Network {
                reach: Reach::Lost,
                line: "no answer from https://x.test: timed out".into(),
            },
            0,
        ),
        (
            "refused",
            Fail::Network {
                reach: Reach::Offline,
                line: "no answer from https://x.test: connection refused".into(),
            },
            0,
        ),
        (
            "reset",
            Fail::Network {
                reach: Reach::Lost,
                line: "the answer from https://x.test was cut off: connection reset".into(),
            },
            0,
        ),
        (
            "dns",
            Fail::Network {
                reach: Reach::Offline,
                line: "no answer from https://x.test: no such host".into(),
            },
            0,
        ),
        (
            "tls",
            Fail::Network {
                reach: Reach::Offline,
                line: "no answer from https://x.test: tls handshake failure".into(),
            },
            0,
        ),
        (
            "proxy",
            Fail::Network {
                reach: Reach::Offline,
                line: "no answer from https://x.test: could not resolve proxy".into(),
            },
            0,
        ),
        (
            "http401",
            Fail::Refused("Jira refused the login (HTTP 401)".into()),
            1,
        ),
        (
            "http403",
            Fail::Refused("Jira refused the login (HTTP 403)".into()),
            1,
        ),
        (
            "http404",
            Fail::Failed {
                status: Some(404),
                line: "HTTP 404: Not Found".into(),
            },
            1,
        ),
        (
            "http429",
            Fail::Failed {
                status: Some(429),
                line: "HTTP 429: rate limit".into(),
            },
            1,
        ),
        (
            "http502",
            Fail::Failed {
                status: Some(502),
                line: "HTTP 502: Bad Gateway".into(),
            },
            1,
        ),
        (
            "stopped",
            Fail::Failed {
                status: None,
                line: format!("jira {STOPPED}"),
            },
            1,
        ),
        (
            "http404_timed_out_body",
            Fail::Failed {
                status: Some(404),
                line: "HTTP 404: timed out".into(),
            },
            1,
        ),
    ];
    for (name, fail, expected) in cases {
        assert_eq!(errors_after(name, &fail), expected, "{name}");
    }
}

#[test]
fn a_read_jira_turned_away_is_an_error() {
    assert_eq!(errors_after("turned", &failed("HTTP 400: bad query")), 1);
}

#[test]
fn a_search_answered_with_no_list_of_issues_is_a_failed_read_not_an_empty_one() {
    let dir = std::env::temp_dir().join(format!("prw-check-nolist-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let state_dir = StateDir::new(&dir);
    let mut conn = prw_store::store::open(&state_dir.db()).unwrap();
    let reg = Registry::default();

    let mut board = MockTicketBoard::new();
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
    board
        .expect_my_tickets()
        .returning(|_| Err(failed("Jira's search answered with no list of issues")));
    let claude = MockProvider::new();
    let notifier = MockNotifier::new();
    let sessions = MockSessions::new();
    let programs = MockPrograms::new();

    let step = Check {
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
        now: 1_000_000,
    }
    .run(&reg, &mut conn, &board);
    assert_eq!(step.state, "failed");
    assert!(
        step.lines[0].0.contains("no list of issues"),
        "{:?}",
        step.lines
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn opened_skips_a_young_read_and_read_now_reads_at_once_keeping_list_on_failure() {
    let dir = std::env::temp_dir().join(format!("prw-check-opened-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let state_dir = StateDir::new(&dir);
    let mut conn = prw_store::store::open(&state_dir.db()).unwrap();
    let now = 1_762_074_000;
    Read::keep(
        &mut conn,
        &json!({"at": clock::stamp(now - 10), "rows": [{"key": "PRJ-1"}]}),
    );

    let sessions = MockSessions::new();
    let programs = MockPrograms::new();
    let claude = MockProvider::new();
    let notifier = MockNotifier::new();
    let mut untouched_board = MockTicketBoard::new();
    untouched_board.expect_me().times(0);
    untouched_board.expect_my_tickets().times(0);
    opened(
        &Check {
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
            now,
        },
        &mut conn,
        &untouched_board,
    );
    assert_eq!(Read::kept(&conn)["at"], json!(clock::stamp(now - 10)));

    let mut fresh_board = MockTicketBoard::new();
    fresh_board.expect_check_login().returning(|| Ok(()));
    fresh_board
        .expect_site()
        .return_const("https://j.test".to_string());
    fresh_board
        .expect_all_statuses()
        .returning(|| Ok(Vec::new()));
    fresh_board.expect_me().returning(|| {
        Ok(Person {
            account_id: "me".parse().ok(),
            display_name: "Me".into(),
            ..Person::default()
        })
    });
    fresh_board.expect_my_tickets().returning(|_| {
        Ok(TicketList {
            tickets: vec![Ticket {
                summary: "One".into(),
                status: TicketStatus {
                    name: "To Do".into(),
                    category: "new".into(),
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
                ..Ticket::stub("PRJ-1".parse().unwrap())
            }],
            ..TicketList::default()
        })
    });
    fresh_board
        .expect_subtasks_of()
        .returning(|_| Ok(Vec::new()));
    read_now(
        &Check {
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
            now,
        },
        &mut conn,
        &fresh_board,
    );
    assert_eq!(Read::kept(&conn)["at"], json!(clock::stamp(now)));

    let mut failing_board = MockTicketBoard::new();
    failing_board.expect_check_login().returning(|| Ok(()));
    failing_board
        .expect_site()
        .return_const("https://j.test".to_string());
    failing_board
        .expect_all_statuses()
        .returning(|| Err(failed("down")));
    failing_board.expect_me().returning(|| Err(failed("down")));
    read_now(
        &Check {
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
            now: now + 5,
        },
        &mut conn,
        &failing_board,
    );
    let kept = Read::kept(&conn);
    assert_eq!(kept["rows"][0]["key"], json!("PRJ-1"));
    assert_eq!(kept["failedAt"], json!(clock::stamp(now + 5)));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn read_now_closes_questions_on_jira_done_tickets() {
    let dir = std::env::temp_dir().join(format!("prw-check-closed-q-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let state_dir = StateDir::new(&dir);
    let mut conn = prw_store::store::open(&state_dir.db()).unwrap();
    let now = 1_762_074_000;

    let parts = json!({"title": "Old note"});
    crate::question::Question::add(
        &mut conn,
        "PRJ-9",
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

    let mut board = MockTicketBoard::new();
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
    board.expect_my_tickets().returning(|_| {
        Ok(TicketList {
            tickets: vec![Ticket {
                summary: "Closed".into(),
                status: TicketStatus {
                    name: "Done".into(),
                    category: "done".into(),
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
                ..Ticket::stub("PRJ-9".parse().unwrap())
            }],
            ..TicketList::default()
        })
    });
    board.expect_subtasks_of().returning(|_| Ok(Vec::new()));

    let sessions = MockSessions::new();
    let programs = MockPrograms::new();
    let claude = MockProvider::new();
    let notifier = MockNotifier::new();
    read_now(
        &Check {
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
            now,
        },
        &mut conn,
        &board,
    );

    let kept = crate::question::Question::all(&conn, "PRJ-9");
    assert_eq!(kept[0]["decided"], json!("Ticket closed in Jira"));
    assert_eq!(
        crate::others::Others::questions(&conn, &["PRJ-9"]),
        Vec::<Value>::new()
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn handover_limited_does_not_write_plan_until_when_continuation_cannot_start() {
    let dir = std::env::temp_dir().join(format!("prw-check-handover-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let home = dir.join("home");
    let conv_id = "conv-agy-limit-1";
    let log_dir = home
        .join(".gemini/antigravity-cli/brain")
        .join(conv_id)
        .join(".system_generated/logs");
    std::fs::create_dir_all(&log_dir).unwrap();
    std::fs::write(
        log_dir.join("transcript_full.jsonl"),
        r#"{"step_index":1,"source":"MODEL","type":"PLANNER_RESPONSE","status":"ERROR","error":"RESOURCE_EXHAUSTED: quota exceeded","created_at":"2026-12-04T23:26:51Z","content":""}"#,
    )
    .unwrap();

    let state_dir = StateDir::new(dir.join("state"));
    std::fs::create_dir_all(&state_dir).unwrap();
    std::fs::write(
        state_dir.config(),
        r#"{"sessions":{"cli":"agy","usage_fallback":false}}"#,
    )
    .unwrap();
    let mut conn = prw_store::store::open(&state_dir.db()).unwrap();
    let session = prw_sessions::record::Record {
        kind: prw_core::session::Kind::Build,
        key: prw_sessions::SessionKey::parse("PRJ-7"),
        job: "build".into(),
        conversation: conv_id.parse().ok(),
        state: "working".into(),
        cli: prw_core::cli::Cli::Agy,
        folder: dir.display().to_string(),
        ..prw_sessions::record::Record::new("PRJ-7-build".parse().unwrap())
    };
    prw_sessions::record::Record::claim(&mut conn, &session, false).unwrap();

    let prev_home = std::env::var_os("HOME");
    std::env::set_var("HOME", &home);

    let (sessions, programs) = (
        prw_core::sessions::MockSessions::new(),
        prw_core::programs::MockPrograms::new(),
    );
    let (claude, notifier) = (
        prw_core::cli::provider::MockProvider::new(),
        prw_core::notifier::MockNotifier::new(),
    );
    let launcher = prw_sessions::launch::Launcher::of(
        &state_dir, &sessions, &programs, &claude, &notifier, None,
    );
    let lines = Check::handover_limited(&mut conn, &launcher, 1_000_000);

    match prev_home {
        Some(v) => std::env::set_var("HOME", v),
        None => std::env::remove_var("HOME"),
    }

    assert!(lines.is_empty(), "{lines:?}");
    assert_eq!(
        prw_store::keep::Keep::on(&conn)
            .note_get("plan-until", "agy")
            .unwrap(),
        None
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn fetch_now_reads_jira_without_holding_a_db_writer_and_apply_fetched_saves_both() {
    let dir = std::env::temp_dir().join(format!("prw-check-fetch-now-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let state_dir = StateDir::new(&dir);
    let mut conn = prw_store::store::open(&state_dir.db()).unwrap();
    let now = 1_762_074_000;

    let kept = Check::read_kept(&conn);
    assert!(!Check::is_young(&kept, now));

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
        let mut ticket = Ticket::stub("PRJ-7".parse().unwrap());
        ticket.summary = "Ship fast".into();
        ticket.issue_type = IssueType {
            name: "Story".into(),
            subtask: false,
        };
        ticket.status = TicketStatus {
            name: "In Progress".into(),
            category: "In Progress".into(),
        };
        Ok(TicketList {
            tickets: vec![ticket],
            ..TicketList::default()
        })
    });
    board.expect_subtasks_of().returning(|_| Ok(Vec::new()));

    let sessions = MockSessions::new();
    let programs = MockPrograms::new();
    let claude = MockProvider::new();
    let notifier = MockNotifier::new();
    let check = Check {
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
        now,
    };
    let fetched = check.fetch_now(&kept, &board).expect("fetched");
    assert_eq!(Read::kept(&conn)["rows"], Value::Null);

    check.apply_fetched(&mut conn, fetched);
    let saved = Check::read_kept(&conn);
    assert!(Check::is_young(&saved, now + 5));
    assert_eq!(Read::kept(&conn)["rows"][0]["key"], "PRJ-7");
    assert_eq!(Testing::kept(&conn)["names"][0], "Ready for QA");

    let _ = std::fs::remove_dir_all(&dir);
}

fn skipped_step(name: &str, fail: Fail) -> JiraStep {
    let path = std::env::temp_dir().join(format!("prw-check-skip-{}-{name}", std::process::id()));
    let state_dir = StateDir::new(&path);
    let mut conn = prw_store::store::open(&state_dir.join("pr-watch.db")).unwrap();
    let mut board = MockTicketBoard::new();
    board.expect_check_login().return_once(move || Err(fail));
    let sessions = MockSessions::new();
    let programs = MockPrograms::new();
    let claude = MockProvider::new();
    let notifier = MockNotifier::new();
    let step = Check {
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
        now: 1_000_000,
    }
    .run(&Registry::default(), &mut conn, &board);
    let _ = std::fs::remove_dir_all(&path);
    step
}

#[test]
fn a_missing_login_names_settings_and_no_command() {
    let step = skipped_step("login", Fail::NoLogin("any words".into()));
    assert_eq!(
        step.summary,
        "no Jira login: paste a token in Settings › Jira"
    );
}

#[test]
fn a_missing_site_is_not_set_up_whatever_its_words_say() {
    let step = skipped_step("site", Fail::NoSite("any words".into()));
    assert_eq!(step.summary, "not set up");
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

#[test]
fn a_check_that_skips_jira_still_drops_the_time_owed_for_over_30_days() {
    let path = std::env::temp_dir().join(format!("prw-check-owes-{}", std::process::id()));
    let state_dir = StateDir::new(&path);
    let mut conn = prw_store::store::open(&state_dir.join("pr-watch.db")).unwrap();
    let owes = |id: &str, at: i64| {
        let note = json!({"at": at, "keys": ["PRJ-2"], "from": 0}).to_string();
        prw_store::keep::Keep::on(&conn)
            .note_put("owes", id, &note)
            .unwrap();
    };
    let now = 1_000_000_000;
    owes("PRJ-2-orders-build", now - 30 * clock::DAY - 1);
    owes("PRJ-3-orders-build", now - 29 * clock::DAY);
    let mut board = MockTicketBoard::new();
    board
        .expect_check_login()
        .return_once(|| Err(Fail::NoSite("any words".into())));
    let (sessions, programs, claude, notifier) = (
        MockSessions::new(),
        MockPrograms::new(),
        MockProvider::new(),
        MockNotifier::new(),
    );
    Check {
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
        now,
    }
    .run(&Registry::default(), &mut conn, &board);

    let kept: Vec<String> = prw_store::keep::Keep::on(&conn)
        .notes("owes")
        .unwrap()
        .into_iter()
        .map(|(id, _)| id)
        .collect();
    let _ = std::fs::remove_dir_all(&path);
    assert_eq!(kept, ["PRJ-3-orders-build"]);
}
