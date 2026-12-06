use crate::common;

use common::fixed::{Calls, Fixed, REVIEWS_WORLD, STARTED_WORLD, TICKETS_WORLD, WORLD};
use common::watching::{window, Seen, Watching, CHAT_WORLD};
use eframe::egui;
use egui_kittest::kittest::Queryable;
use egui_kittest::Harness;
use prw_window::app::App;
use prw_window::chatstate::ChatUse;
use prw_window::myprs::MyPrs;
use prw_window::pane::Pane;
use prw_window::prw::Told;
use prw_window::window::Window;
use serde_json::{json, Value};
use std::sync::{Arc, Mutex};

const GROUPED: &str = include_str!("worlds/my-prs-story-folded.json");
const OPEN: &str = "POST /api/chat/open";

fn entries(name: &str, prs: &str, tickets: &'static str) -> (Harness<'static, App>, Calls) {
    common::watching::fix_clock();
    let mut prs = MyPrs::parse(prs).expect("valid my-prs world fixture");
    prs.jira_signed_in = true;
    let fixed = Fixed::new(prs, tickets, REVIEWS_WORLD);
    let calls = Arc::clone(&fixed.calls);
    let layout = common::watching::fresh(name);
    let mut harness = Harness::builder()
        .with_size(egui::vec2(1400.0, 900.0))
        .with_context_setup(Window::setup)
        .build_eframe(move |_cc| App::new(layout, Box::new(fixed)));
    harness.run_steps(3);
    (harness, calls)
}

fn shown(harness: &Harness<'static, App>, label: &str) -> bool {
    harness.query_all_by_label(label).next().is_some()
}

fn press_last(harness: &mut Harness<'static, App>, label: &str) {
    harness
        .query_all_by_label(label)
        .last()
        .unwrap_or_else(|| panic!("no {label:?}"))
        .click();
    harness.run_steps(10);
}

fn opened(calls: &Calls) -> usize {
    calls
        .lock()
        .unwrap()
        .iter()
        .filter(|call| *call == OPEN)
        .count()
}

fn tab_args(harness: &Harness<'static, App>) -> Vec<Value> {
    harness
        .state()
        .state
        .chats
        .tabs
        .iter()
        .filter_map(|tab| tab.using.as_ref().map(|using| using.args.clone()))
        .collect()
}

fn picked_args(harness: &Harness<'static, App>) -> Value {
    harness
        .state()
        .state
        .chats
        .current()
        .and_then(|tab| tab.using.as_ref())
        .map(|using| using.args.clone())
        .unwrap_or_default()
}

fn repos(harness: &mut Harness<'static, App>) {
    harness.state_mut().focus_pane(Pane::Sidebar);
    harness.run_steps(3);
}

fn tickets_only(harness: &mut Harness<'static, App>) {
    harness.state_mut().close_pane(Pane::List);
    harness.state_mut().close_pane(Pane::Detail);
    harness.state_mut().focus_pane(Pane::Tickets);
    harness.run_steps(10);
}

#[test]
fn chat_shows_at_rest_on_every_repo_pr_ticket_and_subtask_row() {
    let (mut harness, _) = entries("chat-entries-prs.json", GROUPED, TICKETS_WORLD);
    repos(&mut harness);
    for label in [
        "Chat about api",
        "Chat about API-5",
        "Chat about API-8",
        "Chat about api#243",
    ] {
        assert!(shown(&harness, label), "{label} at rest");
    }
    assert!(
        !shown(&harness, "Chat about All repos"),
        "All repos has no chat"
    );

    let (mut harness, _) = entries("chat-entries-tickets.json", WORLD, TICKETS_WORLD);
    tickets_only(&mut harness);
    assert!(shown(&harness, "Chat about API-40"), "a ticket row");
    harness
        .get_by_label("Rotate the keys of the upload client")
        .click();
    harness.run_steps(10);
    assert!(shown(&harness, "Chat about API-33"), "a subtask row");
}

