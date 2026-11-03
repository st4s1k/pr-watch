//! Parity check, part 2, tickets: what a start gives its session (instructions and skills, line 518), the row menu
//! "Start in my session" (520), a ticket that left its sprint (525) and when a session ends after its PR (528).
use crate::common;

use common::jiraworld::{base, issue, page, start, SEARCH};
use common::ticketworld::{
    check, github, post, row, say, serve, setup, ticket, world_of, CHECKS, T0,
};
use common::{gitworld, wait, World};
use serde_json::{json, Value};
use testkit::FakeJira;

fn skill(w: &World, name: &str) {
    let folder = w.s.home().join(".claude/skills").join(name);
    std::fs::create_dir_all(&folder).unwrap();
    std::fs::write(
        folder.join("SKILL.md"),
        format!("---\nname: {name}\n---\nBe {name}.\n"),
    )
    .unwrap();
}

#[test]
#[ignore = "gap, item rust-parity-session-instructions: a start writes no instructions.md or skills.md and gives the launch no system prompt file; only lines in the first prompt"]
fn a_start_writes_your_instructions_and_skills_into_the_tickets_folder_and_loads_the_skills() {
    let (w, _jira) = setup(&[ticket("API-5121", "Add the void flag to orders")]);
    skill(&w, "pr-implement");
    skill(&w, "my-style");
    let rules = w.s.state().join("instructions");
    std::fs::create_dir_all(&rules).unwrap();
    std::fs::write(
        rules.join("list.json"),
        r#"{"items": [{"id": 1, "where": "", "kind": "text", "value": "assertj"},
            {"id": 2, "where": "", "kind": "skill", "value": "my-style"}]}"#,
    )
    .unwrap();
    std::fs::write(rules.join("assertj.md"), "Use AssertJ\n").unwrap();
    let server = serve(&w, "t");
    let started = post(&server, "/api/tickets/start", &json!({"key": "API-5121"}));
    assert_eq!(started["ok"], true, "{started}");
    let work = w.s.state().join("tickets/API-5121");
    let args = w.launched("t")["args"].to_string();
    let missing: Vec<&str> = [
        (work.join("instructions.md").is_file(), "instructions.md"),
        (work.join("skills.md").is_file(), "skills.md"),
        (
            args.contains("--append-system-prompt-file"),
            "--append-system-prompt-file",
        ),
    ]
    .iter()
    .filter(|(there, _)| !there)
    .map(|(_, what)| *what)
    .collect();
    assert!(missing.is_empty(), "a start leaves out {missing:?}");
    server.stop();
}

#[test]
#[ignore = "gap, item rust-parity-session-instructions: a start goes on and leaves the gone instruction out"]
fn an_instruction_whose_file_is_gone_stops_the_start_and_the_row_says_which() {
    let (w, _jira) = setup(&[ticket("API-5121", "Add the void flag to orders")]);
    let rules = w.s.state().join("instructions");
    std::fs::create_dir_all(&rules).unwrap();
    std::fs::write(
        rules.join("list.json"),
        r#"{"items": [{"id": 1, "where": "", "kind": "file", "value": "/no/such/rules.md"}]}"#,
    )
    .unwrap();
    let server = serve(&w, "t");
    let started = post(&server, "/api/tickets/start", &json!({"key": "API-5121"}));
    assert!(
        started["ok"] == false,
        "the start went on and left the gone file out: {}",
        started["message"]
    );
    assert!(
        started["message"]
            .as_str()
            .unwrap_or("")
            .contains("/no/such/rules.md"),
        "{started}"
    );
    server.stop();
}

#[test]
#[ignore = "gap, item rust-parity-tickets-start: the row menu is [] and there is no /api/tickets/mine"]
fn a_picked_skill_gives_the_story_row_the_menu_start_in_my_session() {
    let (w, _jira) = setup(&[ticket("API-5121", "Add the void flag to orders")]);
    skill(&w, "my-style");
    let rules = w.s.state().join("instructions");
    std::fs::create_dir_all(&rules).unwrap();
    std::fs::write(rules.join("mine.json"), r#"{"skill": "my-style"}"#).unwrap();
    let server = serve(&w, "t");
    let menu = row(&w, "API-5121")["menu"].clone();
    assert!(
        menu.to_string().contains("Start in my session"),
        "the row's menu is {menu}"
    );
    let pressed = post(&server, "/api/tickets/mine", &json!({"key": "API-5121"}));
    assert!(
        pressed.get("ok").is_some(),
        "the route /api/tickets/mine answers: {pressed}"
    );
    server.stop();
}

/// One in-sprint task; Jira's answer for the issue itself has these `fields`.
fn jira_with_issue(fields: Value) -> FakeJira {
    let mine = [issue(
        "API-2",
        "Add the thing",
        "Task",
        ("In Progress", "indeterminate"),
        Some("active"),
    )];
    let mut routes = base(&mine);
    for _ in 0..CHECKS {
        routes.extend([(SEARCH.into(), page(&mine)), (SEARCH.into(), page(&[]))]);
    }
    routes.push((
        "GET /rest/api/3/issue/API-2".into(),
        json!({"key": "API-2", "fields": fields}).to_string(),
    ));
    start(&routes)
}

fn walk(w: &World, events: &[&str]) {
    for event in events {
        let by = if *event == "build_it" {
            "you"
        } else {
            "session:t"
        };
        let words = ["state", "move", "step", "API-2", event, "--by", by];
        let run = w.run(&[], "", &words);
        assert_eq!(run.code, 0, "{event}: {}", run.err);
    }
}

#[test]
#[ignore = "gap, item rust-parity-session-end: step pr reads only assignee and status, never the sprint, and lets the session push"]
fn a_ticket_that_left_its_sprint_stops_the_session_before_the_push() {
    let jira = jira_with_issue(json!({"assignee": {"accountId": "me-id"},
        "status": {"name": "In Progress", "statusCategory": {"key": "indeterminate"}},
        "customfield_10020": [{"id": 42, "name": "Sprint 42", "state": "closed"}]}));
    let w = world_of(&jira, &[("acme/orders", "orders")]);
    let _remote = gitworld::remote(&w.s);
    check(&w, T0);
    let server = serve(&w, "t");
    let started = post(&server, "/api/tickets/start", &json!({"key": "API-2"}));
    assert_eq!(started["ok"], true, "{started}");
    walk(&w, &["plan", "written", "build_it", "test"]);
    let refused = say(&w, ("s", "word"), &["step", "API-2", "pr"]);
    assert_eq!(
        refused.code, 3,
        "the ticket is out of Sprint 42 and the session goes on: {} {}",
        refused.out, refused.err
    );
    server.stop();
}

#[test]
#[ignore = "gap, item rust-parity-session-end: the build session ends when its PR opens, not after the merge and the stay-open time"]
fn a_build_session_keeps_running_while_its_pr_is_open() {
    let (w, _jira) = setup(&[ticket("API-2", "Add the thing")]);
    github(&w, &[(167, "API-2", "open")]);
    walk(
        &w,
        &["read", "plan", "written", "build_it", "test", "pr_opened"],
    );
    let folder = w.folder("build").display().to_string();
    let id = w.start("b", "build", &["--ticket", "API-2", "--folder", &folder])["id"]
        .as_str()
        .unwrap()
        .to_string();
    check(&w, "2026-11-02T09:01:00Z");
    let ended = wait(|| w.state_of(&id) == "ended");
    assert!(
        !ended,
        "the session ended when its PR opened; the old app ended it once the PR merged and the stay-open time passed"
    );
}
