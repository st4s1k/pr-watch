use prw_core::claudelink::MockClaudeLink;
use prw_core::jirarest::MockJiraRest;
use prw_core::notifier::MockNotifier;
use prw_core::programs::MockPrograms;
use prw_core::sessions::MockSessions;
use prw_errors::Record;
use serde_json::json;

use super::*;

fn errors_after(name: &str, fail: &Fail) -> usize {
    let path = std::env::temp_dir().join(format!("prw-check-read-{}-{name}", std::process::id()));
    let state_dir = StateDir::new(&path);
    let mut conn = prw_core::store::open(&state_dir.join("pr-watch.db")).unwrap();
    let sessions = MockSessions::new();
    let programs = MockPrograms::new();
    let claude = MockClaudeLink::new();
    let notifier = MockNotifier::new();
    let check = Check {
        state_dir: &state_dir,
        sessions: &sessions,
        programs: &programs,
        claude: &claude,
        notifier: &notifier,
        git: None,
        branches: None,
        reads: None,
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

#[test]
fn an_answer_cut_off_part_way_is_a_pause_not_an_error() {
    let line = "the answer from https://x.atlassian.net was cut off: error decoding response body for url (https://x.atlassian.net/rest/api/3/search/jql)";
    assert_eq!(errors_after("cut", &failed(line)), 0);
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
    let mut conn = prw_core::store::open(&state_dir.db()).unwrap();
    let reg = Registry::default();

    let mut jira = MockJiraRest::new();
    jira.expect_site()
        .return_const("https://j.test".to_string());
    jira.expect_get().returning(|path| {
        Ok(match path {
            "/rest/api/3/myself" => json!({"accountId": "me", "displayName": "Me"}),
            "/rest/api/3/field" | "/rest/api/3/status" => json!([]),
            _ => Value::Null,
        })
    });
    jira.expect_search().returning(|_| Ok(json!({})));
    let claude = MockClaudeLink::new();
    let notifier = MockNotifier::new();
    let sessions = MockSessions::new();
    let programs = MockPrograms::new();

    let step = Check {
        state_dir: &state_dir,
        sessions: &sessions,
        programs: &programs,
        claude: &claude,
        notifier: &notifier,
        git: None,
        branches: None,
        reads: None,
        now: 1_000_000,
    }
    .run(&reg, &mut conn, Ok(&jira));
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
    let mut conn = prw_core::store::open(&state_dir.db()).unwrap();
    let now = 1_762_074_000;
    Read::keep(
        &mut conn,
        &json!({"at": clock::stamp(now - 10), "rows": [{"key": "PRJ-1"}]}),
    );

    let sessions = MockSessions::new();
    let programs = MockPrograms::new();
    let claude = MockClaudeLink::new();
    let notifier = MockNotifier::new();
    let mut untouched = MockJiraRest::new();
    untouched.expect_get().times(0);
    untouched.expect_search().times(0);
    Check {
        state_dir: &state_dir,
        sessions: &sessions,
        programs: &programs,
        claude: &claude,
        notifier: &notifier,
        git: None,
        branches: None,
        reads: None,
        now,
    }
    .opened(&mut conn, Ok(&untouched));
    assert_eq!(Read::kept(&conn)["at"], json!(clock::stamp(now - 10)));

    let mut fresh = MockJiraRest::new();
    fresh
        .expect_site()
        .return_const("https://j.test".to_string());
    fresh.expect_get().returning(|path| {
        Ok(match path {
            "/rest/api/3/myself" => json!({"accountId": "me", "displayName": "Me"}),
            "/rest/api/3/field" | "/rest/api/3/status" => json!([]),
            _ => Value::Null,
        })
    });
    fresh.expect_search().returning(|_| {
        Ok(json!({"issues": [{
            "key": "PRJ-1",
            "fields": {
                "summary": "One",
                "status": {"name": "To Do", "statusCategory": {"key": "new"}},
                "issuetype": {"name": "Story", "subtask": false},
                "assignee": {"accountId": "me", "displayName": "Me"},
            }
        }], "isLast": true}))
    });
    Check {
        state_dir: &state_dir,
        sessions: &sessions,
        programs: &programs,
        claude: &claude,
        notifier: &notifier,
        git: None,
        branches: None,
        reads: None,
        now,
    }
    .read_now(&mut conn, Ok(&fresh));
    assert_eq!(Read::kept(&conn)["at"], json!(clock::stamp(now)));

    let mut failing = MockJiraRest::new();
    failing
        .expect_site()
        .return_const("https://j.test".to_string());
    failing.expect_get().returning(|_| Err(failed("down")));
    Check {
        state_dir: &state_dir,
        sessions: &sessions,
        programs: &programs,
        claude: &claude,
        notifier: &notifier,
        git: None,
        branches: None,
        reads: None,
        now: now + 5,
    }
    .read_now(&mut conn, Ok(&failing));
    let kept = Read::kept(&conn);
    assert_eq!(kept["rows"][0]["key"], json!("PRJ-1"));
    assert_eq!(kept["failedAt"], json!(clock::stamp(now + 5)));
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
    let mut conn = prw_core::store::open(&state_dir.db()).unwrap();
    let session = prw_sessions::record::Record {
        id: "PRJ-7-build".into(),
        kind: prw_core::session::Kind::Build,
        key: "PRJ-7".into(),
        job: "build".into(),
        claude: conv_id.into(),
        state: "working".into(),
        cli: prw_core::cli::Cli::Agy,
        folder: dir.display().to_string(),
        ..prw_sessions::record::Record::default()
    };
    prw_sessions::record::Record::claim(&mut conn, &session, false).unwrap();

    let prev_home = std::env::var_os("HOME");
    std::env::set_var("HOME", &home);

    let lines = Check::handover_limited(
        &state_dir,
        &mut conn,
        &prw_core::claudelink::MockClaudeLink::new(),
        &prw_core::notifier::MockNotifier::new(),
        None,
        1_000_000,
    );

    match prev_home {
        Some(v) => std::env::set_var("HOME", v),
        None => std::env::remove_var("HOME"),
    }

    assert!(lines.is_empty(), "{lines:?}");
    assert_eq!(
        prw_core::keep::Keep::on(&conn)
            .note_get("plan-until", "agy")
            .unwrap(),
        None
    );
    let _ = std::fs::remove_dir_all(&dir);
}
