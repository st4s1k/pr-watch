use crate::common;

use crate::common::Told;
use common::plus::plus;
use common::watching::{window, Seen, Watching, CHAT_WORLD};
use egui_kittest::kittest::Queryable;
use egui_kittest::Harness;
use prw_ui::tabs::TabMark;
use prw_window::app::App;
use prw_window::chatbox::ChatBox;
use prw_window::chatstate::ChatUse;
use prw_window::pane::Pane;
use serde_json::{json, Value};
use std::sync::{Arc, Mutex};

const OLD: &str = "We agreed the void should close the payment check. Make a ticket for it.";

fn dock(prw: Watching) -> Harness<'static, App> {
    let mut harness = window("chattabs.json", prw);
    harness.state_mut().close_pane(Pane::List);
    harness.state_mut().close_pane(Pane::Detail);
    harness
}

fn opened(harness: &mut Harness<'static, App>, using: ChatUse) {
    harness.state_mut().open_chat(using);
    harness.run_steps(10);
}

fn posted(seen: &Arc<Mutex<Seen>>, path: &str) -> Vec<Value> {
    seen.lock()
        .unwrap()
        .tool_posts
        .iter()
        .filter(|(at, _)| at == path)
        .map(|(_, body)| body.clone())
        .collect()
}

fn tabs(harness: &Harness<'static, App>) -> usize {
    harness.state().state.chats.tabs.len()
}

fn shown(harness: &Harness<'static, App>, label: &str) -> bool {
    harness.query_all_by_label(label).next().is_some()
}

fn clean_thread() -> Told {
    let mut body: Value = serde_json::from_str(CHAT_WORLD).unwrap();
    body["chat"]["id"] = json!("ef56ab78");
    body["messages"] = json!([]);
    Told { ok: true, body }
}

#[test]
fn opening_a_chat_twice_gives_one_tab() {
    let (prw, seen) = Watching::new();
    let mut harness = dock(prw);
    opened(&mut harness, ChatUse::ticket("SHOP-8600"));
    opened(&mut harness, ChatUse::ticket("SHOP-8600"));
    assert_eq!(tabs(&harness), 1);
    assert_eq!(posted(&seen, "/api/chat/open").len(), 1);
}

#[test]
fn hiding_a_tab_posts_nothing_and_the_cards_chat_brings_it_back() {
    let (prw, seen) = Watching::new();
    let mut harness = dock(prw);
    opened(&mut harness, ChatUse::ticket("SHOP-8600"));
    opened(&mut harness, ChatUse::clean());
    harness.get_by_label("Hide SHOP-8600").click();
    harness.run_steps(4);
    assert_eq!(tabs(&harness), 1);
    assert_eq!(posted(&seen, "/api/chat/close"), [] as [Value; 0]);
    assert_eq!(posted(&seen, "/api/chat/stop"), [] as [Value; 0]);
    opened(&mut harness, ChatUse::ticket("SHOP-8600"));
    assert_eq!(tabs(&harness), 2);
    let back = harness.state().state.chats.current().unwrap();
    assert_eq!(back.id.as_deref(), Some("ab12cd34"));
    assert!(shown(&harness, OLD), "its thread is back");
}

#[test]
fn clear_gives_a_clean_chat_in_the_same_tab_and_shows_no_old_bubble() {
    let (prw, seen) = Watching::new();
    let cleared = Told {
        ok: true,
        body: json!({"ok": true, "chat": {"id": "ef56ab78", "state": "stopped"}}),
    };
    let first = Watching::tool_world("/api/chat");
    let prw = prw
        .tool_post_answers("/api/chat/clear", vec![cleared])
        .tool_read_answers("/api/chat", vec![first, clean_thread()]);
    let mut harness = dock(prw);
    opened(&mut harness, ChatUse::ticket("SHOP-8600"));
    assert!(shown(&harness, OLD));
    harness.get_by_label("Clear this chat").click();
    harness.run_steps(2);
    harness
        .get_by_label(prw_window::chattabview::CLEAR_YES)
        .click();
    harness.run_steps(10);
    assert_eq!(
        posted(&seen, "/api/chat/clear"),
        vec![json!({"id": "ab12cd34"})]
    );
    assert_eq!(tabs(&harness), 1);
    let tab = harness.state().state.chats.current().unwrap();
    assert_eq!(tab.id.as_deref(), Some("ef56ab78"));
    assert_eq!(tab.using, Some(ChatUse::clean()));
    assert!(!shown(&harness, OLD), "no old bubble");
}

#[test]
fn plus_opens_a_new_tab_with_no_context() {
    let (prw, seen) = Watching::new();
    let mut harness = dock(prw);
    opened(&mut harness, ChatUse::ticket("SHOP-8600"));
    plus(&mut harness);
    assert_eq!(tabs(&harness), 2);
    assert_eq!(harness.state().state.chats.picked, 1);
    assert_eq!(
        posted(&seen, "/api/chat/open").last(),
        Some(&json!({"args": {}}))
    );
    plus(&mut harness);
    assert_eq!(tabs(&harness), 3, "a clean chat always opens a tab");
}

