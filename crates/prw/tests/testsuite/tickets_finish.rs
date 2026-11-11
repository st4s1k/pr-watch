//! The end of a ticket's work, end to end: `prw` run as a program in the sandbox with the fake Jira, the fake gh and the
//! fake claude. The merge brings the build session back with the word to finish the delivery (once, and only with
//! Finish in Jira on), a teammate's comment brings it back with the comment (once per comment, never your own), and
//! `prw step <KEY> pr` asks Jira first: a ticket that left you or is Done stops the session with exit 3.
use crate::common;

use common::jiraworld::{base, issue, page, start, SEARCH};
use common::ticketworld::{check, check_with, github, kept, say, sent, world, CHECKS, MOVES, T0};
use common::World;
use serde_json::{json, Value};
use testkit::FakeJira;

const TO_TEST: [&str; 4] = ["plan", "written", "build_it", "test"];

fn one_task() -> Vec<Value> {
    vec![issue(
        "API-2",
        "Add the thing",
        "Task",
        ("In Progress", "indeterminate"),
        Some("active"),
    )]
}

/// The usual Jira world of one task, and these routes more (each listed again is the next answer).
fn jira_with(extra: &[(&str, String)]) -> FakeJira {
    let mine = one_task();
    let mut routes = base(&mine);
    for _ in 0..CHECKS {
        routes.extend([(SEARCH.into(), page(&mine)), (SEARCH.into(), page(&[]))]);
    }
    routes.extend(
        extra
            .iter()
            .map(|(route, body)| (route.to_string(), body.clone())),
    );
    start(&routes)
}

fn walk(w: &World, events: &[&str]) {
    for event in events {
        let by = if *event == "build_it" {
            "you"
        } else {
            "session:t"
        };
        let run = w.run(
            &[],
            "",
            &["state", "move", "step", "API-2", event, "--by", by],
        );
        assert_eq!(run.code, 0, "{event}: {}", run.err);
    }
}

/// A ticket at pr with its build session ended, as the check leaves it.
fn at_pr(w: &World) -> String {
    github(w, &[(167, "API-2", "open")]);
    walk(w, &["plan", "written", "build_it", "test", "pr_opened"]);
    let folder = w.folder("build").display().to_string();
    let id = w.start("b", "build", &["--ticket", "API-2", "--folder", &folder])["id"]
        .as_str()
        .unwrap()
        .to_string();
    check(w, "2026-11-02T09:01:00Z");
    assert_ne!(w.state_of(&id), "ended", "its PR is open: it runs on");
    id
}

/// The program of session `id` quits twice (a program that ends with no done is started again once): it is over.
fn end(w: &World, id: &str) {
    for _ in 0..2 {
        w.s.prw(&["send", id, "quit"]);
        assert!(common::wait(|| w
            .sessions()
            .iter()
            .all(|one| one["id"] != id)));
        assert_eq!(w.event("b", id, "end", "").code, 0);
    }
    assert_eq!(w.state_of(id), "ended");
}

/// How many lines the build session `at_pr` started (tag `b`) was typed with this word.
fn heard(w: &World, word: &str) -> usize {
    let log = std::fs::read_to_string(w.log("b")).unwrap_or_default();
    log.lines().filter(|line| line.contains(word)).count()
}

#[test]
fn the_merge_tells_the_running_session_to_finish_once() {
    let jira = jira_with(&[]);
    let w = world(&jira);
    at_pr(&w);
    github(&w, &[(167, "API-2", "merged")]);
    check_with(&w, "2026-11-02T09:02:00Z", "fin");
    assert_eq!(kept(&w, "API-2")["state"], "finishing");
    assert!(common::wait(|| heard(&w, "API-2's PR #167 merged") == 1));
    assert!(heard(&w, "After the merge") == 1 && heard(&w, "step API-2 done") == 1);

    // the same picture again tells nothing more, and the session's word ends it
    check_with(&w, "2026-11-02T09:03:00Z", "fin");
    assert_eq!(heard(&w, "API-2's PR #167 merged"), 1);
    assert_eq!(say(&w, ("x", "fin"), &["step", "API-2", "done"]).code, 0);
    assert_eq!(kept(&w, "API-2")["state"], "done");
}

