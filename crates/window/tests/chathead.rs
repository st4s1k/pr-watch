mod common;

use common::watching::{window, Watching, CHAT_WORLD};
use egui_kittest::kittest::Queryable;
use egui_kittest::Harness;
use prw_window::app::App;
use prw_window::chatstate::ChatUse;
use prw_window::pane::Pane;
use prw_window::prw::Told;
use serde_json::{json, Value};

const NOW: i64 = 1_795_445_160;

fn session(name: &str, yours: bool, live: bool, busy: bool) -> Value {
    json!({"name": name, "role": if yours { "yours" } else { "story" }, "yours": yours, "live": live, "busy": busy,
        "updated": NOW - 33 * 60, "state": "idle", "since": NOW - 3600, "branch": "feature/PRJ-7-retry"})
}

fn head(name: &str, sessions: Value) -> Harness<'static, App> {
    let mut body: Value = serde_json::from_str(CHAT_WORLD).unwrap();
    body["messages"] = json!([]);
    body["sessions"] = sessions;
    let reads = (0..200)
        .map(|_| Told {
            ok: true,
            body: body.clone(),
        })
        .collect();
    let (prw, _) = Watching::new();
    let mut harness = window(name, prw.tool_read_answers("/api/chat", reads));
    harness.state_mut().close_pane(Pane::List);
    harness.state_mut().close_pane(Pane::Detail);
    harness.state_mut().open_chat(ChatUse::ticket("PRJ-7"));
    harness.run_steps(10);
    harness
}

fn top(harness: &Harness<'static, App>, label: &str) -> f32 {
    harness.get_by_label(label).rect().min.y
}

#[test]
fn a_ticket_with_two_sessions_lists_both_and_your_own_first() {
    let harness = head(
        "chat-head-two.json",
        json!([
            session("PRJ-7-orders-mine", true, true, false),
            session("PRJ-7-orders-build", false, true, true)
        ]),
    );
    assert!(top(&harness, "PRJ-7-orders-mine") < top(&harness, "PRJ-7-orders-build"));
    harness.get_by_label("idle 33 min");
    harness.get_by_label("live");
    assert_eq!(harness.query_all_by_label("feature/PRJ-7-retry").count(), 2);
}

#[test]
fn a_card_with_no_session_says_so() {
    let harness = head("chat-head-none.json", json!([]));
    harness.get_by_label("No session on this card yet");
    harness.get_by_label("Why is it stuck?");
}

#[test]
fn more_than_four_sessions_fold() {
    let five: Vec<Value> = (1..=5)
        .map(|n| session(&format!("PRJ-7-s{n}"), n == 1, false, false))
        .collect();
    let mut harness = head("chat-head-five.json", json!(five));
    assert!(harness.query_by_label("PRJ-7-s4").is_some());
    assert!(
        harness.query_by_label("PRJ-7-s5").is_none(),
        "the fifth folds"
    );
    harness.get_by_label("1 more").click();
    harness.run_steps(4);
    assert!(harness.query_by_label("PRJ-7-s5").is_some());
}
