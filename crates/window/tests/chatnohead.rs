use crate::common;

use common::plus::plus;
use common::watching::{window, Watching, CHAT_WORLD};
use egui_kittest::kittest::Queryable;
use egui_kittest::Harness;
#[cfg(feature = "plus")]
use prw_ui::theme;
use prw_window::app::App;
use prw_window::chatstate::ChatUse;
use prw_window::pane::Pane;
use prw_window::prw::Told;
#[cfg(feature = "plus")]
use serde_json::json;
use serde_json::Value;

#[cfg(feature = "plus")]
const OLD: &str = "We agreed the void should close the payment check. Make a ticket for it.";
const TITLE: &str = "Chat \u{b7} SHOP-8600";

#[cfg(feature = "plus")]
fn nineteen_ended() -> Vec<Value> {
    (1..=19)
        .map(|n| {
            json!({"name": format!("s{n}"), "role": "story", "yours": false, "live": false, "busy": false,
                "updated": 1_795_445_160, "state": "ended", "since": 1_795_441_560, "branch": "feature/SHOP-1"})
        })
        .collect()
}

fn dock(world: &Value) -> Harness<'static, App> {
    let reads = (0..200)
        .map(|_| Told {
            ok: true,
            body: world.clone(),
        })
        .collect();
    let (prw, _) = Watching::new();
    let mut harness = window("chatnohead.json", prw.tool_read_answers("/api/chat", reads));
    harness.state_mut().close_pane(Pane::List);
    harness.state_mut().close_pane(Pane::Detail);
    harness.state_mut().open_chat(ChatUse::ticket("SHOP-8600"));
    harness.run_steps(10);
    harness
}

fn world() -> Value {
    serde_json::from_str(CHAT_WORLD).unwrap()
}

fn tabs(harness: &Harness<'static, App>) -> usize {
    harness.state().state.chats.tabs.len()
}

#[cfg(feature = "plus")]
#[test]
fn a_cards_chat_shows_no_session_rows_and_its_entries_start_under_the_title() {
    let mut body = world();
    body["sessions"] = json!(nineteen_ended());
    let harness = dock(&body);
    for name in ["s1", "s19", "No session on this card yet", "Fewer"] {
        assert!(harness.query_by_label(name).is_none(), "{name} is drawn");
    }
    assert!(harness.query_by_label_contains("more").is_none());
    let pane = harness.state().pane_rect(Pane::Chat).unwrap();
    let first = harness.get_by_label(OLD).rect().top();
    assert!(
        first < pane.top() + 3.0 * theme::HEAD_ROW,
        "entry at {first}"
    );
}

#[test]
fn with_one_tab_the_title_is_the_only_chat_label() {
    let mut harness = dock(&world());
    assert_eq!(harness.query_all_by_label(TITLE).count(), 1);
    harness.state_mut().open_chat(ChatUse::clean());
    harness.run_steps(10);
    assert_eq!(tabs(&harness), 2);
    assert!(
        harness.query_all_by_label("SHOP-8600").count() >= 1,
        "its tab"
    );
    assert!(harness.query_all_by_label_contains("Chat").count() >= 2);
}

#[test]
fn with_one_tab_close_and_new_chat_stay_reachable() {
    let mut harness = dock(&world());
    harness.get_by_label(&format!("Close {TITLE}")).click();
    harness.run_steps(4);
    assert!(!harness.state().on_screen(Pane::Chat));
    harness.state_mut().open_chat(ChatUse::ticket("SHOP-8600"));
    harness.run_steps(10);
    plus(&mut harness);
    assert_eq!(tabs(&harness), 2);
}
