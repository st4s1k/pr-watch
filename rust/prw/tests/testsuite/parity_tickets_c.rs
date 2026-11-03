//! Parity check, part 2, tickets: the order and the turn of a story's subtasks (line 529), the questions for others
//! with their copy texts and their list (534, 703) and the point "Waits for a decision" on a PR's card (536).
use crate::common;

use common::chatworld::serve_at;
use common::jiraworld::issue;
use common::server::Server;
use common::ticketworld::{check, github, jira_of, kept, post, say, setup, sub, ticket, world, T0};
use common::World;
use serde_json::{json, Value};
use testkit::FakeJira;

fn step(w: &World, key: &str, event: &str) {
    let words = ["state", "move", "step", key, event, "--by", "session:t"];
    let run = w.run(&[], "", &words);
    assert_eq!(run.code, 0, "{event}: {}", run.err);
}

fn story() -> Value {
    issue(
        "API-1",
        "The story",
        "Story",
        ("In Progress", "indeterminate"),
        Some("active"),
    )
}

fn blocked_by(mut one: Value, by: &str) -> Value {
    one["fields"]["issuelinks"] = json!([{"type": {"inward": "is blocked by", "outward": "blocks"},
        "inwardIssue": {"key": by, "fields": {"status": {"statusCategory": {"key": "indeterminate"}}}}}]);
    one
}

fn state_of(w: &World, key: &str) -> String {
    kept(w, key)["state"].as_str().unwrap_or("").to_string()
}

#[test]
#[ignore = "gap, item rust-parity-subtask-order: the next subtask waits until the one before is merged or closed"]
fn the_next_subtask_starts_once_the_one_before_has_its_pr_open() {
    let mine = [
        story(),
        sub("API-2", ("In Progress", "indeterminate"), "API-1"),
        sub("API-3", ("To Do", "new"), "API-1"),
    ];
    let jira = jira_of(&mine);
    let w = world(&jira);
    github(&w, &[(167, "API-2", "open")]);
    for event in ["plan", "written", "build_it", "test", "pr_opened"] {
        step(&w, "API-2", event);
    }
    step(&w, "API-3", "wait");
    check(&w, "2026-11-02T09:01:00Z");
    assert_eq!(
        state_of(&w, "API-3"),
        "plan",
        "API-2's PR is open and API-3 still waits for it to merge"
    );
}

#[test]
#[ignore = "gap, item rust-parity-subtask-order: waiting subtasks go by rank alone, a blocked-by link is not read"]
fn a_waiting_subtask_that_another_needs_goes_before_the_one_that_needs_it() {
    let mine = [
        story(),
        blocked_by(sub("API-3", ("To Do", "new"), "API-1"), "API-4"),
        sub("API-4", ("To Do", "new"), "API-1"),
    ];
    let jira = jira_of(&mine);
    let w = world(&jira);
    step(&w, "API-3", "wait");
    step(&w, "API-4", "wait");
    check(&w, "2026-11-02T09:01:00Z");
    let (first, second) = (state_of(&w, "API-3"), state_of(&w, "API-4"));
    assert_eq!(
        (first.as_str(), second.as_str()),
        ("waits", "plan"),
        "API-3 is blocked by API-4 and takes the turn by rank alone: API-3 {first}, API-4 {second}"
    );
}

/// A ticket started, its plan session asking a question for the architect, in the old parts.
fn asked() -> (World, Server, FakeJira) {
    let (w, jira) = setup(&[ticket("API-5121", "Add the void flag to orders")]);
    let server = serve_at(&w, "t", T0);
    let started = post(&server, "/api/tickets/start", &json!({"key": "API-5121"}));
    assert_eq!(started["ok"], true, "{started}");
    let parts = w.s.home().join("q.json");
    let one = json!({"title": "Nullable flag", "why": "The ticket does not say.", "case": "An old order has no flag.",
        "rules": [{"name": "Orders rule", "link": "https://docs.example.test/r1", "says": "Flags default to false."}],
        "today": "The flag is a plain boolean.", "choices": ["Nullable", "Default false"],
        "pick": "b", "pickWhy": "it matches the rule.", "checked": "The rules and the code."});
    std::fs::write(&parts, one.to_string()).unwrap();
    let said = say(
        &w,
        ("plan-API-5121-orders", "t"),
        &[
            "question",
            "API-5121",
            "--for",
            "architect",
            "--blocks",
            "the build",
            "--file",
            parts.to_str().unwrap(),
        ],
    );
    assert_eq!(said.code, 0, "{}", said.err);
    (w, server, jira)
}

