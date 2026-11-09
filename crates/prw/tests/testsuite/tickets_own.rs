//! A plan or build session hands a ticket with nothing to code back with `prw own <KEY> "<why>"`: the claim is marked
//! as an own task, the step is Not yours, the session ends, Start and the check leave it, and a story is refused.
use crate::common;

use common::jiraworld::issue;
use common::ticketworld::{check, kept, post, row, say, serve, setup, stage, sub, ticket};
use common::wait;
use serde_json::json;

const LATER: &str = "2026-11-02T09:05:00Z";

#[test]
fn own_hands_a_ticket_back_ends_its_session_and_keeps_it_from_plan() {
    let (w, _jira) = setup(&[ticket("API-5121", "Add the void flag to orders")]);
    let server = serve(&w, "own");
    let started = post(&server, "/api/tickets/start", &json!({"key": "API-5121"}));
    assert_eq!(started["ok"], true, "{started}");
    let id = ("API-5121-orders-plan", "own");
    w.launches("own", 1);
    assert_eq!(say(&w, id, &["step", "API-5121", "plan"]).code, 0);

    let owned = say(&w, id, &["own", "API-5121", "staging walk, by hand"]);
    assert_eq!(owned.code, 0, "{}", owned.err);
    assert_eq!(kept(&w, "API-5121")["state"], "not_yours");
    assert!(wait(|| w.state_of(id.0) == "ended"));
    assert_eq!(
        stage(&w, "API-5121")["text"],
        "Your own task · staging walk, by hand"
    );
    let row = row(&w, "API-5121");
    assert!(
        row["card"]["say"]
            .as_str()
            .unwrap()
            .starts_with("your own task"),
        "{row}"
    );
    assert!(row["button"].is_null(), "{row}");
    let again = post(&server, "/api/tickets/start", &json!({"key": "API-5121"}));
    assert_eq!(again["ok"], false, "{again}");
    check(&w, LATER);
    assert_eq!(kept(&w, "API-5121")["state"], "not_yours");
    server.stop();
}

#[test]
fn own_on_a_subtask_works_and_on_a_story_is_refused() {
    let story = issue(
        "API-1",
        "The story",
        "Story",
        ("In Progress", "indeterminate"),
        Some("active"),
    );
    let (w, _jira) = setup(&[story, sub("API-3", ("To Do", "new"), "API-1")]);
    let server = serve(&w, "own2");
    let started = post(&server, "/api/tickets/start", &json!({"key": "API-3"}));
    assert_eq!(started["ok"], true, "{started}");
    let id = ("API-3-orders-plan", "own2");
    assert_eq!(say(&w, id, &["step", "API-3", "plan"]).code, 0);

    let refused = say(&w, id, &["own", "API-1", "x"]);
    assert_eq!(refused.code, 2, "{}", refused.out);
    assert!(
        refused.err.contains("own takes a subtask or a lone ticket"),
        "{}",
        refused.err
    );
    assert_ne!(stage(&w, "API-3")["text"], "Your own task · x");
    assert_eq!(say(&w, id, &["own", "API-3", "x"]).code, 0);
    assert_eq!(stage(&w, "API-3")["text"], "Your own task · x");
    server.stop();
}

#[test]
fn an_own_task_still_reminds_after_four_hours() {
    let (w, _jira) = setup(&[ticket("API-5121", "Add the void flag to orders")]);
    let server = serve(&w, "own3");
    let started = post(&server, "/api/tickets/start", &json!({"key": "API-5121"}));
    assert_eq!(started["ok"], true, "{started}");
    let id = ("API-5121-orders-plan", "own3");
    assert_eq!(say(&w, id, &["step", "API-5121", "plan"]).code, 0);
    assert_eq!(say(&w, id, &["own", "API-5121", "walk"]).code, 0);
    let notes = w.s.home().join("notices.log");
    let notes = notes.to_str().unwrap().to_string();
    *w.now.borrow_mut() = "2026-11-02T14:00:00Z".into();
    let run = w.run(&[("PRW_NOTIFY_LOG", &notes)], "", &["check", "--once"]);
    assert_eq!(run.code, 0, "{}", run.err);
    let told = std::fs::read_to_string(&notes).unwrap_or_default();
    assert_eq!(told.lines().count(), 1, "{told}");
    assert!(told.contains("API-5121"), "{told}");
    server.stop();
}
