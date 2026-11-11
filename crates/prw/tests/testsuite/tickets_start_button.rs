//! The row's Start and Resume, end to end: `prw` run as a program in the sandbox with the fake Jira, the fake gh and the
//! fake claude. A To Do or In Progress ticket of yours that nothing is on shows Start; one with a PR in any state, a
//! step or a Done status shows none; a story with subtasks shows the one Start and its subtasks none; a stopped one
//! shows Resume. An In Progress ticket with a branch
//! on origin that names its key is refused at the press, and nothing moves.
use crate::common;

use common::ghworld::{answer, open_prs_with};
use common::jiraworld::issue;
use common::ticketworld::{github, kept, post, row, say, serve, setup, stage, sub, ticket};
use serde_json::{json, Value};

fn progressing(key: &str) -> Value {
    issue(
        key,
        &format!("Working on orders {key}"),
        "Story",
        ("In Progress", "indeterminate"),
        Some("active"),
    )
}

fn start() -> Value {
    json!({"label": "Start", "act": "start", "primary": false})
}

#[test]
fn a_ticket_nothing_is_on_shows_start_and_one_with_a_pr_or_a_step_shows_none() {
    let mut done = ticket("API-6", "Finished orders work");
    done["fields"]["status"] = json!({"name": "Done", "statusCategory": {"key": "done"}});
    let (w, _jira) = setup(&[
        ticket("API-1", "Add the void flag to orders"),
        progressing("API-2"),
        ticket("API-3", "Open PR orders"),
        ticket("API-4", "Merged PR orders"),
        ticket("API-5", "A story with subtasks orders"),
        sub("API-51", ("To Do", "new"), "API-5"),
        done,
    ]);
    github(&w, &[(3, "API-3", "open"), (4, "API-4", "merged")]);
    common::ticketworld::check(&w, "2026-11-02T09:01:00Z");

    assert_eq!(row(&w, "API-1")["button"], start(), "To Do");
    assert_eq!(row(&w, "API-2")["button"], start(), "In Progress");
    assert_eq!(row(&w, "API-3")["button"], Value::Null, "an open PR");
    assert_eq!(row(&w, "API-4")["button"], Value::Null, "a merged PR");
    assert_eq!(
        row(&w, "API-5")["button"],
        start(),
        "a story with subtasks has the one Start (2026-11-10)"
    );
    assert_eq!(
        row(&w, "API-51")["button"],
        Value::Null,
        "a subtask has no Start: its story starts it"
    );
    assert_eq!(row(&w, "API-6")["button"], Value::Null, "Done");

    // started: no button while it runs; stopped: Resume
    let server = serve(&w, "button");
    let started = post(&server, "/api/tickets/start", &json!({"key": "API-1"}));
    assert_eq!(started["ok"], true, "{started}");
    assert_eq!(row(&w, "API-1")["button"], Value::Null, "it runs");
    let version = stage(&w, "API-1")["version"].clone();
    let stopped = post(
        &server,
        "/api/tickets/stop",
        &json!({"key": "API-1", "version": version}),
    );
    assert_eq!(stopped["ok"], true, "{stopped}");
    assert_eq!(
        row(&w, "API-1")["button"],
        json!({"label": "Resume", "act": "start", "primary": false})
    );
    server.stop();
}

#[test]
fn start_on_an_in_progress_ticket_with_a_branch_on_origin_that_names_it_is_refused_and_moves_nothing(
) {
    let (w, _jira) = setup(&[progressing("API-7"), progressing("API-8")]);
    let nodes = |names: &[&str]| {
        json!({"data": {"repository": {"refs": {"nodes": names.iter().map(|name| json!({"name": name})).collect::<Vec<_>>()}}}})
            .to_string()
    };
    open_prs_with(
        &w.s,
        &[] as &[(u32, Value)],
        vec![
            answer(
                &["api", "graphql"],
                &["key=API-7"],
                nodes(&["feature/api-7-void"]),
            ),
            answer(&["api", "graphql"], &["key=API-8"], nodes(&[])),
        ],
    );
    common::ticketworld::check(&w, "2026-11-02T09:01:00Z");
    let server = serve(&w, "origin");
    let refused = post(&server, "/api/tickets/start", &json!({"key": "API-7"}));
    assert_eq!(refused["ok"], false, "{refused}");
    assert!(
        refused["message"]
            .as_str()
            .unwrap()
            .contains("feature/api-7-void"),
        "{refused}"
    );
    assert_eq!(kept(&w, "API-7"), Value::Null, "nothing moved");
    let started = post(&server, "/api/tickets/start", &json!({"key": "API-8"}));
    assert_eq!(started["ok"], true, "{started}");
    assert_eq!(kept(&w, "API-8")["state"], "read");
    server.stop();
}

#[test]
fn a_claimed_ticket_shows_give_back_and_an_own_task_or_a_free_row_does_not() {
    let (w, _jira) = setup(&[
        ticket("API-1", "Claimed orders"),
        ticket("API-2", "Own task orders"),
        ticket("API-3", "Free orders"),
    ]);
    let ctl = |args: &[&str]| w.run(&[("PR_WATCH_BY", "the board")], "", args);
    assert_eq!(ctl(&["claim-ticket", "API-1"]).code, 0);
    let server = serve(&w, "giveback");
    let started = post(&server, "/api/tickets/start", &json!({"key": "API-2"}));
    assert_eq!(started["ok"], true, "{started}");
    let id = ("API-2-orders-plan", "giveback");
    assert_eq!(say(&w, id, &["step", "API-2", "plan"]).code, 0);
    let owned = say(&w, id, &["own", "API-2", "by hand"]);
    assert_eq!(owned.code, 0, "{}{}", owned.out, owned.err);
    server.stop();
    common::ticketworld::check(&w, "2026-11-02T09:01:00Z");

    let give = row(&w, "API-1")["button"].clone();
    assert_eq!(give["label"], "Give back");
    assert_eq!(give["act"], "unclaim");
    assert!(give["title"].as_str().is_some_and(|t| !t.is_empty()));
    assert_eq!(row(&w, "API-2")["button"], Value::Null, "an own task");
    assert_eq!(row(&w, "API-3")["button"], start(), "a free row");

    // the page shows the hover and sends the press
    let ui = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../dashboard/ui");
    let list = std::fs::read_to_string(ui.join("mytickets/mytickets.js")).unwrap();
    assert!(list.contains("r.button.title"));
    let tab = std::fs::read_to_string(ui.join("tickettab/tickettab.js")).unwrap();
    assert!(tab.contains("\"unclaim\""));
}