fn listed(server: &Server) -> Value {
    server
        .get(&format!("/api/tickets?t={}", server.token))
        .json()["questions"][0]
        .clone()
}

#[test]
#[ignore = "gap, item rust-parity-question-copies: the listed question has no copies"]
fn a_question_for_others_has_its_short_copy_for_pasting_anywhere() {
    let (_w, server, _jira) = asked();
    let plain = listed(&server)["copies"]["text"]["plain"].clone();
    let want = "API-5121: Nullable flag\nThe ticket does not say.\nAn old order has no flag.\n\
- Orders rule (https://docs.example.test/r1): Flags default to false.\nToday: The flag is a plain boolean.\n\n\
Which one?\na) Nullable\nb) Default false\nc) Something else\n\nMy pick is b, it matches the rule.";
    assert_eq!(
        plain,
        json!(want),
        "the question as listed: {}",
        listed(&server)
    );
    server.stop();
}

#[test]
#[ignore = "gap, item rust-parity-question-copies: the listed question has no copies"]
fn a_question_for_others_has_its_copy_for_jira_in_wiki_markup() {
    let (_w, server, _jira) = asked();
    let plain = listed(&server)["copies"]["jira"]["plain"].clone();
    let text = plain.as_str().unwrap_or("");
    assert!(
        text.starts_with("*Question for the architect: Nullable flag* ([API-5121|")
            && text.contains("*What the rules say*\n* [Orders rule|https://docs.example.test/r1]: Flags default to false.")
            && text.contains("*Waits on this*\nthe build"),
        "the Jira copy is {plain}"
    );
    server.stop();
}

#[test]
#[ignore = "gap, item rust-parity-question-copies: the list row has for, asked and decided but no kind, title, role or at"]
fn the_questions_list_gives_each_its_kind_title_and_who_decides() {
    let (_w, server, _jira) = asked();
    let one = listed(&server);
    let got = [
        one["kind"].clone(),
        one["title"].clone(),
        one["role"].clone(),
    ];
    assert_eq!(
        got,
        [json!("blocks"), json!("Nullable flag"), json!("architect")],
        "the list row is {one}"
    );
    server.stop();
}

#[test]
#[ignore = "gap, item rust-parity-question-copies: a question stays listed after the session read its answer"]
fn a_question_the_session_has_read_the_answer_of_leaves_the_list() {
    let (w, server, _jira) = asked();
    let id = ("plan-API-5121-orders", "t");
    let answered = post(
        &server,
        "/api/tickets/question",
        &json!({"key": "API-5121", "id": "q1", "text": "Default false", "link": "https://chat.example.test/t/1"}),
    );
    assert_eq!(answered["ok"], true, "{answered}");
    let read = say(&w, id, &["decided", "API-5121", "q1", "read it"]);
    assert_eq!(read.code, 0, "{}", read.err);
    let tab = server
        .get(&format!("/api/tickets?t={}", server.token))
        .json();
    assert_eq!(
        tab["questions"].as_array().map(Vec::len),
        Some(0),
        "the session read the answer and the question is still listed: {}",
        tab["questions"]
    );
    server.stop();
}

#[test]
#[ignore = "gap, item rust-parity-question-copies: the card has no point for a blocking question"]
fn a_prs_card_says_it_waits_for_a_decision_while_a_question_blocks_its_ticket() {
    let (w, server, _jira) = asked();
    github(&w, &[(167, "API-5121", "open")]);
    check(&w, "2026-11-02T09:01:00Z");
    let status = server.api("GET", "/api/status", &json!({})).json();
    let card = status["myPrs"]
        .as_array()
        .and_then(|all| all.iter().find(|one| one["number"] == 167))
        .cloned()
        .expect("a card for #167");
    let missing = card["ready"].to_string();
    assert!(
        missing.contains("Waits for a decision") && missing.contains("the architect"),
        "the card's missing points are {missing}"
    );
    server.stop();
}
