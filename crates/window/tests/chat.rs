use crate::common;
use common::label_shown;

use crate::common::Told;
use common::watching::{
    posted, window, window_sized, Seen, Watching, CHAT_DRAFT_WORLD, CHAT_WORLD,
};
use eframe::egui;
use egui_kittest::kittest::{NodeT, Queryable};
use egui_kittest::Harness;
use prw_window::app::App;
use prw_window::chatstate::ChatUse;
use prw_window::pane::Pane;
use serde_json::{json, Value};
use std::sync::{Arc, Mutex};

fn chat_window(name: &str, prw: Watching) -> Harness<'static, App> {
    let mut harness = window(name, prw);
    harness.state_mut().close_pane(Pane::List);
    harness.state_mut().close_pane(Pane::Detail);
    harness.state_mut().open_chat(ChatUse::clean());
    harness.run_steps(10);
    harness
}

fn thread(change: impl FnOnce(&mut Value)) -> Told {
    let mut body: Value = serde_json::from_str(CHAT_WORLD).unwrap();
    change(&mut body);
    Told { ok: true, body }
}

#[test]
fn opening_the_chat_asks_prw_for_it_and_draws_its_thread() {
    let (prw, seen) = Watching::new();
    let harness = chat_window("chat-open.json", prw);
    assert_eq!(posted(&seen, "/api/chat/open"), vec![json!({"args": {}})]);
    assert!(seen
        .lock()
        .unwrap()
        .tool_reads
        .contains(&"/api/chat?id=ab12cd34".to_string()));
    harness
        .get_by_label("We agreed the void should close the payment check. Make a ticket for it.");
    harness.get_by_label("Changed: type");
    assert!(
        label_shown(&harness, "Chat"),
        "the pane's head says which chat"
    );
}

fn disabled(harness: &Harness<'static, App>, label: &str) -> bool {
    harness.get_by_label(label).accesskit_node().is_disabled()
}

fn say(harness: &mut Harness<'static, App>, words: &str) {
    harness.get_by_label("Message").click();
    harness.run_steps(2);
    harness.get_by_label("Message").type_text(words);
    harness.run_steps(3);
}

#[test]
fn a_send_posts_the_words_once_and_empties_the_box() {
    let (prw, seen) = Watching::new();
    let mut harness = chat_window("chat-send.json", prw);
    assert!(disabled(&harness, "Send"), "nothing to send yet");
    say(&mut harness, "Is it a Task?");
    harness.get_by_label("Send").click();
    harness.run_steps(8);
    assert_eq!(
        posted(&seen, "/api/chat/send"),
        vec![json!({"id": "ab12cd34", "text": "Is it a Task?", "texts": [], "files": []})]
    );
    assert_eq!(
        harness.state().state.chats.current().unwrap().input.text,
        ""
    );
    assert!(disabled(&harness, "Send"));
}

#[test]
fn enter_sends_the_words_once_and_leaves_no_new_line() {
    let (prw, seen) = Watching::new();
    let mut harness = chat_window("chat-enter.json", prw);
    say(&mut harness, "Is it a Task?");
    harness.key_press(egui::Key::Enter);
    harness.run_steps(8);
    assert_eq!(
        posted(&seen, "/api/chat/send"),
        vec![json!({"id": "ab12cd34", "text": "Is it a Task?", "texts": [], "files": []})]
    );
    assert_eq!(
        harness.state().state.chats.current().unwrap().input.text,
        ""
    );
}

#[test]
fn shift_enter_adds_a_line_and_sends_nothing() {
    let (prw, seen) = Watching::new();
    let mut harness = chat_window("chat-shift-enter.json", prw);
    say(&mut harness, "Is it a Task?");
    harness.key_press_modifiers(egui::Modifiers::SHIFT, egui::Key::Enter);
    harness.run_steps(8);
    assert_eq!(
        posted(&seen, "/api/chat/send"),
        Vec::<serde_json::Value>::new()
    );
    assert_eq!(
        harness.state().state.chats.current().unwrap().input.text,
        "Is it a Task?\n"
    );
}

#[test]
fn cmd_enter_does_not_send() {
    let (prw, seen) = Watching::new();
    let mut harness = chat_window("chat-cmd-enter.json", prw);
    say(&mut harness, "Is it a Task?");
    harness.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::Enter);
    harness.run_steps(8);
    assert_eq!(
        posted(&seen, "/api/chat/send"),
        Vec::<serde_json::Value>::new()
    );
}

#[test]
fn enter_in_an_empty_box_sends_nothing() {
    let (prw, seen) = Watching::new();
    let mut harness = chat_window("chat-enter-empty.json", prw);
    harness.get_by_label("Message").click();
    harness.run_steps(2);
    harness.key_press(egui::Key::Enter);
    harness.run_steps(8);
    assert_eq!(
        posted(&seen, "/api/chat/send"),
        Vec::<serde_json::Value>::new()
    );
    assert_eq!(
        harness.state().state.chats.current().unwrap().input.text,
        ""
    );
}

#[test]
fn a_send_prw_refuses_keeps_the_words_and_says_why() {
    let (prw, seen) = Watching::new();
    let prw = prw.tool_post_answers(
        "/api/chat/send",
        vec![Told {
            ok: false,
            body: json!({"ok": false, "message": "Its session could not start."}),
        }],
    );
    let mut harness = chat_window("chat-refused.json", prw);
    say(&mut harness, "Hello");
    harness.get_by_label("Send").click();
    harness.run_steps(8);
    assert_eq!(posted(&seen, "/api/chat/send").len(), 1);
    assert_eq!(
        harness.state().state.chats.current().unwrap().input.text,
        "Hello"
    );
    harness.get_by_label("Its session could not start.");
}

fn typed(harness: &Harness<'static, App>) -> String {
    harness
        .state()
        .state
        .chats
        .current()
        .unwrap()
        .input
        .text
        .clone()
}

fn held_send(name: &str, words: &str) -> (Harness<'static, App>, Arc<Mutex<Seen>>) {
    let (prw, seen) = Watching::new();
    let sent = thread(|body| {
        let messages = body["messages"].as_array_mut().unwrap();
        let mut mine = messages[0].clone();
        mine["n"] = json!(90);
        mine["who"] = json!("you");
        mine["kind"] = json!("say");
        mine["text"] = json!(words);
        messages.push(mine);
    });
    let prw = prw
        .tool_read_answers("/api/chat", vec![thread(|_| {}), thread(|_| {}), sent])
        .holding_tool_posts("/api/chat/send");
    let mut harness = chat_window(name, prw);
    say(&mut harness, words);
    harness.get_by_label("Send").click();
    harness.run_steps(4);
    (harness, seen)
}