#[test]
fn with_finish_in_jira_off_the_merge_tells_no_session() {
    let jira = jira_with(&[]);
    let w = world(&jira);
    let moves: Value = serde_json::from_str(MOVES).unwrap();
    w.s.config(
        &json!({"jira_site": jira.url, "me": "me", "check_interval": 0,
            "repos": [{"repo": "acme/orders", "name": "orders"}],
            "tickets": {"jira_moves": moves, "finish_in_jira": false}})
        .to_string(),
    );
    at_pr(&w);
    github(&w, &[(167, "API-2", "merged")]);
    check_with(&w, "2026-11-02T09:02:00Z", "fin");
    assert_eq!(kept(&w, "API-2")["state"], "finishing");
    assert!(heard(&w, "merged") == 0, "no word to the session");
}

#[test]
fn a_session_that_did_not_say_done_in_two_hours_is_one_error_ends_and_the_step_is_over() {
    let jira = jira_with(&[]);
    let w = world(&jira);
    let id = at_pr(&w);
    github(&w, &[(167, "API-2", "merged")]);
    check_with(&w, "2026-11-02T09:02:00Z", "late");
    assert!(common::wait(|| heard(&w, "merged") >= 1));
    assert!(
        common::wait(|| w.state_of(&id) != "ended"),
        "told, so it runs"
    );
    // only the delivery's errors: the fake gh has no answer for the reviewers lookup
    let errors = |w: &World| {
        let all = w.run(&[], "", &["errors", "--json"]).json()["errors"].clone();
        let ours: Vec<Value> = all
            .as_array()
            .unwrap()
            .iter()
            .filter(|e| e["message"].as_str().unwrap().contains("API-2:"))
            .cloned()
            .collect();
        Value::Array(ours)
    };

    check_with(&w, "2026-11-02T11:01:00Z", "late");
    assert_eq!(errors(&w).as_array().unwrap().len(), 0, "not yet two hours");
    assert_ne!(w.state_of(&id), "ended");

    check_with(&w, "2026-11-02T11:03:00Z", "late");
    let list = errors(&w);
    let list = list.as_array().unwrap();
    assert_eq!(list.len(), 1, "{list:?}");
    let message = list[0]["message"].as_str().unwrap();
    assert!(
        message.contains("API-2: its session did not finish the delivery after PR #167 merged"),
        "{message}"
    );
    assert!(
        common::wait(|| w.state_of(&id) == "ended"),
        "the session ends"
    );
    assert_eq!(kept(&w, "API-2")["state"], "over", "the step is over");

    check_with(&w, "2026-11-02T11:04:00Z", "late");
    assert_eq!(
        errors(&w).as_array().unwrap().len(),
        1,
        "once, not at each check"
    );
    assert_eq!(heard(&w, "API-2's PR #167 merged"), 1, "no second word");
}

#[test]
fn a_ticket_at_finishing_with_no_plan_or_build_session_is_over_at_the_next_check_with_no_error() {
    let jira = jira_with(&[]);
    let w = world(&jira);
    github(&w, &[(167, "API-2", "open")]);
    walk(&w, &["plan", "written", "build_it", "test", "pr_opened"]);
    check(&w, "2026-11-02T09:01:00Z");
    github(&w, &[(167, "API-2", "merged")]);
    check_with(&w, "2026-11-02T09:02:00Z", "late");
    assert_eq!(kept(&w, "API-2")["state"], "over", "nobody finishes it");

    check_with(&w, "2026-11-02T11:04:00Z", "late");
    let errors = w.run(&[], "", &["errors", "--json"]).json()["errors"].clone();
    let late: Vec<&Value> = errors
        .as_array()
        .unwrap()
        .iter()
        .filter(|e| e["message"].as_str().unwrap().contains("did not finish"))
        .collect();
    assert!(late.is_empty(), "nobody was told: {late:?}");
    assert_eq!(kept(&w, "API-2")["state"], "over");
}

