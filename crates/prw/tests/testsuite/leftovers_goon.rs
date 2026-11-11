//! The old `ticketgoon` (dev/specs/rust-parity.md): PR Watch's own session on a ticket, on Opus, idle with its steps
//! open, is told once what is open, two times at most a start; none while its question waits, its plan is written,
//! it runs on Sonnet, or a prompt holds its window. `prw` runs as a program with the fake gh and Jira.
use crate::common::server::Server;
use crate::common::ticketworld::{check_with, post, say, serve, setup, ticket, MOVES};
use crate::common::{wait, World};
use serde_json::json;

const KEY: &str = "API-6003";
const ID: (&str, &str) = ("API-6003-plan", "goon");
const OPEN: &str = "Your task still has open items: the plan in plan.md, then the step planned.";

fn at(minute: u32) -> String {
    format!("2026-11-02T09:{minute:02}:00Z")
}

/// How many times the session was told to go on.
fn told(w: &World) -> usize {
    std::fs::read_to_string(w.log("goon"))
        .unwrap_or_default()
        .matches(OPEN)
        .count()
}

/// The session ended its turn at minute `minute`, and a check ran at minute `later`.
fn idle_then_check(w: &World, minute: u32, later: u32) {
    *w.now.borrow_mut() = at(minute);
    assert_eq!(w.event("goon", ID.0, "stop", "").code, 0);
    check_with(w, &at(later), "goon");
}

fn started(sonnet: bool) -> (World, Server) {
    let (w, jira) = setup(&[ticket(KEY, "Add the void flag")]);
    if sonnet {
        let moves: serde_json::Value = serde_json::from_str(MOVES).unwrap();
        w.s.config(
            &json!({"jira_site": jira.url, "me": "me", "check_interval": 0, "tickets": {"jira_moves": moves},
                "repos": [{"repo": "acme/ops", "name": "ops"}, {"repo": "acme/orders", "name": "orders"}],
                "auto_review": {"models": {"planning": {"model": "sonnet"}}}})
            .to_string(),
        );
    }
    let server = serve(&w, "goon");
    assert_eq!(
        post(&server, "/api/tickets/start", &json!({"key": KEY}))["ok"],
        true
    );
    w.launches("goon", 1);
    assert_eq!(say(&w, ID, &["step", KEY, "plan"]).code, 0);
    (w, server)
}

#[test]
fn an_idle_planning_session_is_told_what_is_open_twice_at_most() {
    let (w, server) = started(false);

    idle_then_check(&w, 0, 1);
    assert_eq!(told(&w), 0, "idle for a minute: its turn may go on");
    check_with(&w, &at(3), "goon");
    assert!(wait(|| told(&w) == 1), "told once");
    check_with(&w, &at(10), "goon");
    assert_eq!(told(&w), 1, "not again before it worked and stopped");

    idle_then_check(&w, 11, 14);
    assert!(wait(|| told(&w) == 2), "told a second time");
    idle_then_check(&w, 20, 25);
    std::thread::sleep(std::time::Duration::from_millis(300));
    assert_eq!(told(&w), 2, "two at most a start");
    server.stop();
}

#[test]
fn told_after_the_idle_notice_too() {
    let (w, server) = started(false);
    *w.now.borrow_mut() = at(0);
    assert_eq!(w.event("goon", ID.0, "stop", "").code, 0);
    *w.now.borrow_mut() = at(1);
    assert_eq!(w.event("goon", ID.0, "idle", "").code, 0);
    check_with(&w, &at(2), "goon");
    assert_eq!(told(&w), 0, "idle for a minute: its turn may go on");
    check_with(&w, &at(4), "goon");
    assert!(wait(|| told(&w) == 1), "told two minutes after the notice");
    server.stop();
}

#[test]
fn none_while_its_question_waits_its_plan_is_written_or_it_runs_on_sonnet_or_waits_on_a_prompt() {
    let (w, server) = started(false);
    assert_eq!(say(&w, ID, &["ask", KEY, "Which flag?"]).code, 0);
    idle_then_check(&w, 0, 5);

    *w.now.borrow_mut() = at(6);
    assert_eq!(w.event("goon", ID.0, "approval", "").code, 0);
    check_with(&w, &at(10), "goon");

    assert_eq!(say(&w, ID, &["step", KEY, "planned"]).code, 0);
    idle_then_check(&w, 11, 15);
    std::thread::sleep(std::time::Duration::from_millis(300));
    assert_eq!(told(&w), 0);
    server.stop();

    let (w, server) = started(true);
    idle_then_check(&w, 0, 5);
    std::thread::sleep(std::time::Duration::from_millis(300));
    assert_eq!(told(&w), 0, "Sonnet is left as before");
    server.stop();
}
