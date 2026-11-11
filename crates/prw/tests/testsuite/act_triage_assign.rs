//! The act of assigning a story's subtasks to you (a Jira write), end to end with the fake Jira and the fake claude:
//! the check asks one `claude -p` turn which unassigned subtasks of an untouched story are yours, and assigns "you" with
//! one PUT after a look that Jira still has nobody on it. A subtask with an assignee gets no turn and no write; a
//! story with a PR gets none; the answer is asked once; a failed write is in Errors and tried again.
use crate::common;

use common::jiraworld::{base, issue, page, start, SEARCH};
use common::ticketworld::{github, row, sub, world_of, CHECKS, T0};
use common::World;
use serde_json::{json, Value};
use testkit::FakeJira;

const ASSIGN: &str = "PUT /rest/api/3/issue/API-11/assignee";

fn unassigned(key: &str) -> Value {
    let mut one = sub(key, ("To Do", "new"), "API-1");
    one["fields"]["assignee"] = Value::Null;
    one
}

fn ana(key: &str) -> Value {
    let mut one = sub(key, ("To Do", "new"), "API-1");
    one["fields"]["assignee"] = json!({"accountId": "ana-id", "displayName": "Ana"});
    one
}

fn story() -> Value {
    issue(
        "API-1",
        "Add the void flag to orders",
        "Story",
        ("To Do", "new"),
        Some("active"),
    )
}

/// A Jira whose story has these subtasks (Jira's family page) and these routes more.
fn jira(family: &[Value], more: &[(&str, &str)]) -> FakeJira {
    let mine = [story()];
    let mut routes = base(&[])[..3].to_vec();
    routes.extend(more.iter().map(|(a, b)| (a.to_string(), b.to_string())));
    for _ in 0..CHECKS {
        routes.extend([(SEARCH.into(), page(&mine)), (SEARCH.into(), page(family))]);
    }
    start(&routes)
}

fn routes() -> [(&'static str, &'static str); 3] {
    [
        (
            "GET /rest/api/3/issue/API-11",
            r#"{"fields": {"assignee": null}}"#,
        ),
        (ASSIGN, ""),
        (
            "GET /rest/api/3/issue/API-12",
            r#"{"fields": {"assignee": null}}"#,
        ),
    ]
}

fn world(jira: &FakeJira) -> World {
    let w = world_of(jira, &[("acme/orders", "orders")]);
    *w.now.borrow_mut() = T0.into();
    w
}

/// A check where the fake claude answers a one-off turn with `said`; the check's own answer.
fn check(w: &World, said: &str) -> Value {
    let (answer, args) = (w.log("answer"), w.log("turns"));
    std::fs::write(&answer, said).unwrap();
    let run = w.run(
        &[
            ("FAKE_TTY_ARGS", args.to_str().unwrap()),
            ("FAKE_CLAUDE_ANSWER", answer.to_str().unwrap()),
        ],
        "",
        &["check", "--once", "--json"],
    );
    assert_eq!(run.code, 0, "{}", run.err);
    run.json()
}

/// What Errors holds.
fn errors(w: &World) -> String {
    w.s.prw(&["errors", "--json"]).json()["errors"].to_string()
}

/// What a check saw, for a failed assertion: its Jira step, Jira's requests and Errors.
fn saw(w: &World, jira: &FakeJira, check: &Value) -> String {
    let asked: Vec<String> = jira
        .seen()
        .iter()
        .map(|one| format!("{} {}", one.method, one.path))
        .collect();
    format!(
        "jira: {} · requests: {} · errors: {}",
        check["jira"],
        asked.join(", "),
        errors(w)
    )
}

/// The prompts of the one-off turns so far.
fn turns(w: &World) -> Vec<String> {
    let text = std::fs::read_to_string(w.log("turns")).unwrap_or_default();
    text.lines()
        .filter_map(|line| serde_json::from_str::<Value>(line).ok())
        .filter(|one| one["args"][0] == "-p")
        .filter_map(|one| one["args"][1].as_str().map(String::from))
        .collect()
}

fn puts(jira: &FakeJira) -> Vec<(String, Value)> {
    jira.writes()
        .iter()
        .map(|one| (one.path.clone(), serde_json::from_str(&one.body).unwrap()))
        .collect()
}