#[test]
fn a_held_send_shows_the_message_as_sending_and_empties_the_box() {
    let (mut harness, seen) = held_send("chat-sending.json", "Is it a Task?");
    assert_eq!(typed(&harness), "");
    harness.get_by_label("Is it a Task?");
    harness.get_by_label("Sending\u{2026}");
    let told = Told {
        ok: true,
        body: json!({"ok": true, "messages": [{"n": 90}]}),
    };
    answer_held(&mut harness, &seen, told);
    assert!(!label_shown(&harness, "Sending\u{2026}"));
    harness.get_by_label("Is it a Task?");
}

#[test]
fn a_held_send_that_fails_puts_the_words_back_and_says_why() {
    let (mut harness, seen) = held_send("chat-sending-failed.json", "Hello");
    assert_eq!(typed(&harness), "");
    let told = Told {
        ok: false,
        body: json!({"ok": false, "message": "Its session could not start."}),
    };
    answer_held(&mut harness, &seen, told);
    assert_eq!(typed(&harness), "Hello");
    harness.get_by_label("Its session could not start.");
    assert!(!label_shown(&harness, "Sending\u{2026}"));
}

#[test]
fn undo_asks_prw_to_take_the_change_back_by_its_message() {
    let (prw, seen) = Watching::new();
    let mut harness = chat_window("chat-undo.json", prw);
    harness.get_by_label("Undo").click();
    harness.run_steps(6);
    assert_eq!(
        posted(&seen, "/api/chat/undo"),
        vec![json!({"id": "ab12cd34", "n": 3})]
    );
}

fn undo_of_a_line_of_kind(kind: &str) {
    let (prw, seen) = Watching::new();
    let renamed = thread(|body| {
        for message in body["messages"].as_array_mut().unwrap() {
            if message["kind"] == "changed" {
                message["kind"] = json!(kind);
            }
        }
    });
    let prw = prw.tool_read_answers("/api/chat", vec![renamed]);
    let mut harness = chat_window(&format!("chat-{kind}.json"), prw);
    harness.get_by_label("Undo").click();
    harness.run_steps(6);
    assert_eq!(
        posted(&seen, "/api/chat/undo"),
        vec![json!({"id": "ab12cd34", "n": 3})]
    );
}

#[test]
fn a_switch_line_of_the_chat_has_the_same_undo() {
    undo_of_a_line_of_kind("switched");
}

#[test]
fn an_edited_line_of_the_chat_has_the_same_undo() {
    undo_of_a_line_of_kind("edited");
}

#[test]
fn a_chat_is_read_to_its_end_told_to_prw_once_and_a_message_you_missed_gets_the_new_divider() {
    let (prw, seen) = Watching::new();
    let mut harness = chat_window("chat-seen.json", prw);
    assert_eq!(
        posted(&seen, "/api/chat/seen"),
        vec![json!({"id": "ab12cd34", "n": 4})],
        "its end is in view: told once"
    );
    harness.run_steps(20);
    assert_eq!(
        posted(&seen, "/api/chat/seen").len(),
        1,
        "not again for the same number"
    );
    assert!(
        !label_shown(&harness, "New"),
        "everything was seen when it opened"
    );

    let (prw, _) = Watching::new();
    let missed = thread(|body| body["seen"] = json!(2));
    let prw = prw.tool_read_answers("/api/chat", vec![missed]);
    let harness = chat_window("chat-new.json", prw);
    assert!(
        harness.query_all_by_label("New").count() >= 1,
        "the divider stands before the first message that came since you looked"
    );
}

#[test]
fn a_working_session_shows_its_words_and_time_with_stop_and_end_chat_session_asks_prw_to_end() {
    let (prw, seen) = Watching::new();
    let working = thread(|body| {
        body["busy"] = json!(true);
        body["working"] = json!("Reading the ticket");
        body["nowSince"] = json!("2026-11-23T14:43:01Z");
    });
    let prw = prw.tool_read_answers("/api/chat", vec![working]);
    let mut harness = chat_window("chat-working.json", prw);
    harness.get_by_label("Reading the ticket \u{b7} 2 min 59 s");
    harness.get_by_label("Stop").click();
    harness.run_steps(6);
    assert_eq!(
        posted(&seen, "/api/chat/stop"),
        vec![json!({"id": "ab12cd34"})]
    );
}

fn answer_held(harness: &mut Harness<'static, App>, seen: &Arc<Mutex<Seen>>, told: Told) {
    seen.lock()
        .unwrap()
        .held_tools
        .remove(0)
        .send(told)
        .unwrap();
    common::settle(harness, |harness| {
        let chat = harness.state().state.chats.current().unwrap();
        !chat.is_sending() && !chat.is_acting()
    });
    harness.run_steps(8);
}

#[test]
fn stop_says_stopping_until_the_answer_and_is_sent_once() {
    let (prw, seen) = Watching::new();
    let working = thread(|body| body["busy"] = json!(true));
    let prw = prw
        .tool_read_answers("/api/chat", vec![working])
        .holding_tool_posts("/api/chat/stop");
    let mut harness = chat_window("chat-stopping.json", prw);
    harness.get_by_label("Stop").click();
    harness.run_steps(2);
    assert!(label_shown(&harness, "Stopping\u{2026}"));
    assert!(disabled(&harness, "Stopping\u{2026}"));
    assert!(!label_shown(&harness, "Stop"));
    harness.get_by_label("Stopping\u{2026}").click();
    harness.run_steps(2);
    assert_eq!(posted(&seen, "/api/chat/stop").len(), 1);
    answer_held(&mut harness, &seen, Watching::tool_done("/api/chat/stop"));
    assert!(label_shown(&harness, "Stop"));
    assert!(!disabled(&harness, "Stop"));
}

#[test]
fn a_refused_stop_brings_the_button_back_with_its_reason() {
    let (prw, seen) = Watching::new();
    let working = thread(|body| body["busy"] = json!(true));
    let prw = prw
        .tool_read_answers("/api/chat", vec![working])
        .holding_tool_posts("/api/chat/stop");
    let mut harness = chat_window("chat-stop-refused.json", prw);
    harness.get_by_label("Stop").click();
    harness.run_steps(2);
    assert!(label_shown(&harness, "Stopping\u{2026}"));
    let refused = Told {
        ok: false,
        body: json!({"message": "Its session did not stop."}),
    };
    answer_held(&mut harness, &seen, refused);
    assert!(!disabled(&harness, "Stop"));
    harness.get_by_label("Its session did not stop.");
}

