//! The flow rules `missed` and `truth` of Health, end to end with the clock set by `PRW_NOW`: a kept move that
//! expects a later one which does not come in its time (a merged PR whose ticket's step does not finish), and a kept
//! state GitHub or Jira contradicts. (`late` is in sessions_end_and_flow.rs.)
use crate::common;

use common::jiraworld::issue;
use common::ticketworld::{check, jira_of, sub, world, T0};
use common::PRW;
use serde_json::{json, Value};
use testkit::Sandbox;

const CONFIG: &str = r#"{"me": "me", "repos": [{"repo": "acme/orders", "name": "orders"}]}"#;

fn health(s: &Sandbox, now: &str) -> Value {
    s.prw_with(&[("PRW_NOW", now)], "", &["health", "--json"])
        .json()
}

/// The problem of `rule` Health lists, if any.
fn found(s: &Sandbox, now: &str, rule: &str) -> Option<String> {
    health(s, now)["problems"]
        .as_array()
        .unwrap()
        .iter()
        .find(|one| one["rule"] == rule)
        .map(|one| one["line"].as_str().unwrap().into())
}

fn pictures(s: &Sandbox, now: &str, list: &[Value]) {
    let body = json!({"pictures": list}).to_string();
    let run = s.prw_with(&[("PRW_NOW", now)], &body, &["state", "pictures", "--json"]);
    assert_eq!(run.code, 0, "{}", run.err);
}

fn open(number: u32, ticket: &str) -> Value {
    json!({"key": format!("orders#{number}"), "mine": true, "head": "h1", "base": "main", "reviews": [],
        "ticket": ticket})
}

fn merged(number: u32, ticket: &str) -> Value {
    json!({"key": format!("orders#{number}"), "mine": true, "head": "h1", "base": "main", "reviews": [],
        "ticket": ticket, "merged": true})
}

fn step(s: &Sandbox, now: &str, key: &str, events: &[&str]) {
    for event in events {
        let by = if *event == "build_it" {
            "you"
        } else {
            "session:t"
        };
        let run = s.prw_with(
            &[("PRW_NOW", now)],
            "",
            &["state", "move", "step", key, event, "--by", by],
        );
        assert_eq!(run.code, 0, "{event}: {}{}", run.out, run.err);
    }
}

/// A ticket's step in PR open: read, plan, written, build, test, the PR.
const TO_PR: [&str; 6] = ["read", "plan", "written", "build_it", "test", "pr_opened"];

#[test]
fn a_merged_pr_whose_ticket_step_does_not_finish_in_10_minutes_is_a_missed_move() {
    let s = Sandbox::new(PRW);
    s.config(CONFIG);
    step(&s, T0, "API-5", &TO_PR);
    pictures(&s, T0, &[open(182, "API-5")]);
    pictures(&s, T0, &[merged(182, "API-5")]);

    // within the 10 minutes nothing is missed
    assert_eq!(found(&s, "2026-11-02T09:10:00Z", "missed"), None);
    let line = found(&s, "2026-11-02T09:11:00Z", "missed").expect("missed");
    assert_eq!(
        line,
        "API-5 pr Merged since 09:00 UTC: no step Finishing after 10 min · app · missed"
    );

    // the step finishes (late): the move came, and nothing is missed any more
    step(&s, "2026-11-02T09:12:00Z", "API-5", &["merged"]);
    assert_eq!(found(&s, "2026-11-02T09:30:00Z", "missed"), None);
    // after a day it is no longer looked at
    assert_eq!(found(&s, "2026-11-03T10:00:00Z", "missed"), None);
}

#[test]
fn a_merged_pr_expects_no_step_while_its_ticket_has_another_pr_open_or_has_no_step() {
    let s = Sandbox::new(PRW);
    s.config(CONFIG);
    // API-6 has a second PR still open; API-7 has no step at all; a PR with no ticket has none to finish
    step(&s, T0, "API-6", &TO_PR);
    pictures(
        &s,
        T0,
        &[
            open(183, "API-6"),
            open(184, "API-6"),
            open(185, "API-7"),
            open(186, ""),
        ],
    );
    pictures(
        &s,
        T0,
        &[
            merged(183, "API-6"),
            open(184, "API-6"),
            merged(185, "API-7"),
            merged(186, ""),
        ],
    );
    assert_eq!(found(&s, "2026-11-02T09:30:00Z", "missed"), None);
}

#[test]
fn a_pr_state_github_contradicts_is_a_truth_problem_once_it_is_over_10_minutes_old() {
    let s = Sandbox::new(PRW);
    s.config(CONFIG);
    // kept Merged, while GitHub still says open
    pictures(&s, T0, &[open(190, "")]);
    let moved = s.prw_with(
        &[("PRW_NOW", T0)],
        "",
        &[
            "state",
            "move",
            "pr",
            "orders#190",
            "merged",
            "--by",
            "check",
        ],
    );
    assert_eq!(moved.code, 0, "{}{}", moved.out, moved.err);
    // a kept state under 10 minutes old is left for the next look
    pictures(&s, "2026-11-02T09:05:00Z", &[open(190, "")]);
    assert_eq!(found(&s, "2026-11-02T09:08:00Z", "truth"), None);
    // GitHub's word is 10 minutes old or less, the state is older
    pictures(&s, "2026-11-02T09:20:00Z", &[open(190, "")]);
    let line = found(&s, "2026-11-02T09:22:00Z", "truth").expect("truth");
    assert_eq!(
        line,
        "orders#190: the app says Merged since 09:00 UTC: GitHub says open · app · truth"
    );
    // GitHub's word is old: no facts, no problem
    assert_eq!(found(&s, "2026-11-02T09:40:00Z", "truth"), None);
    // a state that holds what GitHub says is no problem
    pictures(&s, "2026-11-02T09:45:00Z", &[merged(190, "")]);
    assert_eq!(found(&s, "2026-11-02T09:46:00Z", "truth"), None);
}

#[test]
fn a_ticket_step_jira_contradicts_is_a_truth_problem() {
    let tickets = [
        issue(
            "API-1",
            "The story",
            "Story",
            ("In Progress", "indeterminate"),
            Some("active"),
        ),
        sub("API-2", ("To Do", "new"), "API-1"),
    ];
    let jira = jira_of(&tickets);
    let w = world(&jira);
    // the app keeps API-2 in Finishing; Jira has it in To Do
    step(
        &w.s,
        T0,
        "API-2",
        &[
            "read",
            "plan",
            "written",
            "build_it",
            "test",
            "pr_opened",
            "merged",
        ],
    );
    check(&w, "2026-11-02T09:20:00Z");
    let line = found(&w.s, "2026-11-02T09:22:00Z", "truth").expect("truth");
    assert_eq!(
        line,
        "API-2: the app says Finishing since 09:00 UTC: Jira says To Do · app · truth"
    );
}
