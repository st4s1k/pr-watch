//! The act of a worklog by hand, on its own: `prw jira worklog <KEY> <time> [--comment] [--started] [--dry-run]` posts
//! one worklog (seconds, start, comment) and nothing else; `--dry-run` prints the request and sends nothing; a time
//! in the wrong shape is refused in plain words before anything is sent; and the guard keeps the word from every
//! session: only prw logs time.
use crate::common;

use common::PRW;
use serde_json::{json, Value};
use testkit::{FakeJira, Sandbox};

fn world() -> (FakeJira, Sandbox) {
    let jira = FakeJira::start(&[("POST /rest/api/3/issue/API-1/worklog", r#"{"id": "900"}"#)]);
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
