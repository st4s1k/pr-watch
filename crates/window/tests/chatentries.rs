use crate::common;

use crate::common::Told;
#[cfg(feature = "plus")]
use common::fixed::{Calls, Fixed, REVIEWS_WORLD, STARTED_WORLD, TICKETS_WORLD, WORLD};
use common::watching::{window, Seen, Watching, CHAT_WORLD};
#[cfg(feature = "plus")]
use eframe::egui;
use egui_kittest::kittest::Queryable;
use egui_kittest::Harness;
use prw_window::app::App;
use prw_window::chatstate::ChatUse;
#[cfg(feature = "plus")]
use prw_window::myprs::MyPrs;
use prw_window::pane::Pane;
use serde_json::{json, Value};
use std::sync::{Arc, Mutex};

#[cfg(feature = "plus")]
const GROUPED: &str = include_str!("worlds/my-prs-story-folded.json");
#[cfg(feature = "plus")]
const OPEN: &str = "POST /api/chat/open";

#[cfg(feature = "plus")]
fn entries(name: &str, prs: &str, tickets: &'static str) -> (Harness<'static, App>, Calls) {
    common::watching::fix_clock();
    let mut prs = serde_json::from_str::<MyPrs>(prs).expect("valid my-prs world fixture");
    prs.jira_signed_in = true;
    let fixed = Fixed::new(prs, tickets, REVIEWS_WORLD);
    let calls = Arc::clone(&fixed.calls);
    let layout = common::watching::fresh(name);
    let mut harness =
        prw_ui::kit_harness::builder(&prw_ui::theme::SPRING_NIGHT, crate::common::setup)
            .with_size(egui::vec2(1400.0, 900.0))
            .build_eframe(move |_cc| App::new(layout, Box::new(fixed)));
    harness.run_steps(3);
    (harness, calls)
}

#[cfg(feature = "plus")]
fn shown(harness: &Harness<'static, App>, label: &str) -> bool {
    harness.query_all_by_label(label).next().is_some()
}

#[cfg(feature = "plus")]
fn press_last(harness: &mut Harness<'static, App>, label: &str) {
    harness
        .query_all_by_label(label)
        .last()
        .unwrap_or_else(|| panic!("no {label:?}"))
        .click();
    harness.run_steps(10);
}

#[cfg(feature = "plus")]
fn opened(calls: &Calls) -> usize {
    calls
        .lock()
        .unwrap()
        .iter()
        .filter(|call| *call == OPEN)
        .count()
}

#[cfg(feature = "plus")]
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

#[cfg(feature = "plus")]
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

#[cfg(feature = "plus")]
fn repos(harness: &mut Harness<'static, App>) {
    harness.state_mut().focus_pane(Pane::Sidebar);
    harness.run_steps(3);
}

#[cfg(feature = "plus")]
fn tickets_only(harness: &mut Harness<'static, App>) {
    harness.state_mut().close_pane(Pane::List);
    harness.state_mut().close_pane(Pane::Detail);
    harness.state_mut().focus_pane(Pane::Tickets);
    harness.run_steps(10);
}

#[cfg(feature = "plus")]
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

#[cfg(feature = "plus")]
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