#[test]
fn the_placeholder_is_message_and_never_names_the_session() {
    let mut named: Value = serde_json::from_str(CHAT_WORLD).unwrap();
    named["session"] = json!("SHOP-8600-ticket-chat");
    let (prw, _seen) = Watching::new();
    let prw = prw.tool_read_answers(
        "/api/chat",
        vec![Told {
            ok: true,
            body: named,
        }],
    );
    let mut harness = dock(prw);
    opened(&mut harness, ChatUse::ticket("SHOP-8600"));
    let tab = harness.state().state.chats.current().unwrap();
    assert_eq!(
        tab.thread.as_ref().unwrap().session,
        "SHOP-8600-ticket-chat"
    );
    assert_eq!(ChatBox::hint(""), "Message");
    assert_eq!(
        ChatBox::hint("Its session starts in the new repo"),
        "Its session starts in the new repo"
    );
}

#[test]
fn opening_a_chat_shows_the_hidden_chat_panel() {
    let (prw, _seen) = Watching::new();
    let mut harness = dock(prw);
    harness.state_mut().close_pane(Pane::Chat);
    harness.run_steps(2);
    assert!(!harness.state().on_screen(Pane::Chat));
    opened(&mut harness, ChatUse::ticket("SHOP-8600"));
    assert!(harness.state().on_screen(Pane::Chat));
}

#[test]
fn a_message_that_arrives_in_a_tab_behind_is_not_seen_until_you_pick_it() {
    let mut newer: Value = serde_json::from_str(CHAT_WORLD).unwrap();
    newer["messages"] = json!([{"n": 5, "at": "2026-11-23T14:40:00Z", "who": "session", "kind": "say",
        "run": false, "settled": false, "buttons": [], "fields": {}, "text": "The check is closed now."}]);
    newer["seen"] = json!(4);
    newer["unread"] = json!(true);
    let newer = Told {
        ok: true,
        body: newer,
    };
    let first = Watching::tool_world("/api/chat");
    let opened_as = |id: &str| Told {
        ok: true,
        body: json!({"ok": true, "chat": {"id": id, "state": "stopped"}}),
    };
    let (prw, seen) = Watching::new();
    let prw = prw
        .tool_post_answers(
            "/api/chat/open",
            vec![opened_as("ab12cd34"), opened_as("ef56ab78")],
        )
        .tool_read_answers(
            "/api/chat",
            vec![first, clean_thread(), newer.clone(), newer.clone(), newer],
        );
    let mut harness = dock(prw);
    opened(&mut harness, ChatUse::ticket("SHOP-8600"));
    opened(&mut harness, ChatUse::clean());
    let told = |seen: &Arc<Mutex<Seen>>| {
        posted(seen, "/api/chat/seen")
            .into_iter()
            .filter(|body| body["id"] == "ab12cd34")
            .collect::<Vec<_>>()
    };
    assert_eq!(told(&seen), vec![json!({"id": "ab12cd34", "n": 4})]);
    let later = harness.ctx.input(|i| i.time) + 31.0;
    harness.input_mut().time = Some(later);
    harness.run_steps(6);
    let behind = &harness.state().state.chats.tabs[0];
    assert_eq!(
        behind.thread.as_ref().unwrap().last(),
        5,
        "the tab behind was read"
    );
    assert_eq!(told(&seen).len(), 1, "a tab behind never posts seen");
    harness.state_mut().state.chats.pick(0);
    harness.run_steps(4);
    assert_eq!(
        told(&seen).last(),
        Some(&json!({"id": "ab12cd34", "n": 5})),
        "picked and shown, it is seen"
    );
}

#[test]
fn a_tab_name_has_no_chat_prefix() {
    let (prw, _seen) = Watching::new();
    let mut harness = dock(prw);
    opened(&mut harness, ChatUse::clean());
    opened(&mut harness, ChatUse::ticket("SHOP-8600"));
    assert!(shown(&harness, "Hide SHOP-8600"));
    assert!(!shown(&harness, "Hide Chat \u{b7} SHOP-8600"));
    assert!(
        shown(&harness, "Close Chat \u{b7} SHOP-8600"),
        "the pane title keeps it"
    );
}

#[test]
fn pressing_new_chat_twice_before_its_answer_sends_one_open_request() {
    let (prw, seen) = Watching::new();
    let prw = prw.holding_tool_posts("/api/chat/open");
    let mut harness = dock(prw);
    harness.get_by_label("Chat").click();
    harness.run_steps(4);
    harness.get_by_label("New chat").click();
    harness.run_steps(4);
    assert_eq!(posted(&seen, "/api/chat/open").len(), 1);
    harness.get_by_label("New chat").click();
    harness.run_steps(4);
    assert_eq!(
        posted(&seen, "/api/chat/open").len(),
        1,
        "a second press while the first open is in flight sends nothing"
    );
}

