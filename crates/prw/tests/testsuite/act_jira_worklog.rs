//! The act of a worklog by hand, on its own: `prw jira worklog <KEY> <time> [--comment] [--started] [--dry-run]` posts
//! one worklog (seconds, start, comment) and nothing else; `--dry-run` prints the request and sends nothing; a time
//! in the wrong shape is refused in plain words before anything is sent; and the guard keeps the word from every
//! session: only prw logs time.
use crate::common;

use common::PRW;
use serde_json::{json, Value};
use testkit::{FakeJira, Sandbox};

fn world() -> (FakeJira, Sandbox) {
    let jira = FakeJira::start(&[
        ("GET /rest/api/3/issue/API-1/worklog", r#"{"worklogs": []}"#),
        ("POST /rest/api/3/issue/API-1/worklog", r#"{"id": "900"}"#),
    ]);
    let s = Sandbox::new(PRW);
    s.config(&json!({"jira_site": jira.url}).to_string());
    s.jira_login();
    (jira, s)
}

#[test]
fn a_dry_run_prints_the_request_and_sends_nothing() {
    let (jira, s) = world();
    let run = s.prw(&["jira", "worklog", "API-1", "1h 30m", "--dry-run"]);
    assert_eq!(run.code, 0, "{}", run.err);
    assert!(run.out.contains("timeSpentSeconds: 5400"), "{}", run.out);
    assert!(jira.writes().is_empty(), "a dry run sends no write");
}

#[test]
fn the_time_is_minutes_hours_and_minutes_or_seconds() {
    let (_, s) = world();
    for (said, seconds) in [
        ("90m", 5400),
        ("1h 30m", 5400),
        ("5400", 5400),
        ("2h", 7200),
    ] {
        let run = s.prw(&["jira", "worklog", "API-1", said, "--dry-run"]);
        assert!(
            run.out.contains(&format!("timeSpentSeconds: {seconds}")),
            "{said}: {}",
            run.out
        );
    }
}

#[test]
fn a_time_in_the_wrong_shape_is_refused_in_plain_words_and_nothing_is_sent() {
    let (jira, s) = world();
    for bad in ["soon", "1.5h", "0", "-5m", ""] {
        let run = s.prw(&["jira", "worklog", "API-1", bad]);
        assert_ne!(run.code, 0, "{bad:?}");
        assert!(run.err.contains("time"), "{bad:?}: {}", run.err);
    }
    assert!(jira.writes().is_empty());
}

#[test]
fn one_worklog_is_posted_with_its_seconds_start_and_comment() {
    let (jira, s) = world();
    let run = s.prw(&[
        "jira",
        "worklog",
        "API-1",
        "90m",
        "--comment",
        "Corrected by hand",
        "--started",
        "2026-11-04T09:00:00Z",
    ]);
    assert_eq!(run.code, 0, "{}", run.err);
    let writes = jira.writes();
    assert_eq!(writes.len(), 1, "one worklog and nothing else");
    assert_eq!(writes[0].path, "/rest/api/3/issue/API-1/worklog");
    let body: Value = serde_json::from_str(&writes[0].body).unwrap();
    assert_eq!(body["timeSpentSeconds"], 5400);
    assert_eq!(body["started"], "2026-11-04T09:00:00.000+0000");
    assert_eq!(body["comment"]["type"], "doc");
    assert!(body["comment"].to_string().contains("Corrected by hand"));
}

#[test]
fn a_session_may_not_log_time() {
    let (_, s) = world();
    for kind in ["plan", "build", "fix", "check", "conflict", "review"] {
        let limits =
            json!({"kind": kind, "folders": [s.home()], "jira_keys": ["API-1"]}).to_string();
        let call = json!({"tool_name": "Bash", "tool_input": {"command": "prw jira worklog API-1 1h"}, "cwd": s.home()});
        let run = s.prw_with(&[], &call.to_string(), &["guard", &limits]);
        assert_eq!(run.code, 2, "{kind}: {}", run.err);
    }
}

fn said(text: &str) -> Value {
    json!({"type": "doc", "version": 1, "content": [{"type": "paragraph", "content": [{"type": "text", "text": text}]}]})
}

/// A fake Jira whose worklog list answers empty first, then holds `there` (a worklog's start and words).
fn world_with_a_worklog_after_the_first_post(started: &str, words: &str) -> (FakeJira, Sandbox) {
    let listed = json!({"worklogs": [{"id": "900", "started": started, "comment": said(words)}]});
    let jira = FakeJira::start(&[
        ("GET /rest/api/3/issue/API-1/worklog", r#"{"worklogs": []}"#),
        ("GET /rest/api/3/issue/API-1/worklog", &listed.to_string()),
        ("POST /rest/api/3/issue/API-1/worklog", r#"{"id": "900"}"#),
    ]);
    let s = Sandbox::new(PRW);
    s.config(&json!({"jira_site": jira.url}).to_string());
    s.jira_login();
    (jira, s)
}

fn by_hand(s: &Sandbox, started: &str) -> testkit::Run {
    s.prw(&[
        "jira",
        "worklog",
        "API-1",
        "90m",
        "--comment",
        "Corrected by hand",
        "--started",
        started,
    ])
}

#[test]
fn a_worklog_run_twice_reaches_jira_once_and_the_repeat_says_already_there() {
    // Jira shows the start in its own zone: 10:00 at +0100 is 09:00 at +0000
    let (jira, s) = world_with_a_worklog_after_the_first_post(
        "2026-11-04T10:00:00.000+0100",
        "Corrected by hand",
    );
    assert_eq!(by_hand(&s, "2026-11-04T09:00:00Z").code, 0);
    let again = by_hand(&s, "2026-11-04T09:00:00Z");
    assert_eq!(again.code, 0, "{}", again.err);
    assert!(again.out.starts_with("Already there 900"), "{}", again.out);
    assert_eq!(jira.writes().len(), 1, "the repeat posts nothing");
}

#[test]
fn a_worklog_with_another_start_or_other_words_is_posted() {
    let (jira, s) = world_with_a_worklog_after_the_first_post(
        "2026-11-04T09:00:00.000+0000",
        "Corrected by hand",
    );
    assert_eq!(by_hand(&s, "2026-11-04T09:00:00Z").code, 0);
    assert_eq!(by_hand(&s, "2026-11-04T11:00:00Z").code, 0);
    assert_eq!(jira.writes().len(), 2, "a different start is a new worklog");
}

#[test]
fn a_worklog_comment_names_a_person_with_a_mention() {
    let jira = FakeJira::start(&[
        ("GET /rest/api/3/issue/API-1/worklog", r#"{"worklogs": []}"#),
        ("GET /rest/api/3/user/search?query=Zed", "[]"),
        ("POST /rest/api/3/issue/API-1/worklog", r#"{"id": "900"}"#),
        (
            "GET /rest/api/3/user/search?query=AnnLee",
            r#"[{"accountId":"a-1","displayName":"AnnLee","active":true}]"#,
        ),
    ]);
    let s = Sandbox::new(PRW);
    s.config(&json!({"jira_site": jira.url}).to_string());
    s.jira_login();

    let plain = s.prw(&["jira", "worklog", "API-1", "30m"]);
    assert_eq!(plain.code, 0, "{}", plain.err);
    let first: Value = serde_json::from_str(&jira.writes()[0].body).unwrap();
    assert!(first.get("comment").is_none(), "no comment key: {first}");
    assert!(
        jira.seen()
            .iter()
            .all(|one| !one.path.contains("user/search")),
        "no lookup without a name"
    );

    let wrong = s.prw(&["jira", "worklog", "API-1", "90m", "--comment", "with @Zed"]);
    assert_eq!(wrong.code, 1, "{}", wrong.err);
    assert_eq!(jira.writes().len(), 1, "a wrong name logs nothing");

    let run = s.prw(&[
        "jira",
        "worklog",
        "API-1",
        "90m",
        "--comment",
        "with @AnnLee",
    ]);
    assert_eq!(run.code, 0, "{}", run.err);
    let body: Value = serde_json::from_str(&jira.writes()[1].body).unwrap();
    assert_eq!(
        body["comment"]["content"][0]["content"][1],
        json!({"type": "mention", "attrs": {"id": "a-1", "text": "@AnnLee"}}),
        "{body}"
    );
}