#[test]
fn a_thread_with_no_draft_reads_none_and_shows_no_row() {
    let (prw, seen) = Watching::new();
    let plain = thread(|body| {
        body["messages"]
            .as_array_mut()
            .unwrap()
            .retain(|message| message["kind"] != "draft");
    });
    let prw = prw.tool_read_answers("/api/chat", vec![plain]);
    let mut harness = chat_window("chat-no-draft.json", prw);
    harness.run_steps(40);
    let draft_reads = seen
        .lock()
        .unwrap()
        .tool_reads
        .iter()
        .filter(|path| path.starts_with("/api/newticket/draft"))
        .count();
    assert_eq!(draft_reads, 0, "a chat with no draft has none to read");
    assert!(!label_shown(&harness, "Create it"));
}

#[test]
fn a_status_line_with_a_button_starts_the_session_again() {
    let (prw, seen) = Watching::new();
    let line = |action: &str| {
        thread(|body| {
            body["messages"].as_array_mut().unwrap().push(json!({"n": 5, "at": "2026-11-23T14:45:00Z", "who": "app",
                "kind": "status", "run": false, "settled": false, "buttons": [], "text": "Not sent.", "fields": {"action": action}}));
        })
    };
    let mut harness = chat_window(
        "chat-again.json",
        prw.tool_read_answers("/api/chat", vec![line("start-and-send")]),
    );
    harness.get_by_label("Start the session and send").click();
    harness.run_steps(6);
    assert_eq!(
        posted(&seen, "/api/chat/send"),
        vec![json!({"id": "ab12cd34", "start": true})]
    );

    let (prw, _) = Watching::new();
    let harness = chat_window(
        "chat-again2.json",
        prw.tool_read_answers("/api/chat", vec![line("send-again")]),
    );
    harness.get_by_label("Send again");
}

#[test]
fn a_chat_whose_session_moves_has_its_box_off_with_the_reason() {
    let (prw, _) = Watching::new();
    let moving = thread(|body| body["chat"]["hold"] = json!("moving"));
    let mut harness = chat_window(
        "chat-moving.json",
        prw.tool_read_answers("/api/chat", vec![moving]),
    );
    harness.run_steps(4);
    assert!(disabled(&harness, "Send"));
    assert!(harness
        .state()
        .state
        .chats
        .current()
        .unwrap()
        .record()
        .is_some_and(|chat| chat.off() == "Its session starts in the new repo"));
}

fn choose_attach_text(harness: &mut Harness<'static, App>) {
    harness.query_all_by_label("Attach").last().unwrap().click();
    harness.run_steps(3);
    harness.get_by_label("Text\u{2026}").click();
    harness.run_steps(3);
}

fn write_text(harness: &mut Harness<'static, App>, words: &str) {
    harness.get_by_label("The text").click();
    harness.run_steps(2);
    harness.get_by_label("The text").type_text(words);
    harness.run_steps(3);
}

fn attach_text(harness: &mut Harness<'static, App>) {
    harness.query_all_by_label("Attach").next().unwrap().click();
    harness.run_steps(3);
}

fn written_text(harness: &Harness<'static, App>) -> String {
    harness
        .get_by_label("The text")
        .accesskit_node()
        .value()
        .unwrap_or_default()
}

#[test]
fn a_text_added_by_hand_goes_with_the_message_as_its_own_text() {
    let (prw, seen) = Watching::new();
    let mut harness = chat_window("chat-text.json", prw);
    choose_attach_text(&mut harness);
    write_text(&mut harness, "line one\nline two");
    attach_text(&mut harness);
    harness.get_by_label("Text: untitled");
    assert!(!disabled(&harness, "Send"), "a text alone can be sent");
    harness.get_by_label("Send").click();
    harness.run_steps(8);
    assert_eq!(
        posted(&seen, "/api/chat/send"),
        vec![
            json!({"id": "ab12cd34", "text": "", "texts": [{"name": "", "text": "line one\nline two"}], "files": []})
        ]
    );
}

#[test]
fn attach_text_pressed_again_keeps_the_text_and_puts_the_focus_in_its_box() {
    let (prw, _) = Watching::new();
    let mut harness = chat_window("chat-text-again.json", prw);
    choose_attach_text(&mut harness);
    write_text(&mut harness, "a long log");
    choose_attach_text(&mut harness);
    assert_eq!(written_text(&harness), "a long log");
    assert!(harness.get_by_label("The text").is_focused());
}

#[test]
fn attach_text_opens_an_empty_box_after_attach_and_after_cancel() {
    let (prw, _) = Watching::new();
    let mut harness = chat_window("chat-text-empty.json", prw);
    choose_attach_text(&mut harness);
    write_text(&mut harness, "attached words");
    attach_text(&mut harness);
    choose_attach_text(&mut harness);
    assert_eq!(written_text(&harness), "");
    write_text(&mut harness, "cancelled words");
    harness.query_all_by_label("Cancel").last().unwrap().click();
    harness.run_steps(3);
    assert!(harness.query_by_label("The text").is_none());
    choose_attach_text(&mut harness);
    assert_eq!(written_text(&harness), "");
}

#[test]
fn a_card_of_the_ticket_chat_acts_with_its_button() {
    let (prw, seen) = Watching::new();
    let plan = thread(|body| {
        body["chat"] = json!({"id": "cd34ef56", "spec": "Ticket", "state": "started", "hold": "", "view": "", "borrowed": false,
            "buttons": {"plan": ["Build it"]}, "settles": ["status", "pr-ready"]});
        body["messages"] = json!([{"n": 1, "at": "2026-11-23T14:30:00Z", "who": "session", "kind": "plan", "run": false,
            "settled": false, "buttons": ["Build it"], "text": "1. Drop the old labels", "fields": {"label": "Plan ready \u{b7} 1 criterion", "key": "PRJ-7"}}]);
    });
    let mut harness = window(
        "chat-card.json",
        prw.tool_read_answers("/api/chat", vec![plan]),
    );
    harness.state_mut().close_pane(Pane::List);
    harness.state_mut().close_pane(Pane::Detail);
    harness.state_mut().open_chat(ChatUse::ticket("PRJ-7"));
    harness.run_steps(10);
    assert_eq!(
        posted(&seen, "/api/chat/open"),
        vec![json!({"args": {"key": "PRJ-7"}})]
    );
    harness.get_by_label("Build it").click();
    harness.run_steps(6);
    assert_eq!(
        posted(&seen, "/api/tickets/build"),
        vec![json!({"key": "PRJ-7"})]
    );
}

