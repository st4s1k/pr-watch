use crate::common;

use common::watching::{window, window_sized, Seen, Watching, CHAT_WORLD};
use eframe::egui;
use egui_kittest::kittest::{NodeT, Queryable};
use egui_kittest::Harness;
use prw_window::app::App;
use prw_window::chatstate::ChatUse;
use prw_window::pane::Pane;
use prw_window::prw::Told;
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

fn posted(seen: &Arc<Mutex<Seen>>, path: &str) -> Vec<Value> {
    seen.lock()
        .unwrap()
        .tool_posts
        .iter()
        .filter(|(at, _)| at == path)
        .map(|(_, body)| body.clone())
        .collect()
}

fn shown(harness: &Harness<'static, App>, label: &str) -> bool {
    harness.query_all_by_label(label).next().is_some()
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
    assert!(shown(&harness, "Chat"), "the pane's head says which chat");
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
        !shown(&harness, "New"),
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
    harness.get_by_label("End chat session").click();
    harness.run_steps(8);
    assert_eq!(
        posted(&seen, "/api/chat/close"),
        vec![json!({"id": "ab12cd34"})]
    );
    assert!(
        harness.state().state.chats.current().unwrap().id.is_some(),
        "End chat session closes no tab"
    );
}

#[test]
fn end_chat_session_leaves_the_pane_of_a_ticket_chat_open_to_say_it_ended() {
    let (prw, seen) = Watching::new();
    let mut harness = window("chat-end-ticket.json", prw);
    harness.state_mut().close_pane(Pane::List);
    harness.state_mut().close_pane(Pane::Detail);
    harness.state_mut().open_chat(ChatUse::ticket("SHOP-4664"));
    harness.run_steps(10);
    harness.get_by_label("End chat session").click();
    harness.run_steps(8);
    assert_eq!(
        posted(&seen, "/api/chat/close"),
        vec![json!({"id": "ab12cd34"})]
    );
    assert!(
        harness.state().state.chats.current().unwrap().id.is_some(),
        "End chat session closes no tab"
    );
}

fn answer_held(harness: &mut Harness<'static, App>, seen: &Arc<Mutex<Seen>>, told: Told) {
    seen.lock().unwrap().held_tools[0].send(told).unwrap();
    harness.run_steps(8);
}

#[test]
fn end_chat_session_says_ending_until_the_answer_and_is_sent_once() {
    let (prw, seen) = Watching::new();
    let mut harness = chat_window(
        "chat-ending.json",
        prw.holding_tool_posts("/api/chat/close"),
    );
    harness.get_by_label("End chat session").click();
    harness.run_steps(2);
    assert!(shown(&harness, "Ending\u{2026}"));
    assert!(disabled(&harness, "Ending\u{2026}"));
    assert!(!shown(&harness, "End chat session"));
    harness.get_by_label("Ending\u{2026}").click();
    harness.run_steps(2);
    assert_eq!(posted(&seen, "/api/chat/close").len(), 1);
    answer_held(&mut harness, &seen, Watching::tool_done("/api/chat/close"));
    assert!(harness.state().state.chats.current().unwrap().id.is_some());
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
    assert!(shown(&harness, "Stopping\u{2026}"));
    assert!(disabled(&harness, "Stopping\u{2026}"));
    assert!(!shown(&harness, "Stop"));
    harness.get_by_label("Stopping\u{2026}").click();
    harness.run_steps(2);
    assert_eq!(posted(&seen, "/api/chat/stop").len(), 1);
    answer_held(&mut harness, &seen, Watching::tool_done("/api/chat/stop"));
    assert!(shown(&harness, "Stop"));
    assert!(!disabled(&harness, "Stop"));
}

#[test]
fn a_refused_end_brings_the_button_back_with_its_reason() {
    let (prw, seen) = Watching::new();
    let mut harness = window(
        "chat-end-refused.json",
        prw.holding_tool_posts("/api/chat/close"),
    );
    harness.state_mut().close_pane(Pane::List);
    harness.state_mut().close_pane(Pane::Detail);
    harness.state_mut().open_chat(ChatUse::ticket("SHOP-4664"));
    harness.run_steps(10);
    harness.get_by_label("End chat session").click();
    harness.run_steps(2);
    assert!(shown(&harness, "Ending\u{2026}"));
    let refused = Told {
        ok: false,
        body: json!({"message": "Its session did not end."}),
    };
    answer_held(&mut harness, &seen, refused);
    assert!(!disabled(&harness, "End chat session"));
    harness.get_by_label("Its session did not end.");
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
    assert!(!shown(&harness, "Create it"));
}