#[cfg(feature = "plus")]
#[test]
fn ask_on_a_not_ready_row_opens_the_prs_chat_with_the_row_quoted() {
    let (mut harness, _) = entries("chat-entries-ask.json", WORLD, TICKETS_WORLD);
    harness.get_by_label("Open Detail for api#221").click();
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

#[cfg(feature = "plus")]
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

#[cfg(feature = "plus")]
#[test]
fn clicking_a_chat_icon_with_an_unread_bubble_clears_it_on_the_first_click() {
    let (mut harness, calls) = entries("chat-entries-unread-click.json", WORLD, TICKETS_WORLD);
    tickets_only(&mut harness);
    assert!(shown(&harness, "Chat about API-31, new messages"));
    press_last(&mut harness, "Chat about API-31, new messages");
    assert!(
        !shown(&harness, "Chat about API-31, new messages"),
        "the unread bubble clears on the first click"
    );
    assert!(shown(&harness, "Chat about API-31"));
    let log = calls.lock().unwrap();
    let seen_at = log
        .iter()
        .position(|call| call.starts_with("POST /api/chat/seen"))
        .expect("POST /api/chat/seen sent");
    assert!(
        log[seen_at + 1..]
            .iter()
            .any(|call| call.starts_with("GET /api/ticketchat")),
        "POST /api/chat/seen refreshes TicketChats: {log:?}"
    );
}

const CHIP_ITEMS: [(&str, &str); 3] = [
    ("Check blockers", "What blocks this right now?"),
    ("Open PRs", "Which open PRs wait on me?"),
    ("Next step", "What should I do next?"),
];

fn chips_surface(n: i64, closed: bool) -> Value {
    let mut components = Vec::new();
    let mut children = Vec::new();
    for (idx, (label, question)) in CHIP_ITEMS.iter().enumerate() {
        let b = format!("b{}", idx + 1);
        let t = format!("t{}", idx + 1);
        children.push(json!(b));
        components.push(json!({"id": t, "component": "Text", "text": label}));
        components.push(json!({
            "id": b,
            "component": "Button",
            "child": t,
            "action": {"event": {"name": "say", "context": {"text": question}}}
        }));
    }
    components.insert(
        0,
        json!({"id": "root", "component": "Row", "children": children}),
    );
    json!({
        "n": n,
        "at": "2026-12-04T15:54:00Z",
        "who": "session",
        "kind": "surface",
        "run": false,
        "settled": false,
        "buttons": [],
        "text": "Widget chips",
        "fields": {
            "surfaceId": "chips",
            "messages": [{
                "version": "1.0",
                "createSurface": {
                    "surfaceId": "chips",
                    "catalogId": "https://a2ui.org/specification/v1_0/catalogs/basic/catalog.json",
                    "components": components
                }
            }],
            "acted": [],
            "closed": closed
        }
    })
}

fn thread_with(
    name: &str,
    using: ChatUse,
    messages: Vec<Value>,
) -> (Harness<'static, App>, Arc<Mutex<Seen>>) {
    thread_sequence(name, using, messages, false)
}

fn thread_sequence(
    name: &str,
    using: ChatUse,
    messages: Vec<Value>,
    clears_empty: bool,
) -> (Harness<'static, App>, Arc<Mutex<Seen>>) {
    let cleared = Told {
        ok: true,
        body: json!({"ok": true, "chat": {"id": "ef56ab78", "state": "stopped"}}),
    };
    let mut first_body: Value = serde_json::from_str(CHAT_WORLD).unwrap();
    first_body["messages"] = Value::Array(messages);
    let mut reads = vec![Told {
        ok: true,
        body: first_body,
    }];
    if clears_empty {
        let mut empty_body: Value = serde_json::from_str(CHAT_WORLD).unwrap();
        empty_body["chat"]["id"] = json!("ef56ab78");
        empty_body["messages"] = json!([]);
        reads.push(Told {
            ok: true,
            body: empty_body,
        });
    }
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
    let (mut harness, seen) = thread_with(
        "chat-chips.json",
        ChatUse::clean(),
        vec![chips_surface(1, false)],
    );
    for (n, (chip, question)) in CHIP_ITEMS.iter().enumerate() {
        harness.get_by_label(chip).click();
        harness.run_steps(6);
        assert_eq!(sent(&seen).len(), n + 1, "{chip}");
        assert_eq!(sent(&seen).last().map(String::as_str), Some(*question));
        assert_ne!(sent(&seen).last().map(String::as_str), Some(*chip));
    }
    assert!(
        !seen
            .lock()
            .unwrap()
            .tool_posts
            .iter()
            .any(|(path, _)| path == "/api/chat/widget"),
        "chips press sends a chat message, not a widget action"
    );
}

#[test]
fn a_chip_press_keeps_what_you_typed_in_the_box() {
    let (mut harness, seen) = thread_with(
        "chat-chips-keep.json",
        ChatUse::ticket("PRJ-7"),
        vec![chips_surface(1, false)],
    );
    harness
        .state_mut()
        .state
        .chats
        .current_mut()
        .unwrap()
        .input
        .text = "> a quoted row".into();
    harness.get_by_label(CHIP_ITEMS[0].0).click();
    harness.run_steps(6);
    assert_eq!(sent(&seen), [CHIP_ITEMS[0].1]);
    assert_eq!(
        harness.state().state.chats.current().unwrap().input.text,
        "> a quoted row"
    );
}

#[test]
fn ask_run_twice_opens_two_clean_tabs() {
    let (prw, _) = Watching::new();
    let mut harness = window("chat-ask-twice.json", prw);
    harness.state_mut().ask();
    harness.run_steps(6);
    harness.state_mut().ask();
    harness.run_steps(6);
    let tabs = &harness.state().state.chats.tabs;
    assert_eq!(tabs.len(), 2);
    assert!(tabs
        .iter()
        .all(|tab| tab.using.as_ref().is_some_and(ChatUse::is_clean)));
}

#[test]
fn a_tab_after_clear_drops_session_chips_and_keeps_general_quick_chips() {
    let (mut harness, _) = thread_sequence(
        "chat-chips-clear.json",
        ChatUse::ticket("PRJ-7"),
        vec![chips_surface(1, false)],
        true,
    );
    assert!(harness.query_by_label(CHIP_ITEMS[0].0).is_some());
    assert!(harness.query_by_label("Why is it stuck?").is_some());
    assert!(harness.query_by_label("What is next?").is_some());
    harness.get_by_label("Clear this chat").click();
    harness.run_steps(2);
    harness
        .get_by_label(prw_window::chattabview::CLEAR_YES)
        .click();
    harness.run_steps(10);
    for (chip, _) in CHIP_ITEMS {
        assert!(harness.query_by_label(chip).is_none(), "{chip} after Clear");
    }
    for card_only in ["Why is it stuck?", "What is next?"] {
        assert!(
            harness.query_by_label(card_only).is_none(),
            "{card_only} after Clear"
        );
    }
    for general in [
        "Stand-up",
        "What waits on whom",
        "Overnight",
        "Sprint end",
        "Jira vs reality",
    ] {
        assert!(
            harness.query_by_label(general).is_some(),
            "{general} after Clear"
        );
    }
}

#[test]
fn general_quick_chips_send_full_prompts_and_stay_available_in_active_chats() {
    let talked = json!({
        "n": 1,
        "at": "2026-12-04T15:55:00Z",
        "who": "you",
        "kind": "say",
        "run": false,
        "settled": false,
        "buttons": [],
        "text": "Hello",
        "fields": {}
    });
    let (mut harness, seen) =
        thread_with("chat-chips-general.json", ChatUse::clean(), vec![talked]);
    for (chip, _) in CHIP_ITEMS {
        assert!(harness.query_by_label(chip).is_none());
    }
    for card_only in ["Why is it stuck?", "What is next?"] {
        assert!(harness.query_by_label(card_only).is_none(), "{card_only}");
    }
    let expected = [
        (
            "Stand-up",
            "Daily stand-up (short enough to say out loud in 30 seconds): only status changes since Friday 20 Nov \u{2014} what moved or finished, what I am working on today, and any blockers with a one-line reason. Skip unchanged older items.",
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
    for (n, (label, prompt)) in expected.iter().enumerate() {
        harness.get_by_label(label).click();
        harness.run_steps(6);
        assert_eq!(sent(&seen).len(), n + 1, "{label}");
        assert_eq!(sent(&seen).last().map(String::as_str), Some(*prompt));
        assert!(
            harness.query_by_label(label).is_some(),
            "{label} stays visible after sending"
        );
    }
}

#[test]
fn card_chat_shows_persistent_card_quick_chips_even_after_messages() {
    let talked = json!({
        "n": 1,
        "at": "2026-12-04T15:55:00Z",
        "who": "you",
        "kind": "say",
        "run": false,
        "settled": false,
        "buttons": [],
        "text": "Status?",
        "fields": {}
    });
    let (mut harness, seen) = thread_with(
        "chat-chips-card.json",
        ChatUse::pr("api#221", Some("API-12")),
        vec![talked],
    );
    for general in [
        "Stand-up",
        "What waits on whom",
        "Overnight",
        "Sprint end",
        "Jira vs reality",
    ] {
        assert!(harness.query_by_label(general).is_none(), "{general}");
    }
    for (n, label) in ["Why is it stuck?", "What is next?"].iter().enumerate() {
        harness.get_by_label(label).click();
        harness.run_steps(6);
        assert_eq!(sent(&seen).len(), n + 1, "{label}");
        assert_eq!(sent(&seen).last().map(String::as_str), Some(*label));
        assert!(
            harness.query_by_label(label).is_some(),
            "{label} stays visible after sending"
        );
    }
}

#[test]
fn talked_or_closed_chips_surface_hides_session_chips_but_keeps_quick_chips() {
    let talked = json!({
        "n": 2,
        "at": "2026-12-04T15:55:00Z",
        "who": "you",
        "kind": "say",
        "run": false,
        "settled": false,
        "buttons": [],
        "text": "Hello",
        "fields": {}
    });
    let (harness, _) = thread_with(
        "chat-chips-talked.json",
        ChatUse::clean(),
        vec![chips_surface(1, false), talked],
    );
    for (chip, _) in CHIP_ITEMS {
        assert!(harness.query_by_label(chip).is_none(), "talked: {chip}");
    }
    assert!(harness.query_by_label("Stand-up").is_some());

    let (harness, _) = thread_with(
        "chat-chips-closed.json",
        ChatUse::clean(),
        vec![chips_surface(1, true)],
    );
    for (chip, _) in CHIP_ITEMS {
        assert!(harness.query_by_label(chip).is_none(), "closed: {chip}");
    }
    assert!(harness.query_by_label("Stand-up").is_some());
}

#[test]
fn clicking_a_quick_prompt_chip_shows_the_message_before_the_server_replies() {
    let mut body: Value = serde_json::from_str(CHAT_WORLD).unwrap();
    body["messages"] = json!([]);
    let (prw, seen) = Watching::new();
    let prw = prw
        .tool_read_answers("/api/chat", vec![Told { ok: true, body }])
        .holding_tool_posts("/api/chat/send");
    let mut harness = window("chat-chips-optimistic.json", prw);
    harness.state_mut().close_pane(Pane::List);
    harness.state_mut().close_pane(Pane::Detail);
    harness
        .state_mut()
        .open_chat(ChatUse::pr("api#221", Some("API-12")));
    harness.run_steps(10);

    harness.get_by_label("What is next?").click();
    harness.run_steps(3);

    assert_eq!(seen.lock().unwrap().held_tools.len(), 1);
    let sending = harness
        .state()
        .state
        .chats
        .current()
        .unwrap()
        .sending
        .as_ref()
        .expect("quick-prompt chip shows optimistic sending message");
    assert_eq!(sending.message.text, "What is next?");
    assert!(harness.query_by_label("Sending\u{2026}").is_some());
}

#[test]
fn hovering_a_quick_prompt_chip_shows_its_question_text() {
    let (prw, _) = Watching::new();
    let mut harness = window("chat-chip-hover.json", prw);
    harness.state_mut().close_pane(Pane::List);
    harness.state_mut().close_pane(Pane::Detail);
    harness.state_mut().open_chat(ChatUse::clean());
    harness.run_steps(10);

    harness.get_by_label("What waits on whom").hover();
    harness.run_steps(40);
    assert!(
        harness
            .query_by_label("What waits on whom? List each open PR and ticket and who holds it.")
            .is_some(),
        "chip hover must show its full question"
    );
}