#[cfg(feature = "plus")]
#[test]
fn every_ticket_has_chat_on_its_row_and_it_says_when_prw_read_new_words() {
    use common::fixed::{Fixed, REVIEWS_WORLD, TICKETS_WORLD, WORLD};
    use prw_window::myprs::MyPrs;

    common::watching::fix_clock();
    let mut prs = serde_json::from_str::<MyPrs>(WORLD).expect("valid my-prs world fixture");
    prs.jira_signed_in = true;
    let fixed = Fixed::new(prs, TICKETS_WORLD, REVIEWS_WORLD);
    let calls = Arc::clone(&fixed.calls);
    let layout = common::watching::fresh("chat-tickets.json");
    let mut harness =
        prw_ui::kit_harness::builder(&prw_ui::theme::SPRING_NIGHT, crate::common::setup)
            .with_size(egui::vec2(1400.0, 900.0))
            .build_eframe(move |_cc| App::new(layout, Box::new(fixed)));
    harness.run_steps(3);
    harness.state_mut().close_pane(Pane::List);
    harness.state_mut().close_pane(Pane::Detail);
    harness.state_mut().focus_pane(Pane::Tickets);
    harness.run_steps(10);
    assert!(
        calls
            .lock()
            .unwrap()
            .iter()
            .any(|call| call.starts_with("GET /api/ticketchat?keys=API-31")),
        "the chats of the listed tickets are read while My tickets shows"
    );
    assert!(
        label_shown(&harness, "Chat about API-40"),
        "a ticket with no new words has a plain Chat"
    );
    harness
        .get_by_label("Chat about API-31, new messages")
        .click();
    harness.run_steps(10);
    assert!(calls
        .lock()
        .unwrap()
        .contains(&"POST /api/chat/open".to_string()));
    assert!(
        harness
            .state()
            .state
            .chats
            .current()
            .unwrap()
            .using
            .as_ref()
            .is_some_and(|using| using.title == "Chat \u{b7} API-31"),
        "the chat opened is the ticket's own"
    );
    assert!(label_shown(&harness, "Chat \u{b7} API-31"));
}

#[test]
fn a_card_that_asks_for_a_ticket_opens_the_new_ticket_chat_or_dismisses_it() {
    let ask = || {
        thread(|body| {
            body["chat"] = json!({"id": "cd34ef56", "spec": "Ticket", "state": "started", "hold": "", "view": "", "borrowed": false,
                "buttons": {}, "settles": ["status"]});
            body["messages"] = json!([{"n": 1, "at": "2026-11-23T14:30:00Z", "who": "session", "kind": "ticket-needed", "run": false,
                "settled": false, "text": "A ticket is needed for the retry flag.", "fields": {"id": "ask1", "key": "PRJ-7"},
                "buttons": ["Open a ticket\u{2026}", "Chat about it", "Not needed"]}]);
        })
    };
    let open = |name: &str, prw: Watching| {
        let mut harness = window(name, prw);
        harness.state_mut().close_pane(Pane::List);
        harness.state_mut().close_pane(Pane::Detail);
        harness.state_mut().open_chat(ChatUse::ticket("PRJ-7"));
        harness.run_steps(10);
        harness
    };
    let new_tickets = |harness: &Harness<'static, App>| {
        harness
            .state()
            .state
            .chats
            .tabs
            .iter()
            .filter(|tab| tab.using == Some(ChatUse::needed("ask1")))
            .count()
    };
    let (prw, seen) = Watching::new();
    let mut harness = open(
        "chat-needed.json",
        prw.tool_read_answers("/api/chat", vec![ask(); 4]),
    );
    harness.get_by_label("Open a ticket\u{2026}").click();
    harness.run_steps(8);
    assert_eq!(
        posted(&seen, "/api/newticket/needed/open"),
        vec![json!({"id": "ask1", "how": "open"})]
    );
    assert_eq!(new_tickets(&harness), 1, "the New ticket chat has a tab");
    assert_eq!(
        harness.state().state.chats.current().unwrap().using,
        Some(ChatUse::needed("ask1")),
        "the New ticket chat is the one shown"
    );
    assert!(harness.state().on_screen(Pane::Chat));
    assert!(!harness.state().on_screen(Pane::Tickets));
    harness.state_mut().state.chats.pick(0);
    harness.run_steps(8);
    harness.get_by_label("Chat about it").click();
    harness.run_steps(8);
    assert_eq!(
        posted(&seen, "/api/newticket/needed/open").len(),
        2,
        "the second press posts too"
    );
    assert_eq!(
        new_tickets(&harness),
        1,
        "a second press opens the same tab"
    );
    assert_eq!(
        harness.state().state.chats.current().unwrap().using,
        Some(ChatUse::needed("ask1"))
    );

    let (prw, seen) = Watching::new();
    let refused = Told {
        ok: false,
        body: json!({"ok": false, "message": "That ask is gone."}),
    };
    let mut harness = open(
        "chat-needed-refused.json",
        prw.tool_read_answers("/api/chat", vec![ask(); 4])
            .tool_post_answers("/api/newticket/needed/open", vec![refused]),
    );
    harness.get_by_label("Open a ticket\u{2026}").click();
    harness.run_steps(8);
    assert_eq!(posted(&seen, "/api/newticket/needed/open").len(), 1);
    assert!(
        label_shown(&harness, "That ask is gone."),
        "the refusal shows under the chat"
    );
    assert_eq!(new_tickets(&harness), 0, "a refusal opens no tab");

    let (prw, seen) = Watching::new();
    let mut harness = open(
        "chat-needed2.json",
        prw.tool_read_answers("/api/chat", vec![ask()]),
    );
    harness.get_by_label("Not needed").click();
    harness.run_steps(8);
    assert_eq!(
        posted(&seen, "/api/newticket/needed/dismiss"),
        vec![json!({"id": "ask1"})]
    );
    assert_eq!(new_tickets(&harness), 0);
    assert!(!harness.state().on_screen(Pane::Tickets));
}