#[test]
fn end_chat_session_shows_only_while_the_chats_session_runs() {
    for (state, shows) in [("started", true), ("stopped", false), ("ended", false)] {
        let (prw, _) = Watching::new();
        let told = thread(|body| body["chat"]["state"] = json!(state));
        let prw = prw.tool_read_answers("/api/chat", vec![told]);
        let harness = chat_window(&format!("chat-end-shows-{state}.json"), prw);
        assert_eq!(shown(&harness, "End chat session"), shows, "{state}");
    }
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

#[test]
fn a_text_added_by_hand_goes_with_the_message_as_its_own_text() {
    let (prw, seen) = Watching::new();
    let mut harness = chat_window("chat-text.json", prw);
    harness.get_by_label("Attach").click();
    harness.run_steps(3);
    harness.get_by_label("Text\u{2026}").click();
    harness.run_steps(3);
    harness.get_by_label("The text").click();
    harness.run_steps(2);
    harness
        .get_by_label("The text")
        .type_text("line one\nline two");
    harness.run_steps(3);
    harness.query_all_by_label("Attach").next().unwrap().click();
    harness.run_steps(3);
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
fn a_card_of_the_ticket_chat_acts_with_its_button() {
    let (prw, seen) = Watching::new();
    let plan = thread(|body| {
        body["chat"] = json!({"id": "cd34ef56", "spec": "Ticket", "state": "started", "hold": "", "view": "", "borrowed": false,
            "buttons": {"plan": ["Build it"]}, "settles": ["status", "pr-ready"]});
        body["messages"] = json!([{"n": 1, "at": "2026-11-23T14:30:00Z", "who": "session", "kind": "plan", "run": false,
            "settled": false, "buttons": ["Build it"], "text": "1. Drop old partitions", "fields": {"label": "Plan ready \u{b7} 1 criterion", "key": "PRJ-7"}}]);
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

#[test]
fn every_ticket_has_chat_on_its_row_and_it_says_when_prw_read_new_words() {
    use common::fixed::{Fixed, REVIEWS_WORLD, TICKETS_WORLD, WORLD};
    use prw_window::myprs::MyPrs;
    use prw_window::window::Window;

    common::watching::fix_clock();
    let mut prs = MyPrs::parse(WORLD).expect("valid my-prs world fixture");
    prs.jira_signed_in = true;
    let fixed = Fixed::new(prs, TICKETS_WORLD, REVIEWS_WORLD);
    let calls = Arc::clone(&fixed.calls);
    let layout = common::watching::fresh("chat-tickets.json");
    let mut harness = Harness::builder()
        .with_size(egui::vec2(1400.0, 900.0))
        .with_context_setup(Window::setup)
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
        shown(&harness, "Chat about API-40"),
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
    assert!(shown(&harness, "Chat \u{b7} API-31"));
}

#[test]
fn a_card_that_asks_for_a_ticket_opens_the_ask_or_dismisses_it_and_opening_shows_my_tickets() {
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
    let (prw, seen) = Watching::new();
    let mut harness = open(
        "chat-needed.json",
        prw.tool_read_answers("/api/chat", vec![ask()]),
    );
    harness.get_by_label("Open a ticket\u{2026}").click();
    harness.run_steps(8);
    assert_eq!(
        posted(&seen, "/api/newticket/needed/open"),
        vec![json!({"id": "ask1", "how": "open"})]
    );
    assert!(
        harness.state().on_screen(Pane::Tickets),
        "the ticket the ask opened is in My tickets"
    );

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
    assert!(!harness.state().on_screen(Pane::Tickets));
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
    harness.get_by_label("No answer after 10 minutes.");
    harness.get_by_label("Open terminal").click();
    harness.run_steps(8);
    let screens = seen.lock().unwrap().screens.clone();
    assert!(
        !screens.is_empty() && screens.iter().all(|id| id == "chat-ab12cd34"),
        "the Sessions pane asks for the screen of the chat's session: {screens:?}"
    );
    assert!(harness.state().on_screen(Pane::Sessions));
}

#[test]
fn the_ticket_a_session_asked_for_opens_its_chat_in_the_chat_pane() {
    use common::fixed::{Fixed, ASKS_WORLD, NEEDED_WORLD, REVIEWS_WORLD, WORLD};
    use prw_window::myprs::MyPrs;
    use prw_window::window::Window;

    common::watching::fix_clock();
    let mut prs = MyPrs::parse(WORLD).expect("valid my-prs world fixture");
    prs.jira_signed_in = true;
    let mut fixed = Fixed::new(prs, ASKS_WORLD, REVIEWS_WORLD);
    fixed.needed = Some(NEEDED_WORLD);
    let calls = Arc::clone(&fixed.calls);
    let layout = common::watching::fresh("chat-needed-open.json");
    let mut harness = Harness::builder()
        .with_size(egui::vec2(1400.0, 900.0))
        .with_context_setup(Window::setup)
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
    assert!(shown(&harness, "New ticket"));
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
    check_node("Read the thread, SHOP-4664");
    check_node("We agreed the void should close the payment check. Make a ticket for it.");
    check_node("Changed: type");
}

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
        egui::vec2(640.0, 700.0),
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
