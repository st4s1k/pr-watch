//! Part 2 of "Sessions and the self-check in Rust", end to end with the clock set by `PRW_NOW`: a fix session no
//! record knows ends once its ticket is closed, its PR is merged and it is an hour old; a key that stays in a state
//! past its limit is a Health problem (`late`); an old state folder is named in Errors until it is gone.
use crate::common;

use common::jiraworld::issue;
use common::ticketworld::{check, github, jira_of, sub, world, T0};
use common::{wait, PRW};
use serde_json::{json, Value};
use testkit::Sandbox;

const SESSION: &str = "API-2-orders-121-fix";

fn stray(w: &common::World, now: &str) {
    *w.now.borrow_mut() = now.into();
    let args = [
        "host", SESSION, "--job", "fix", "--ticket", "API-2", "--pr", "121", "--", "claude",
    ];
    assert_eq!(w.run(&[], "", &args).code, 0);
}

/// The story and its subtask API-2 in `status`, both yours.
fn family(status: (&str, &str)) -> [Value; 2] {
    [
        issue(
            "API-1",
            "The story",
            "Story",
            ("In Progress", "indeterminate"),
            Some("active"),
        ),
        sub("API-2", status, "API-1"),
    ]
}

fn running(w: &common::World) -> bool {
    w.s.prw(&["sessions", "--json"]).json()["sessions"]
        .as_array()
        .unwrap()
        .iter()
        .any(|one| one["id"] == SESSION)
}

#[test]
fn a_fix_session_no_record_knows_ends_when_its_work_is_over_and_it_is_an_hour_old() {
    let jira = jira_of(&family(("Done", "done")));
    let w = world(&jira);
    github(&w, &[(121, "API-2", "open")]);
    stray(&w, T0);
    check(&w, T0);
    github(&w, &[(121, "API-2", "merged")]);
    // Ticket closed and PR merged, but only half an hour old: it stays.
    check(&w, "2026-11-02T09:30:00Z");
    assert!(running(&w), "a young session stays");
    // An hour old: ended, and the check says so.
    let report = check(&w, "2026-11-02T10:05:00Z");
    assert!(
        report.to_string().contains("the session on API-2 ended"),
        "{report}"
    );
    assert!(wait(|| !running(&w)), "ended");
}

#[test]
fn a_fix_session_whose_ticket_is_still_open_is_left_alone() {
    let jira = jira_of(&family(("In Progress", "indeterminate")));
    let w = world(&jira);
    github(&w, &[(121, "API-2", "open")]);
    stray(&w, T0);
    check(&w, T0);
    github(&w, &[(121, "API-2", "merged")]);
    check(&w, "2026-11-02T12:00:00Z");
    assert!(running(&w));
}

fn health(s: &Sandbox, now: &str) -> Value {
    s.prw_with(&[("PRW_NOW", now)], "", &["health", "--json"])
        .json()
}

#[test]
fn a_key_past_its_states_limit_is_a_late_health_problem() {
    let s = Sandbox::new(PRW);
    s.config(r#"{"me": "me", "repos": [{"repo": "acme/orders", "name": "orders"}]}"#);
    let picture = json!({"key": "orders#182", "mine": true, "behind_main": true, "head": "h1", "base": "main", "reviews": []});
    let body = json!({"pictures": [picture]}).to_string();
    let sent = s.prw_with(&[("PRW_NOW", T0)], &body, &["state", "pictures", "--json"]);
    assert_eq!(sent.code, 0, "{}", sent.err);
    let late = |found: &Value| {
        found["problems"]
            .as_array()
            .unwrap()
            .iter()
            .find(|one| one["rule"] == "late")
            .cloned()
    };
    // Behind main may last 25 minutes.
    assert!(late(&health(&s, "2026-11-02T09:10:00Z")).is_none());
    let found = late(&health(&s, "2026-11-02T09:30:00Z")).expect("late");
    assert_eq!(
        found["line"],
        "pr orders#182 in Behind main since 09:00 UTC: 30 min, limit 25 min, owner app · app · late"
    );
    // A day later it is no longer looked at.
    assert!(late(&health(&s, "2026-11-03T10:00:00Z")).is_none());
}

#[test]
fn in_review_with_its_pass_coming_is_not_late() {
    let s = Sandbox::new(PRW);
    s.config(r#"{"me": "me", "repos": [{"repo": "acme/orders", "name": "orders"}]}"#);
    let picture = |at: &str, head: &str| {
        let one =
            json!({"key": "orders#182", "mine": true, "head": head, "base": "main", "reviews": []});
        let body = json!({"pictures": [one]}).to_string();
        let run = s.prw_with(&[("PRW_NOW", at)], &body, &["state", "pictures", "--json"]);
        assert_eq!(run.code, 0, "{}", run.err);
    };
    let pass = |word: &str| {
        let args = ["state", "move", "pass", "orders#182", word, "--by", "app"];
        assert_eq!(s.prw_with(&[("PRW_NOW", T0)], "", &args).code, 0);
    };
    let late = |now: &str| {
        health(&s, now)["problems"]
            .as_array()
            .unwrap()
            .iter()
            .any(|one| one["rule"] == "late")
    };
    picture(T0, "h1");
    pass("queue");
    picture("2026-11-02T09:01:00Z", "h2");
    assert!(!late("2026-11-02T09:30:00Z"), "the pass is queued");
    pass("drop");
    assert!(late("2026-11-02T09:30:00Z"), "no pass is coming");
}

#[test]
fn an_old_state_folder_is_named_in_errors_until_it_is_gone() {
    let s = Sandbox::new(PRW);
    let old = s.home().join("Library/Application Support/PR Watch/state");
    std::fs::create_dir_all(&old).unwrap();
    s.config(r#"{"me": "me", "repos": []}"#);
    let errors = |now: &str| {
        s.prw_with(&[("PRW_NOW", now)], "", &["check", "--once"]);
        s.prw(&["errors", "--json"]).json()
    };
    let named = errors(T0);
    let record = named["errors"]
        .as_array()
        .unwrap()
        .iter()
        .find(|one| one["source"] == "state folder")
        .unwrap_or_else(|| panic!("{named}"))
        .clone();
    let folder = old.canonicalize().unwrap();
    assert_eq!(
        record["message"],
        format!(
            "{} is PR Watch's old folder and nothing uses it.",
            folder.display()
        )
    );
    assert_eq!(record["fixHint"], format!("rm -rf '{}'", folder.display()));
    // Gone: the record works again at the next look (15 minutes on).
    std::fs::remove_dir_all(&old).unwrap();
    let after = errors("2026-11-02T09:30:00Z");
    assert!(
        after["errors"]
            .as_array()
            .unwrap()
            .iter()
            .all(|one| one["source"] != "state folder" || one["recoveredAt"] != Value::Null),
        "{after}"
    );
}