#[test]
fn ticket_needed_actions_refresh_asks_and_ticket_chats_from_chat_and_my_tickets() {
    let ask = || {
        thread(|body| {
            body["chat"] = json!({"id": "cd34ef56", "spec": "Ticket", "state": "started", "hold": "", "view": "", "borrowed": false,
                "buttons": {}, "settles": ["status"]});
            body["messages"] = json!([{"n": 1, "at": "2026-11-23T14:30:00Z", "who": "session", "kind": "ticket-needed", "run": false,
                "settled": false, "text": "A ticket is needed for the retry flag.", "fields": {"id": "ask1", "key": "PRJ-7"},
                "buttons": ["Open a ticket\u{2026}", "Chat about it", "Not needed"]}]);
        })
    };
    let count_reads = |seen: &Arc<Mutex<Seen>>, prefix: &str| {
        seen.lock()
            .unwrap()
            .tool_reads
            .iter()
            .filter(|path| path.starts_with(prefix))
            .count()
    };

    let (prw, seen) = Watching::new();
    let prw = prw.tool_read_answers("/api/chat", vec![ask(); 8]);
    let ctx = egui::Context::default();
    let mut state = prw_window::state::State::new();

    state.tickets.chats.poll(&prw, 1.0, true, "PRJ-7");
    state.tickets.chats.poll(&prw, 1.5, true, "PRJ-7");
    assert_eq!(count_reads(&seen, "/api/ticketchat"), 1);

    state.chats.open(&prw, ChatUse::ticket("PRJ-7"));
    for step in 0..4_u32 {
        state.poll_chat(&ctx, &prw, 2.0 + f64::from(step) * 0.1, true, false);
    }

    let asks_before = count_reads(&seen, "/api/newticket/needed");
    state
        .chats
        .current_mut()
        .unwrap()
        .card(&prw, 1, "Not needed");
    state.poll_chat(&ctx, &prw, 2.5, true, false);
    state.tickets.chats.poll(&prw, 2.5, true, "PRJ-7");
    assert!(
        count_reads(&seen, "/api/newticket/needed") > asks_before,
        "dismissing from a chat tab refreshes tickets.asks"
    );
    assert_eq!(
        count_reads(&seen, "/api/ticketchat"),
        2,
        "dismissing from a chat tab refreshes tickets.chats"
    );
    state.tickets.chats.poll(&prw, 2.6, true, "PRJ-7");
    state.tickets.asks.poll(&prw);

    let asks_before = count_reads(&seen, "/api/newticket/needed");
    state
        .chats
        .current_mut()
        .unwrap()
        .card(&prw, 1, "Open a ticket\u{2026}");
    state.poll_chat(&ctx, &prw, 3.0, true, false);
    state.tickets.chats.poll(&prw, 3.0, true, "PRJ-7");
    assert!(
        count_reads(&seen, "/api/newticket/needed") > asks_before,
        "opening from a chat tab refreshes tickets.asks"
    );
    assert_eq!(
        count_reads(&seen, "/api/ticketchat"),
        3,
        "opening from a chat tab refreshes tickets.chats"
    );
    state.tickets.chats.poll(&prw, 3.1, true, "PRJ-7");

    let chat_reads_before = count_reads(&seen, "/api/chat?id=");
    state
        .tickets
        .asks
        .press(prw_answers::newticket::AskPress::Dismiss {
            id: "ask1".to_string(),
        });
    state.tickets.asks.flush(&prw);
    state.tickets.poll(&prw, 3.5);
    state.poll_chat(&ctx, &prw, 3.5, true, false);
    state.tickets.chats.poll(&prw, 3.5, true, "PRJ-7");
    assert_eq!(
        count_reads(&seen, "/api/ticketchat"),
        4,
        "dismissing from My tickets refreshes tickets.chats"
    );
    assert!(
        count_reads(&seen, "/api/chat?id=") > chat_reads_before,
        "dismissing from My tickets refreshes open chat tabs"
    );
}

#[test]
fn a_session_that_did_not_answer_says_so_and_offers_its_terminal() {
    let (prw, seen) = Watching::new();
    let silent = thread(|body| {
        body["noAnswer"] = json!(true);
        body["terminal"] = json!({"id": "chat-ab12cd34", "name": "The chat's session"});
    });
    let mut harness = chat_window(
        "chat-silent.json",
        prw.tool_read_answers("/api/chat", vec![silent]),
    );
    harness.get_by_label("No answer after 10 minutes. The terminal shows what the session does.");
    harness.get_by_label("Open terminal").click();
    harness.run_steps(8);
    let screens = seen.lock().unwrap().screens.clone();
    assert!(
        !screens.is_empty() && screens.iter().all(|id| id == "chat-ab12cd34"),
        "the Sessions pane asks for the screen of the chat's session: {screens:?}"
    );
    assert!(harness.state().on_screen(Pane::Sessions));
}

#[cfg(feature = "plus")]
#[test]
fn the_ticket_a_session_asked_for_opens_its_chat_in_the_chat_pane() {
    use common::fixed::{Fixed, ASKS_WORLD, NEEDED_WORLD, REVIEWS_WORLD, WORLD};
    use prw_window::myprs::MyPrs;

    common::watching::fix_clock();
    let mut prs = serde_json::from_str::<MyPrs>(WORLD).expect("valid my-prs world fixture");
    prs.jira_signed_in = true;
    let mut fixed = Fixed::new(prs, ASKS_WORLD, REVIEWS_WORLD);
    fixed.needed = Some(NEEDED_WORLD);
    let calls = Arc::clone(&fixed.calls);
    let layout = common::watching::fresh("chat-needed-open.json");
    let mut harness =
        prw_ui::kit_harness::builder(&prw_ui::theme::SPRING_NIGHT, crate::common::setup)
            .with_size(egui::vec2(1400.0, 900.0))
            .build_eframe(move |_cc| App::new(layout, Box::new(fixed)));
    harness.run_steps(3);
    harness.state_mut().close_pane(Pane::List);
    harness.state_mut().close_pane(Pane::Detail);
    harness.state_mut().focus_pane(Pane::Tickets);
    harness.run_steps(10);
    harness.get_by_label("Open a ticket").click();
    harness.run_steps(12);
    assert!(calls
        .lock()
        .unwrap()
        .contains(&"POST /api/newticket/needed/open".to_string()));
    assert!(
        calls
            .lock()
            .unwrap()
            .contains(&"POST /api/chat/open".to_string()),
        "the chat prw opened is shown: {:?}",
        calls.lock().unwrap()
    );
    assert!(harness.state().on_screen(Pane::Chat));
    assert!(label_shown(&harness, "New ticket"));
}

