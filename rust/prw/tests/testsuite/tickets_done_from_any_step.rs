//! A ticket goes to Done when Jira shows a Done status, from any step (dev/specs/ticket-states.md, state 12): a
//! working step, a waiting step, Not yours and a parked row, each from a check's picture. Nothing is written to Jira.
use crate::common;

use common::jiraworld::issue;
use common::ticketworld::{check, jira_of, kept, world};
use common::World;
use serde_json::Value;

const DONE: (&str, &str) = ("Done", "done");
const OPEN: (&str, &str) = ("In Progress", "indeterminate");

fn story(key: &str, status: (&str, &str)) -> Value {
    issue(key, "A story", "Story", status, Some("active"))
}

/// `key` walks `events`, each by the word that may say it.
fn walk(w: &World, key: &str, events: &[&str]) {
    for event in events {
        let by = match *event {
            "claimed" | "build_it" => "you",
            _ => "session:t",
        };
        let run = w.run(&[], "", &["state", "move", "step", key, event, "--by", by]);
        assert_eq!(run.code, 0, "{key} {event}: {}", run.err);
    }
}

fn step_of(w: &World, key: &str) -> String {
    kept(w, key)["state"].as_str().unwrap_or("").to_string()
}

#[test]
fn jira_done_ends_a_ticket_at_every_kind_of_step() {
    let mine = [
        story("API-1", DONE),
        story("API-2", DONE),
        story("API-3", DONE),
        story("API-4", DONE),
        story("API-5", DONE),
        story("API-6", OPEN),
    ];
    let jira = jira_of(&mine);
    let w = world(&jira);
    walk(
        &w,
        "API-1",
        &["read", "plan", "written", "build_it", "test"],
    );
    walk(&w, "API-2", &["wait"]);
    walk(&w, "API-3", &["plan", "claimed"]);
    walk(&w, "API-4", &["plan"]);
    let refused = w.run(
        &[],
        "",
        &[
            "state",
            "move",
            "step",
            "API-4",
            "pr_opened",
            "--by",
            "session:t",
        ],
    );
    assert_eq!(refused.code, 1, "the bad move parks the row");
    assert_eq!(kept(&w, "API-4")["parked"], true);
    walk(
        &w,
        "API-5",
        &[
            "plan",
            "written",
            "build_it",
            "test",
            "pr_opened",
            "merged",
            "delivered",
        ],
    );
    walk(&w, "API-6", &["plan"]);
    let before = jira.writes().len();
    check(&w, "2026-11-06T09:00:00Z");
    for key in ["API-1", "API-2", "API-3", "API-4", "API-5"] {
        assert_eq!(step_of(&w, key), "done", "{key}");
    }
    assert_eq!(kept(&w, "API-4")["parked"], false, "a move clears the mark");
    assert_eq!(step_of(&w, "API-6"), "plan", "Jira is not Done: it stays");
    assert_eq!(jira.writes().len(), before, "nothing is written to Jira");
}