fn comment(id: &str, who: &str, text: &str) -> Value {
    json!({"id": id, "created": "2026-11-02T09:05:00.000+0000", "author": {"displayName": who},
        "body": {"type": "doc", "version": 1, "content": [{"type": "paragraph",
            "content": [{"type": "text", "text": text}]}]}})
}

/// The Jira world of a teammate's comment (id 9) and your own (id 8) that arrive at the second check.
fn commented() -> FakeJira {
    let none = json!({"comments": [], "total": 0}).to_string();
    let theirs = json!({"comments": [comment("9", "Ana", "Please check the null case"),
        comment("8", "Me", "The status comment")], "total": 2})
    .to_string();
    let route = "GET /rest/api/3/issue/API-2/comment";
    jira_with(&[(route, none), (route, theirs)])
}

#[test]
fn a_teammates_comment_is_typed_into_the_running_session_once_and_your_own_is_not() {
    let jira = commented();
    let w = world(&jira);
    at_pr(&w);
    assert_eq!(
        heard(&w, "teammate"),
        0,
        "the first read only marks what is there"
    );
    check_with(&w, "2026-11-02T09:02:00Z", "back");
    assert!(common::wait(|| heard(&w, "teammate commented") == 1));
    assert_eq!(heard(&w, "Please check the null case"), 1);
    assert_eq!(heard(&w, "The status comment"), 0);

    // the same comment again tells nothing more
    check_with(&w, "2026-11-02T09:03:00Z", "back");
    assert_eq!(heard(&w, "teammate commented"), 1);
}

#[test]
fn a_teammates_comment_brings_an_ended_session_back_with_the_same_conversation() {
    let jira = commented();
    let w = world(&jira);
    let id = at_pr(&w);
    let claude = w.sheet().into_iter().find(|one| one["id"] == id).unwrap()["claude"].clone();
    end(&w, &id);
    check_with(&w, "2026-11-02T09:02:00Z", "back");
    assert!(common::wait(|| !sent(&w, "back", "teammate").is_empty()));
    let told = sent(&w, "back", "teammate").remove(0);
    assert!(told.contains("Ana"), "{told}");
    assert!(told.contains("Please check the null case"), "{told}");
    assert!(!told.contains("The status comment"), "{told}");
    assert_eq!(w.session(&id).unwrap()["claude"], claude);

    // the same comment again tells nothing more
    check_with(&w, "2026-11-02T09:03:00Z", "back");
    assert_eq!(sent(&w, "back", "teammate").len(), 1);
}

#[test]
fn step_pr_asks_jira_first_and_stops_a_session_whose_ticket_left_you() {
    let theirs = json!({"key": "API-2", "fields": {"assignee": {"accountId": "other"},
        "status": {"name": "In Progress", "statusCategory": {"key": "indeterminate"}}}})
    .to_string();
    let yours = json!({"key": "API-2", "fields": {"assignee": {"accountId": "me-id"},
        "status": {"name": "In Progress", "statusCategory": {"key": "indeterminate"}}}})
    .to_string();
    let done = json!({"key": "API-2", "fields": {"assignee": {"accountId": "me-id"},
        "status": {"name": "Closed", "statusCategory": {"key": "done"}}}})
    .to_string();
    let route = "GET /rest/api/3/issue/API-2";
    let jira = jira_with(&[(route, theirs), (route, done), (route, yours)]);
    let w = world(&jira);
    check(&w, T0);
    walk(&w, &TO_TEST);
    // its PR is open, so only Jira can stop the word
    github(&w, &[(167, "API-2", "open")]);
    check(&w, "2026-11-02T09:01:00Z");
    let session = ("s", "word");
    for why in ["not yours", "done"] {
        let refused = say(&w, session, &["step", "API-2", "pr"]);
        assert_eq!(refused.code, 3, "{why}: {}", refused.out);
        assert!(refused.err.contains("Stop"), "{why}: {}", refused.err);
        assert_eq!(kept(&w, "API-2")["state"], "test", "{why}: nothing moved");
    }
    assert_eq!(say(&w, session, &["step", "API-2", "pr"]).code, 0);
    assert_eq!(kept(&w, "API-2")["state"], "pr");
}