#[test]
fn an_ended_chat_keeps_its_input_under_the_ended_line_and_sends_to_resume() {
    let (prw, seen) = Watching::new();
    let ended = thread(|body| body["chat"]["state"] = json!("ended"));
    let mut harness = chat_window(
        "chat-ended-input.json",
        prw.tool_read_answers("/api/chat", vec![ended]),
    );
    let ended_y = harness.get_by_label("This chat has ended.").rect().max.y;
    let input_y = harness.get_by_label("Message").rect().min.y;
    assert!(
        ended_y <= input_y,
        "the ended line ({ended_y}) stays above the input ({input_y})"
    );
    say(&mut harness, "Keep going");
    harness.get_by_label("Send").click();
    harness.run_steps(8);
    assert_eq!(
        posted(&seen, "/api/chat/send"),
        vec![json!({"id": "ab12cd34", "text": "Keep going", "texts": [], "files": []})]
    );
}

#[cfg(feature = "plus")]
fn check_dock_fits(harness: &Harness<'static, App>) {
    let list_rect = harness.state().pane_rect(Pane::List).expect("list rect");
    let chat_rect = harness.state().pane_rect(Pane::Chat).expect("chat rect");
    assert!(
        list_rect.right() <= chat_rect.left() + 1.0,
        "list ({list_rect:?}) runs under chat dock ({chat_rect:?})"
    );
    let check_node = |label: &str| {
        let node = harness
            .query_all_by_label_contains(label)
            .next()
            .unwrap_or_else(|| panic!("missing chat node containing {label}"));
        let rect = node.rect();
        assert!(
            rect.left() >= chat_rect.left() - 0.5,
            "{label} ({rect:?}) cut on left of chat dock ({chat_rect:?})"
        );
        assert!(
            rect.right() <= chat_rect.right() + 0.5,
            "{label} ({rect:?}) overflows right of chat dock ({chat_rect:?})"
        );
    };
    check_node("Message");
    check_node("Read the thread, SHOP-8600");
    check_node("We agreed the void should close the payment check. Make a ticket for it.");
    check_node("Changed: type");
}

#[cfg(feature = "plus")]
#[test]
fn chat_dock_fits_narrow_window_and_after_drag_with_my_prs_open() {
    let (prw, _) = Watching::new();
    let long = thread(|body| {
        body["busy"] = json!(true);
        body["working"] = json!("Reading a long fixture file and running checks across modules");
        body["nowSince"] = json!("2026-11-23T14:43:01Z");
    });
    let mut harness = window_sized(
        "chat-dock-narrow.json",
        prw.tool_read_answers("/api/chat", vec![long]),
        egui::vec2(640.0, 740.0),
    );
    harness.state_mut().close_pane(Pane::Detail);
    harness.state_mut().open_chat(ChatUse::clean());
    harness.run_steps(10);
    check_dock_fits(&harness);
    let working = harness
        .query_all_by_label_contains("Reading a long fixture file")
        .next()
        .expect("working status line");
    let chat_rect = harness.state().pane_rect(Pane::Chat).expect("chat rect");
    assert!(
        working.rect().left() >= chat_rect.left() - 0.5,
        "working status ({:?}) cut on left of chat dock ({chat_rect:?})",
        working.rect()
    );

    let y = chat_rect.center().y;
    let from = chat_rect.left();
    let to = from + 40.0;
    harness.hover_at(egui::pos2(from, y));
    harness.step();
    harness.drag_at(egui::pos2(from, y));
    harness.step();
    harness.hover_at(egui::pos2(f32::midpoint(from, to), y));
    harness.step();
    harness.hover_at(egui::pos2(to, y));
    harness.step();
    harness.drop_at(egui::pos2(to, y));
    harness.run_steps(8);
    check_dock_fits(&harness);
}

#[test]
fn chat_draws_fewer_rows_than_it_holds() {
    crate::screen::Screen::named("Chat").draws_fewer_rows_than_it_holds();
}

fn long_chat(count: usize) -> Told {
    thread(|body| {
        let first = body["messages"][0].clone();
        let messages = (0..count).map(|at| {
            let mut message = first.clone();
            message["n"] = json!(at + 1);
            message["text"] = json!(format!("Line {at}"));
            message
        });
        body["messages"] = Value::Array(messages.collect());
        body["seen"] = json!(count);
    })
}

#[test]
fn a_long_chat_opens_at_its_last_message_and_follows_a_new_one() {
    let (prw, _) = Watching::new();
    let later = std::iter::repeat_with(|| long_chat(61)).take(40);
    let answers = std::iter::once(long_chat(60)).chain(later).collect();
    let prw = prw.tool_read_answers("/api/chat", answers);
    let mut harness = chat_window("chat-long.json", prw);
    let above_the_box = |harness: &Harness<'static, App>, label: &str| {
        let line = harness.get_by_label(label).rect();
        line.bottom() <= harness.get_by_label("Message").rect().top()
    };
    assert!(
        above_the_box(&harness, "Line 59"),
        "it opens at its last message"
    );
    assert!(
        !label_shown(&harness, "Line 0"),
        "and draws only the messages in view"
    );
    let mut steps = 0;
    while !label_shown(&harness, "Line 60") && steps < 100 {
        harness.step();
        steps += 1;
    }
    harness.run_steps(4);
    assert!(
        above_the_box(&harness, "Line 60"),
        "a new message is followed"
    );
}

fn long_chat_with_draft() -> Told {
    thread(|body| {
        let first = body["messages"][0].clone();
        let draft_template = body["messages"]
            .as_array()
            .unwrap()
            .iter()
            .find(|m| m["kind"] == "draft")
            .unwrap()
            .clone();
        let mut draft_n = 0;
        let messages = (0..60).map(|at| {
            let mut message = if matches!(at, 15 | 35 | 48 | 59) {
                draft_n += 1;
                let mut d = draft_template.clone();
                d["fields"]["version"] = json!(draft_n);
                d["fields"]["label"] =
                    json!(format!("Draft {draft_n} \u{b7} Task \u{b7} \"Check {at}\""));
                d
            } else {
                let mut m = first.clone();
                let text = if at % 3 == 0 {
                    format!(
                        "Line {at}\nSecond line of {at}\nThird line of {at}\nFourth line of {at}"
                    )
                } else {
                    format!("Line {at}")
                };
                m["text"] = json!(text);
                m
            };
            message["n"] = json!(at + 1);
            message
        });
        body["messages"] = Value::Array(messages.collect());
        body["seen"] = json!(60);
    })
}