#[test]
fn undo_in_a_new_tab_never_brings_another_tabs_words() {
    let (prw, _seen) = Watching::new();
    let mut harness = dock(prw);
    opened(&mut harness, ChatUse::ticket("SHOP-8600"));
    harness.get_by_label("Message").click();
    harness.run_steps(2);
    harness
        .get_by_label("Message")
        .type_text("Close the void too");
    harness.run_steps(8);
    opened(&mut harness, ChatUse::clean());
    harness.get_by_label("Message").click();
    harness.run_steps(8);
    harness.key_press_modifiers(eframe::egui::Modifiers::COMMAND, eframe::egui::Key::Z);
    harness.run_steps(3);
    let chats = &harness.state().state.chats;
    assert_eq!(chats.picked, 1);
    assert_eq!(chats.tabs[0].input.text, "Close the void too");
    assert_eq!(chats.current().unwrap().input.text, "");
}

fn unread_thread() -> Told {
    let mut body: Value = serde_json::from_str(CHAT_WORLD).unwrap();
    body["messages"] = json!([{"n": 5, "at": "2026-11-23T14:40:00Z", "who": "session", "kind": "say",
        "run": false, "settled": false, "buttons": [], "fields": {}, "text": "The check is closed now."}]);
    body["seen"] = json!(4);
    body["unread"] = json!(true);
    Told { ok: true, body }
}

fn seen_refused() -> Told {
    Told {
        ok: false,
        body: json!({"ok": false, "message": "The chat store is busy."}),
    }
}

fn seen_kept() -> Told {
    Told {
        ok: true,
        body: Watching::tool_done("/api/chat/seen").body,
    }
}

fn still_frames(harness: &mut Harness<'static, App>, frames: usize) {
    let now = harness.ctx.input(|i| i.time);
    for _ in 0..frames {
        harness.input_mut().time = Some(now);
        harness.step();
    }
}

fn read_lands(harness: &mut Harness<'static, App>) {
    let later = harness.ctx.input(|i| i.time) + 3.5;
    harness.input_mut().time = Some(later);
    harness.step();
    still_frames(harness, 4);
}

fn seen_posts(seen: &Arc<Mutex<Seen>>) -> Vec<Value> {
    posted(seen, "/api/chat/seen")
}

fn unread_mark(harness: &Harness<'static, App>) -> TabMark {
    harness.state().state.chats.current().unwrap().mark()
}

fn unread_chat(seen_answers: Vec<Told>) -> (Harness<'static, App>, Arc<Mutex<Seen>>) {
    let (prw, seen) = Watching::new();
    let prw = prw
        .tool_read_answers("/api/chat", vec![unread_thread()])
        .tool_post_answers("/api/chat/seen", seen_answers);
    let mut harness = dock(prw);
    harness.state_mut().open_chat(ChatUse::ticket("SHOP-8600"));
    harness.step();
    still_frames(&mut harness, 10);
    (harness, seen)
}

#[test]
fn a_seen_mark_the_app_refused_is_sent_again_after_the_next_read_and_then_clears_the_tab() {
    let (mut harness, seen) = unread_chat(vec![seen_refused(), seen_kept()]);
    let once = json!({"id": "ab12cd34", "n": 5});
    assert_eq!(seen_posts(&seen), vec![once.clone()]);
    assert_eq!(
        unread_mark(&harness),
        TabMark::Unread,
        "the app was not told"
    );
    read_lands(&mut harness);
    assert_eq!(
        seen_posts(&seen),
        vec![once.clone(), once],
        "the read brings one more try"
    );
    assert_eq!(unread_mark(&harness), TabMark::None, "told, the mark goes");
}

#[test]
fn a_seen_mark_the_app_keeps_refusing_is_not_sent_again_before_a_read() {
    let (mut harness, seen) = unread_chat(vec![seen_refused()]);
    assert_eq!(seen_posts(&seen).len(), 1);
    still_frames(&mut harness, 20);
    assert_eq!(seen_posts(&seen).len(), 1, "no press on every frame");
    assert_eq!(unread_mark(&harness), TabMark::Unread);
}

#[test]
fn a_seen_mark_the_app_keeps_refusing_is_tried_once_per_read() {
    let (mut harness, seen) = unread_chat(vec![seen_refused()]);
    assert_eq!(seen_posts(&seen).len(), 1);
    for read in 1..=3 {
        read_lands(&mut harness);
        still_frames(&mut harness, 8);
        assert_eq!(seen_posts(&seen).len(), 1 + read, "one try for read {read}");
    }
    assert_eq!(unread_mark(&harness), TabMark::Unread);
}