const SAID: &str = r#"Sorted: {"API-11": {"for": "you", "who": "", "after": []},
    "API-12": {"for": "other", "who": "devops", "after": ["API-11", "API-99"]}}"#;

#[test]
fn an_untouched_storys_unassigned_subtasks_are_sorted_once_and_yours_is_assigned_with_one_put() {
    let jira = jira(
        &[unassigned("API-11"), unassigned("API-12"), ana("API-13")],
        &routes(),
    );
    let w = world(&jira);
    let rules = w.s.state().join("instructions");
    std::fs::create_dir_all(&rules).unwrap();
    std::fs::write(
        rules.join("list.json"),
        r#"{"items": [{"id": 1, "where": "", "kind": "text", "value": "team"}]}"#,
    )
    .unwrap();
    std::fs::write(rules.join("team.md"), "Pipeline subtasks are devops'\n").unwrap();
    check(&w, SAID);
    assert_eq!(
        puts(&jira),
        [(
            "/rest/api/3/issue/API-11/assignee".to_string(),
            json!({"accountId": "me-id"})
        )],
        "one PUT, for the one subtask that is yours"
    );
    let asked = turns(&w);
    assert_eq!(asked.len(), 1);
    assert!(
        asked[0].contains("Pipeline subtasks are devops'"),
        "{}",
        asked[0]
    );
    assert_eq!(
        asked[0].matches("- API-13:").count(),
        1,
        "Ana's subtask is only in the list of all subtasks: {}",
        asked[0]
    );
    assert_eq!(
        row(&w, "API-12")["now"]["text"],
        "For devops",
        "the other one says whose it is"
    );
    check(&w, SAID);
    assert_eq!(turns(&w).len(), 1, "answered once, asked once");
    assert_eq!(puts(&jira).len(), 1, "assigned once");
}

#[test]
fn a_subtask_jira_says_someone_has_by_now_is_not_assigned_and_a_story_with_a_pr_is_not_sorted() {
    let taken = r#"{"fields": {"assignee": {"accountId": "ana-id"}}}"#;
    let jira = jira(
        &[unassigned("API-11")],
        &[("GET /rest/api/3/issue/API-11", taken), (ASSIGN, "")],
    );
    let w = world(&jira);
    let said = check(&w, r#"{"API-11": {"for": "you"}}"#);
    assert_eq!(turns(&w).len(), 1, "{}", saw(&w, &jira, &said));
    assert!(puts(&jira).is_empty(), "Jira has someone on it: no write");

    let jira = self::jira(&[unassigned("API-11")], &routes());
    let w = world(&jira);
    github(&w, &[(40, "API-1", "open")]);
    check(&w, r#"{"API-11": {"for": "you"}}"#);
    assert!(turns(&w).is_empty(), "a PR names the story: no turn");
    assert!(puts(&jira).is_empty());
}

#[test]
fn an_answer_that_does_not_read_is_unsure_and_a_failed_write_is_in_errors_and_tried_again() {
    let jira = jira(
        &[unassigned("API-11"), unassigned("API-12")],
        &[(
            "GET /rest/api/3/issue/API-11",
            r#"{"fields": {"assignee": null}}"#,
        )],
    );
    let w = world(&jira);
    check(
        &w,
        r#"{"API-11": {"for": "you"}, "API-12": {"for": "maybe"}}"#,
    );
    assert_eq!(
        row(&w, "API-12")["now"]["text"],
        "Unsure if yours: assign it in Jira if it is"
    );
    let errors = errors(&w);
    assert!(
        errors.contains("My tickets' sorting of a story's subtasks failed"),
        "{errors}"
    );
    check(&w, "");
    assert_eq!(
        puts(&jira).len(),
        2,
        "the failed PUT is tried again at the next read, and the answer is not asked again"
    );
    assert_eq!(turns(&w).len(), 1);
}

#[test]
fn the_sorting_turn_starts_claude_with_telemetry_off() {
    let jira = jira(&[unassigned("API-11")], &routes());
    let w = world(&jira);
    check(&w, SAID);
    assert!(!turns(&w).is_empty(), "a turn was asked");
    assert!(common::quiet_starts(&w.s) >= 1);
}
