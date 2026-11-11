//! The old `keepgoing` (dev/specs/rust-parity.md): PR Watch's review on Opus, idle with its pass still open, is told once
//! what is open, two times at most a pass, a second only once it worked again. None on Sonnet, while it says it waits
//! for an answer, or once its pass ended. `prw` runs as a program with the fake gh and the fake claude.
use crate::common;

use common::reviewsworld::{check, github, running, CONFIG, T1};
use common::World;
use serde_json::json;

const ID: &str = "orders-201-review";
const OPEN: &str = "Your task still has open items: start-pass, the review's steps and end-pass.";

fn at(minute: u32) -> String {
    format!("2026-11-02T10:{minute:02}:00Z")
}

fn config(row: &str) -> String {
    CONFIG
        .replace("\"max_per_day\": 2", "\"max_per_day\": null")
        .replace("\"auto_review\": {", &format!("\"auto_review\": {{{row}"))
}

fn started(row: &str) -> World {
    let w = World::new(&config(row));
    github(&w);
    check(&w, T1);
    assert_eq!(running(&w), [ID]);
    w
}

/// How many times the session was told to go on.
fn told(w: &World) -> usize {
    std::fs::read_to_string(w.log("rev"))
        .unwrap_or_default()
        .matches(OPEN)
        .count()
}

fn pass_state(w: &World) -> String {
    let list = w.s.prw(&["state", "list", "pass", "--json"]).json();
    list["states"]
        .as_array()
        .unwrap()
        .iter()
        .find(|k| k["key"] == "orders#201")
        .map_or("none".into(), |k| k["state"].as_str().unwrap().into())
}

/// The session's hook `word` came at minute `minute`.
fn event(w: &World, minute: u32, word: &str) {
    *w.now.borrow_mut() = at(minute);
    assert_eq!(w.event("rev", ID, word, "").code, 0);
}

/// The session ended its turn at minute `minute`, and a check ran at minute `later`.
fn stop_then_check(w: &World, minute: u32, later: u32) {
    event(w, minute, "stop");
    check(w, &at(later));
}

#[test]
fn an_idle_opus_review_is_told_once_and_again_only_after_it_worked() {
    let w = started("");

    stop_then_check(&w, 0, 1);
    assert_eq!(told(&w), 0, "idle for a minute: its turn may go on");
    assert_eq!(pass_state(&w), "running", "a message may still come");
    check(&w, &at(3));
    assert!(common::wait(|| told(&w) == 1), "told once");
    assert_eq!(pass_state(&w), "running");
    event(&w, 5, "tool");
    check(&w, &at(10));
    assert_eq!(told(&w), 1, "not again before it worked and stopped");

    stop_then_check(&w, 11, 14);
    assert!(common::wait(|| told(&w) == 2), "told a second time");
    event(&w, 16, "tool");
    stop_then_check(&w, 20, 25);
    std::thread::sleep(std::time::Duration::from_millis(300));
    assert_eq!(told(&w), 2, "two at most a pass");
    assert_eq!(pass_state(&w), "ended", "then it is left as before");
}

#[test]
fn none_on_sonnet() {
    let w = started("\"models\": {\"full\": {\"model\": \"sonnet\"}},");
    stop_then_check(&w, 0, 5);
    std::thread::sleep(std::time::Duration::from_millis(300));
    assert_eq!(told(&w), 0, "Sonnet is left as before");
    assert_eq!(pass_state(&w), "ended");
}

#[test]
fn none_while_it_waits_on_your_answer() {
    let w = started("");
    *w.now.borrow_mut() = at(1);
    let said = w.run(
        &[
            ("PR_WATCH_BACKGROUND", ID),
            ("PRW_ZONE_OFFSET_MINUTES", "0"),
        ],
        "",
        &[
            "now",
            "orders",
            "201",
            "Asked a question",
            "--waits",
            "an answer",
            "--on",
            "you",
        ],
    );
    assert_eq!(said.code, 0, "{}{}", said.out, said.err);
    stop_then_check(&w, 2, 6);
    std::thread::sleep(std::time::Duration::from_millis(300));
    assert_eq!(told(&w), 0);
}

#[test]
fn none_after_end_pass() {
    let w = started("");
    let file = w.s.home().join("findings.json");
    std::fs::write(&file, json!({"body": "", "comments": []}).to_string()).unwrap();
    let as_session = |words: &[&str]| {
        w.run(
            &[
                ("PR_WATCH_BACKGROUND", ID),
                ("PRW_ZONE_OFFSET_MINUTES", "0"),
            ],
            "",
            words,
        )
    };
    *w.now.borrow_mut() = at(1);
    assert_eq!(
        as_session(&["review", "start-pass", "orders", "201"]).code,
        0
    );
    let end = as_session(&[
        "review",
        "end-pass",
        "orders",
        "201",
        "--head",
        "h201",
        "--verdict",
        "comment",
    ]);
    assert_eq!(end.code, 0, "{}", end.err);
    stop_then_check(&w, 2, 6);
    std::thread::sleep(std::time::Duration::from_millis(300));
    assert_eq!(told(&w), 0, "its pass is over");
}
