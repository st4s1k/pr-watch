use crate::common;

use common::plus::press;
use common::watching::{window, Seen, Watching};
use eframe::egui::{accesskit::Role, epaint::Shape};
use egui_kittest::{
    kittest::{NodeT, Queryable},
    Harness,
};
use prw_ui::theme;
use prw_window::app::App;
use prw_window::chatstate::ChatUse;
use prw_window::pane::Pane;
use serde_json::Value;
use std::sync::{Arc, Mutex};

const TITLE: &str = "Chat \u{b7} SHOP-4664";

fn chats(name: &str, prw: Watching, tabs: usize) -> Harness<'static, App> {
    let mut harness = window(name, prw);
    harness.state_mut().close_pane(Pane::List);
    harness.state_mut().close_pane(Pane::Detail);
    harness.state_mut().open_chat(ChatUse::ticket("SHOP-4664"));
    harness.run_steps(10);
    if tabs > 1 {
        harness.state_mut().open_chat(ChatUse::clean());
        harness.run_steps(10);
        harness.state_mut().state.chats.pick(0);
        harness.run_steps(4);
    }
    harness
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

fn written(harness: &Harness<'static, App>, words: &str) -> bool {
    fn holds(shape: &Shape, words: &str) -> bool {
        match shape {
            Shape::Text(text) => text.galley.text() == words,
            Shape::Vec(shapes) => shapes.iter().any(|shape| holds(shape, words)),
            _ => false,
        }
    }
    harness
        .output()
        .shapes
        .iter()
        .any(|clipped| holds(&clipped.shape, words))
}

fn in_head(harness: &Harness<'static, App>, label: &str) -> bool {
    let top = harness.state().pane_rect(Pane::Chat).unwrap().top();
    harness.query_all_by_label(label).any(|node| {
        let rect = node.rect();
        rect.top() >= top - 1.0 && rect.bottom() <= top + theme::HEAD_ROW + 1.0
    })
}

#[test]
fn the_head_has_no_end_button_with_one_chat_or_two() {
    for count in [1, 2] {
        let (prw, _) = Watching::new();
        let harness = chats(&format!("chathead-end-{count}.json"), prw, count);
        assert_eq!(tabs(&harness), count);
        assert!(
            harness.query_by_label("End chat session").is_none(),
            "End chat session with {count}"
        );
    }
}

#[test]
fn clear_is_an_icon_with_no_word_until_hover_and_a_press_clears() {
    let (prw, seen) = Watching::new();
    let mut harness = chats("chathead-clear.json", prw, 1);
    assert!(in_head(&harness, "Clear"));
    assert_eq!(
        harness.get_by_label("Clear").rect().size(),
        theme::ICON_BUTTON
    );
    assert!(!written(&harness, "Clear"), "the word is drawn");
    let clear = harness.get_by_label("Clear").rect();
    let add = harness.get_by_label("New chat").rect();
    let close = harness.get_by_label(&format!("Close {TITLE}")).rect();
    assert!(clear.right() <= add.left() + 0.5, "{clear:?} {add:?}");
    assert!(add.right() <= close.left() + 0.5, "{add:?} {close:?}");
    harness.get_by_label("Clear").hover();
    harness.run_steps(40);
    assert!(written(&harness, "Clear"), "no word on hover");
    harness
        .get_all_by_label("Clear")
        .find(|node| node.accesskit_node().role() == Role::Button)
        .expect("the button")
        .click();
    harness.run_steps(8);
    assert_eq!(posted(&seen, "/api/chat/clear").len(), 1);
}

#[test]
fn while_clearing_the_button_is_disabled_and_says_so() {
    let (prw, seen) = Watching::new();
    let mut harness = chats(
        "chathead-clearing.json",
        prw.holding_tool_posts("/api/chat/clear"),
        1,
    );
    harness.get_by_label("Clear").click();
    harness.run_steps(2);
    assert!(written(&harness, "Clearing\u{2026}"));
    assert!(harness
        .get_by_label("Clearing\u{2026}")
        .accesskit_node()
        .is_disabled());
    assert!(harness.query_by_label("Clear").is_none());
    harness.get_by_label("Clearing\u{2026}").click();
    harness.run_steps(2);
    assert_eq!(posted(&seen, "/api/chat/clear").len(), 1);
}

#[test]
fn with_two_tabs_the_strip_has_the_plus_and_the_crosses_and_the_head_has_clear() {
    let (prw, _) = Watching::new();
    let harness = chats("chathead-two.json", prw, 2);
    assert!(in_head(&harness, "Clear"));
    assert_eq!(harness.query_all_by_label("New chat").count(), 1);
    assert!(!in_head(&harness, "New chat"));
    assert!(!in_head(&harness, &format!("Hide {TITLE}")));
    harness.get_by_label(&format!("Hide {TITLE}"));
}

#[test]
fn the_head_row_keeps_its_height() {
    for count in [1, 2] {
        let (prw, _) = Watching::new();
        let harness = chats(&format!("chathead-high-{count}.json"), prw, count);
        let close = harness.get_by_label(&format!("Close {TITLE}")).rect();
        let clear = harness.get_by_label("Clear").rect();
        assert!((close.height() - theme::HEAD_ROW).abs() <= 0.5);
        assert!((clear.height() - theme::HEAD_ROW).abs() <= 0.5);
        assert!((clear.top() - close.top()).abs() <= 0.5);
        assert!(in_head(&harness, "Clear"));
    }
}

#[cfg(not(feature = "dev"))]
#[test]
fn the_plus_opens_a_chat_at_once_with_no_menu() {
    for count in [1, 2] {
        let (prw, _) = Watching::new();
        let mut harness = chats(&format!("chathead-plus-{count}.json"), prw, count);
        press(&mut harness);
        assert_eq!(tabs(&harness), count + 1);
        assert!(harness.query_by_label("Dev chat").is_none());
    }
}

#[cfg(feature = "dev")]
#[test]
fn the_plus_opens_a_menu_with_new_chat_and_dev_chat() {
    for count in [1, 2] {
        for (row, dev) in [("New chat", false), ("Dev chat", true)] {
            let (prw, seen) = Watching::new();
            let name = format!("chathead-menu-{count}-{dev}.json");
            let mut harness = chats(&name, prw, count);
            let before = posted(&seen, "/api/chat/open").len();
            press(&mut harness);
            assert_eq!(tabs(&harness), count, "the press only opens the menu");
            harness.get_by_label("Dev chat");
            assert_eq!(harness.query_all_by_label("New chat").count(), 2);
            harness
                .get_all_by_label(row)
                .last()
                .expect("the menu row")
                .click();
            harness.run_steps(8);
            let opened = posted(&seen, "/api/chat/open");
            assert_eq!(opened.len(), before + 1, "{opened:?}");
            assert_eq!(
                opened.last().unwrap()["args"]["name"] == "pr-watch-dev",
                dev,
                "{opened:?}"
            );
        }
    }
}