fn draft_told(ready: bool) -> Told {
    let mut body: Value = serde_json::from_str(CHAT_DRAFT_WORLD).unwrap();
    body["ready"] = json!(ready);
    Told { ok: true, body }
}

fn deliver_draft(harness: &mut Harness<'static, App>) {
    let later = harness.ctx.input(|i| i.time) + 10.0;
    harness.input_mut().time = Some(later);
    harness.run_steps(10);
}

#[test]
fn a_long_chat_with_an_open_draft_opens_at_its_last_message() {
    for width in [480.0_f32, 700.0, 1100.0] {
        let (prw, _) = Watching::new();
        let prw = prw
            .tool_read_answers("/api/chat", vec![long_chat_with_draft(); 20])
            .tool_read_answers(
                "/api/newticket/draft",
                vec![draft_told(false), draft_told(true), draft_told(true)],
            );
        let mut harness = window_sized(
            &format!("chat-long-draft-{width}.json"),
            prw,
            egui::vec2(width, 900.0),
        );
        harness.state_mut().close_pane(Pane::List);
        harness.state_mut().close_pane(Pane::Detail);
        harness.state_mut().open_chat(ChatUse::clean());
        harness.run_steps(10);

        deliver_draft(&mut harness);

        let last = harness
            .get_by_label("Draft 4 \u{b7} Task \u{b7} \"Check 59\"")
            .rect();
        let foot_top = harness.get_by_label("Create in Jira").rect().top();
        assert!(
            last.bottom() <= foot_top + 1.0,
            "width {width}: last message ({last:?}) cut below foot ({foot_top}), cut by {} px",
            last.bottom() - foot_top
        );
    }

    let (prw, _) = Watching::new();
    let prw = prw
        .tool_read_answers("/api/chat", vec![long_chat_with_draft(); 20])
        .tool_read_answers(
            "/api/newticket/draft",
            vec![draft_told(false), draft_told(true), draft_told(true)],
        );
    let mut harness = window_sized(
        "chat-long-draft-scrolled.json",
        prw,
        egui::vec2(700.0, 900.0),
    );
    harness.state_mut().close_pane(Pane::List);
    harness.state_mut().close_pane(Pane::Detail);
    harness.state_mut().open_chat(ChatUse::clean());
    harness.run_steps(10);

    let chat_rect = harness.state().pane_rect(Pane::Chat).expect("chat rect");
    harness.hover_at(chat_rect.center());
    for _ in 0..8 {
        harness.event(egui::Event::MouseWheel {
            unit: egui::MouseWheelUnit::Point,
            delta: egui::vec2(0.0, 120.0),
            phase: egui::TouchPhase::Move,
            modifiers: egui::Modifiers::NONE,
            source: egui::MouseWheelSource::Unknown,
        });
        harness.step();
    }
    harness.run_steps(6);

    let anchor_label = (0..55)
        .map(|at| format!("Line {at}"))
        .find(|label| {
            harness.query_by_label(label.as_str()).is_some_and(|node| {
                let r = node.rect();
                r.top() > chat_rect.top() + 80.0 && r.bottom() < chat_rect.bottom() - 160.0
            })
        })
        .expect("a visible message in the middle after scrolling up");
    let before_top = harness.get_by_label(anchor_label.as_str()).rect().top();

    deliver_draft(&mut harness);

    let after_top = harness.get_by_label(anchor_label.as_str()).rect().top();
    assert!(
        (after_top - before_top).abs() <= 2.0,
        "scrolled-up anchor {anchor_label} moved from {before_top} to {after_top}"
    );
    assert!(
        harness
            .query_by_label("Draft 4 \u{b7} Task \u{b7} \"Check 59\"")
            .is_none(),
        "scrolled-up view did not jump to the end"
    );
}

#[test]
fn slash_exit_and_clear_stop_or_clear_without_sending() {
    let (prw, seen) = Watching::new();
    let mut harness = chat_window("chat-slash-exit.json", prw);

    say(&mut harness, " /exit ");
    harness.get_by_label("Send").click();
    harness.run_steps(8);
    assert_eq!(
        posted(&seen, "/api/chat/stop"),
        vec![json!({"id": "ab12cd34"})]
    );
    assert_eq!(posted(&seen, "/api/chat/send"), [] as [Value; 0]);
    assert_eq!(
        harness.state().state.chats.current().unwrap().input.text,
        ""
    );

    say(&mut harness, " /clear ");
    harness.get_by_label("Send").click();
    harness.run_steps(8);
    assert_eq!(
        posted(&seen, "/api/chat/clear"),
        vec![json!({"id": "ab12cd34"})]
    );
    assert_eq!(posted(&seen, "/api/chat/send"), [] as [Value; 0]);
    assert_eq!(
        harness.state().state.chats.current().unwrap().input.text,
        ""
    );

    say(&mut harness, "/other");
    harness.get_by_label("Send").click();
    harness.run_steps(8);
    assert_eq!(posted(&seen, "/api/chat/send").len(), 1);
    assert_eq!(posted(&seen, "/api/chat/send")[0]["text"], "/other");
}

#[test]
fn clear_button_asks_first_and_only_clears_on_confirm() {
    use prw_window::chattabview::{CLEAR_SUB, CLEAR_TITLE, CLEAR_YES};
    let (prw, seen) = Watching::new();
    let mut harness = chat_window("chat-clear-ask.json", prw);

    harness.get_by_label("Clear this chat").click();
    harness.run_steps(4);
    assert_eq!(posted(&seen, "/api/chat/clear"), [] as [Value; 0]);
    assert!(label_shown(&harness, CLEAR_TITLE));
    assert!(label_shown(&harness, CLEAR_SUB));

    harness.get_by_label("Cancel").click();
    harness.run_steps(4);
    assert_eq!(posted(&seen, "/api/chat/clear"), [] as [Value; 0]);
    assert!(!label_shown(&harness, CLEAR_TITLE));
    assert_eq!(
        harness.state().state.chats.current().unwrap().id.as_deref(),
        Some("ab12cd34")
    );

    harness.get_by_label("Clear this chat").click();
    harness.run_steps(4);
    assert!(label_shown(&harness, CLEAR_TITLE));
    harness.get_by_label(CLEAR_YES).click();
    harness.run_steps(8);
    assert_eq!(
        posted(&seen, "/api/chat/clear"),
        vec![json!({"id": "ab12cd34"})]
    );
}