#[test]
fn each_entry_point_opens_one_tab_with_its_context_and_a_second_press_selects_it() {
    let (mut harness, calls) = entries("chat-entries-each.json", WORLD, TICKETS_WORLD);
    press_last(&mut harness, "Chat about api#221");
    assert_eq!(
        picked_args(&harness),
        json!({"pr": "api#221", "key": "API-12"})
    );
    harness.get_by_label("Retry upload on timeout").click();
    harness.run_steps(10);
    press_last(&mut harness, "Chat about api#221");
    assert_eq!(opened(&calls), 1, "the bar's Chat selects the PR's tab");

    repos(&mut harness);
    press_last(&mut harness, "Chat about api");
    assert_eq!(picked_args(&harness), json!({"repo": "api"}));
    repos(&mut harness);
    press_last(&mut harness, "Chat about api");
    assert_eq!(opened(&calls), 2);

    tickets_only(&mut harness);
    press_last(&mut harness, "Chat about API-40");
    assert_eq!(picked_args(&harness), json!({"key": "API-40"}));
    press_last(&mut harness, "Chat about API-40");
    assert_eq!(opened(&calls), 3);
    assert_eq!(
        tab_args(&harness),
        [
            json!({"pr": "api#221", "key": "API-12"}),
            json!({"repo": "api"}),
            json!({"key": "API-40"})
        ]
    );

    let (mut harness, calls) = entries("chat-entries-card.json", WORLD, STARTED_WORLD);
    tickets_only(&mut harness);
    harness
        .query_all_by_label("Cancel the order state")
        .next()
        .unwrap()
        .click();
    harness.run_steps(10);
    press_last(&mut harness, "Chat about API-191");
    assert_eq!(picked_args(&harness), json!({"key": "API-191"}));
    press_last(&mut harness, "Chat about API-191");
    assert_eq!(opened(&calls), 1, "the opened card's Chat");
}

#[test]
fn ask_on_a_not_ready_row_opens_the_prs_chat_with_the_row_quoted() {
    let (mut harness, _) = entries("chat-entries-ask.json", WORLD, TICKETS_WORLD);
    harness.get_by_label("Retry upload on timeout").click();
    harness.run_steps(10);
    harness.get_by_label("Teammate's approval").hover();
    harness.run_steps(3);
    harness.get_by_label("Ask \u{203a}").click();
    harness.run_steps(10);
    assert_eq!(
        picked_args(&harness),
        json!({"pr": "api#221", "key": "API-12"}),
        "the quote is not in the args: a PR keeps one chat"
    );
    let text = &harness.state().state.chats.current().unwrap().input.text;
    assert!(
        text.starts_with("> Teammate's approval \u{b7} a teammate"),
        "{text:?}"
    );
}

#[test]
fn a_closed_row_with_an_unread_chat_marks_its_chat_icon_and_opening_the_row_clears_it() {
    let (mut harness, calls) = entries("chat-entries-unread.json", WORLD, TICKETS_WORLD);
    tickets_only(&mut harness);
    assert!(shown(&harness, "Chat about API-31, new messages"));
    assert!(
        shown(&harness, "Chat about API-40"),
        "a chat with no new words has no mark"
    );
    harness
        .get_by_label("Rotate the keys of the upload client")
        .click();
    harness.run_steps(10);
    harness
        .get_by_label("Rotate the keys of the upload client")
        .click();
    harness.run_steps(10);
    assert!(
        !shown(&harness, "Chat about API-31, new messages"),
        "opening the row clears the mark"
    );
    assert!(shown(&harness, "Chat about API-31"));
    assert!(
        !calls
            .lock()
            .unwrap()
            .iter()
            .any(|call| call.starts_with("POST /api/chat/seen")),
        "the window alone forgets the mark"
    );
}

const CHIPS: [(&str, &str); 5] = [
    (
        "Stand-up",
        "Stand-up: what did I do yesterday, what is today, what is next, and what should I ask for?",
    ),
    (
        "What waits on whom",
        "What waits on whom? List each open PR and ticket and who holds it.",
    ),
    (
        "Overnight",
        "What did PR Watch do while I was away, and what failed or got stuck?",
    ),
    (
        "Sprint end",
        "What is open in the sprint, and what is at risk today?",
    ),
    (
        "Jira vs reality",
        "Which tickets have a Jira status that does not match their PR?",
    ),
];