#[test]
fn live_turn_activity_shows_collapsed_summary_with_stop_and_expands_on_click() {
    let (prw, seen) = Watching::new();
    let working = thread(|body| {
        body["busy"] = json!(true);
        body["working"] = json!("Running git grep \"notify\" crates/");
        body["activity"] = json!({
            "durationSecs": 12,
            "thinking": "Checking runtime callers of the title setting.",
            "commands": [
                {"command": "rg \"title\" crates/", "failed": true},
                {"command": "git grep \"title\" crates/", "failed": false}
            ],
            "files": [
                {"path": "/work/window.rs", "name": "window.rs", "edited": false},
                {"path": "/work/table.rs", "name": "table.rs", "edited": false}
            ]
        });
    });
    let mut harness = chat_window(
        "chat-live-activity.json",
        prw.tool_read_answers("/api/chat", vec![working]),
    );
    let summary = "Thought 12s \u{b7} 2 commands \u{b7} 2 files";
    let fold_rect = harness.get_by_label(summary).rect();
    let stop_rect = harness.get_by_label("Stop").rect();
    assert!(
        stop_rect.left() > fold_rect.right(),
        "Stop ({stop_rect:?}) stays right-aligned beside summary ({fold_rect:?})"
    );
    assert!(label_shown(&harness, "Running git grep \"notify\" crates/"));
    assert!(!label_shown(&harness, "Ran 2 commands"));

    harness.get_by_label(summary).click();
    harness.run_steps(4);
    assert!(label_shown(
        &harness,
        "Thought 12s \u{2014} Checking runtime callers of the title setting."
    ));
    assert!(label_shown(&harness, "Ran 2 commands"));
    assert!(label_shown(&harness, "1 failed"));
    assert!(label_shown(&harness, "rg \"title\" crates/"));
    assert!(label_shown(&harness, "failed"));
    assert!(label_shown(&harness, "Read 2 files:"));
    assert!(label_shown(&harness, "window.rs"));
    assert!(label_shown(&harness, "table.rs"));
    assert!(label_shown(&harness, "Running git grep \"notify\" crates/"));

    harness.get_by_label("Stop").click();
    harness.run_steps(6);
    assert_eq!(
        posted(&seen, "/api/chat/stop"),
        vec![json!({"id": "ab12cd34"})]
    );
}

#[test]
fn completed_reply_shows_done_fold_above_bubble_and_toggles_trace_on_click() {
    let (prw, _) = Watching::new();
    let done = thread(|body| {
        body["busy"] = json!(false);
        body["messages"] = json!([
            {
                "n": 1,
                "at": "2026-12-15T12:03:00Z",
                "who": "you",
                "kind": "say",
                "text": "Check if the Title setting is used."
            },
            {
                "n": 2,
                "at": "2026-12-15T12:04:00Z",
                "who": "session",
                "kind": "say",
                "text": "Remove it. Window title is hardcoded.",
                "fields": {
                    "activity": {
                        "durationSecs": 16,
                        "thinking": "Verified window.rs hardcodes the app name.",
                        "commands": [
                            {"command": "rg \"title\" crates/", "failed": true}
                        ],
                        "files": [
                            {"path": "/work/window.rs", "name": "window.rs", "edited": false}
                        ]
                    }
                }
            }
        ]);
    });
    let mut harness = chat_window(
        "chat-done-activity.json",
        prw.tool_read_answers("/api/chat", vec![done]),
    );
    let summary = "Thought 16s \u{b7} 1 command \u{b7} 1 file";
    let fold_rect = harness.get_by_label(summary).rect();
    let reply_rect = harness
        .get_by_label("Remove it. Window title is hardcoded.")
        .rect();
    assert!(
        fold_rect.bottom() <= reply_rect.top() + 1.0,
        "done fold ({fold_rect:?}) sits above the reply bubble ({reply_rect:?})"
    );
    assert!(!label_shown(&harness, "Stop"));
    assert!(!label_shown(&harness, "Ran 1 command"));

    harness.get_by_label(summary).click();
    harness.run_steps(4);
    assert!(label_shown(
        &harness,
        "Thought 16s \u{2014} Verified window.rs hardcodes the app name."
    ));
    assert!(label_shown(&harness, "Ran 1 command"));
    assert!(label_shown(&harness, "window.rs"));

    harness.get_by_label(summary).click();
    harness.run_steps(4);
    assert!(!label_shown(&harness, "Ran 1 command"));
}

#[test]
fn a_chat_with_no_message_says_so() {
    let (prw, _) = Watching::new();
    let quiet = thread(|body| body["messages"] = json!([]));
    let harness = chat_window(
        "chat-quiet-words.json",
        prw.tool_read_answers("/api/chat", vec![quiet]),
    );
    harness.get_by_label("No messages yet.");
}

fn words_colour(harness: &Harness<'static, App>, words: &str) -> egui::Color32 {
    crate::common::words_ink_in(harness, words, egui::Rect::EVERYTHING)
        .unwrap_or_else(|| panic!("no {words}"))
}

#[test]
fn a_pane_with_no_chat_says_it_as_quietly_as_every_empty_list() {
    let (prw, _) = Watching::new();
    let mut harness = window("chat-none.json", prw);
    harness.state_mut().focus_pane(Pane::Chat);
    harness.run_steps(6);
    let muted = prw_ui::theme::SPRING_NIGHT.muted;
    assert_eq!(words_colour(&harness, "No chat is open."), muted);
}

#[test]
fn the_strip_above_the_box_stands_on_the_chats_own_ground() {
    let (prw, _) = Watching::new();
    let harness = chat_window("chat-strip-ground.json", prw);
    let chip = harness.get_by_label("Stand-up").rect();
    let ground = harness
        .output()
        .shapes
        .iter()
        .filter_map(|clipped| match &clipped.shape {
            egui::Shape::Rect(drawn)
                if drawn.fill.a() == 255
                    && drawn.rect.contains_rect(chip.expand(2.0))
                    && clipped.clip_rect.contains_rect(chip) =>
            {
                Some(drawn.fill)
            }
            _ => None,
        })
        .next_back();
    assert_eq!(ground, Some(prw_ui::theme::SPRING_NIGHT.panel));
}