fn quiet(name: &str, using: ChatUse) -> (Harness<'static, App>, Arc<Mutex<Seen>>) {
    let cleared = Told {
        ok: true,
        body: json!({"ok": true, "chat": {"id": "ef56ab78", "state": "stopped"}}),
    };
    let mut body: Value = serde_json::from_str(CHAT_WORLD).unwrap();
    body["messages"] = json!([]);
    let reads = (0..300)
        .map(|_| Told {
            ok: true,
            body: body.clone(),
        })
        .collect();
    let (prw, seen) = Watching::new();
    let prw = prw
        .tool_read_answers("/api/chat", reads)
        .tool_post_answers("/api/chat/clear", vec![cleared]);
    let mut harness = window(name, prw);
    harness.state_mut().close_pane(Pane::List);
    harness.state_mut().close_pane(Pane::Detail);
    harness.state_mut().open_chat(using);
    harness.run_steps(10);
    (harness, seen)
}

fn sent(seen: &Arc<Mutex<Seen>>) -> Vec<String> {
    seen.lock()
        .unwrap()
        .tool_posts
        .iter()
        .filter(|(path, _)| path == "/api/chat/send")
        .filter_map(|(_, body)| body["text"].as_str().map(String::from))
        .collect()
}

#[test]
fn each_chip_sends_its_question() {
    let (mut harness, seen) = quiet("chat-chips.json", ChatUse::clean());
    for (n, (chip, question)) in CHIPS.iter().enumerate() {
        harness.get_by_label(chip).click();
        harness.run_steps(6);
        assert_eq!(sent(&seen).len(), n + 1, "{chip}");
        assert_eq!(sent(&seen).last().map(String::as_str), Some(*question));
    }
    let (mut harness, seen) = quiet("chat-chips-card.json", ChatUse::ticket("PRJ-7"));
    assert!(
        harness.query_by_label("Stand-up").is_none(),
        "a card's chat has one chip"
    );
    harness.get_by_label("Why is it stuck?").click();
    harness.run_steps(6);
    assert_eq!(sent(&seen), ["Why is it stuck?"]);
}

#[test]
fn a_chip_press_keeps_what_you_typed_in_the_box() {
    let (mut harness, seen) = quiet("chat-chips-keep.json", ChatUse::ticket("PRJ-7"));
    harness
        .state_mut()
        .state
        .chats
        .current_mut()
        .unwrap()
        .input
        .text = "> a quoted row".into();
    harness.get_by_label("Why is it stuck?").click();
    harness.run_steps(6);
    assert_eq!(sent(&seen), ["Why is it stuck?"]);
    assert_eq!(
        harness.state().state.chats.current().unwrap().input.text,
        "> a quoted row"
    );
}

#[test]
fn ask_pressed_twice_opens_two_clean_tabs() {
    let (prw, _) = Watching::new();
    let mut harness = window("chat-ask-twice.json", prw);
    harness.get_by_label("Ask").click();
    harness.run_steps(6);
    harness.get_by_label("Ask").click();
    harness.run_steps(6);
    let tabs = &harness.state().state.chats.tabs;
    assert_eq!(tabs.len(), 2);
    assert!(tabs
        .iter()
        .all(|tab| tab.using.as_ref().is_some_and(ChatUse::is_clean)));
}

#[test]
fn a_tab_after_clear_shows_the_five_chips() {
    let (mut harness, _) = quiet("chat-chips-clear.json", ChatUse::ticket("PRJ-7"));
    assert!(harness.query_by_label("Stand-up").is_none());
    harness.get_by_label("Clear").click();
    harness.run_steps(10);
    for (chip, _) in CHIPS {
        assert!(harness.query_by_label(chip).is_some(), "{chip} after Clear");
    }
}
