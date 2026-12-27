use crate::common;
use common::{label_shown, tabs};

use crate::common::Told;
use common::plus::plus;
use common::watching::{posted, window, Seen, Watching, CHAT_WORLD};
use egui_kittest::kittest::{NodeT, Queryable};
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
    assert!(label_shown(&harness, OLD), "its thread is back");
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
    assert!(label_shown(&harness, OLD));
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
    assert!(!label_shown(&harness, OLD), "no old bubble");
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
    assert!(label_shown(&harness, "Hide SHOP-8600"));
    assert!(!label_shown(&harness, "Hide Chat \u{b7} SHOP-8600"));
    assert!(
        label_shown(&harness, "Close Chat \u{b7} SHOP-8600"),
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

fn chat_window(name: &str, width: f32) -> (Harness<'static, App>, std::path::PathBuf) {
    let (prw, _) = Watching::new();
    common::watching::fix_clock();
    let layout = common::watching::fresh(name);
    let path = layout.clone();
    let mut harness = prw_ui::kit_harness::builder(&prw_ui::theme::SPRING_NIGHT, common::setup)
        .with_size(eframe::egui::vec2(width, 700.0))
        .with_render_cursor(false)
        .build_eframe(move |_cc| App::new(layout, Box::new(prw)));
    harness.run_steps(4);
    harness.state_mut().close_pane(Pane::List);
    harness.state_mut().close_pane(Pane::Detail);
    harness.state_mut().frame.sizes.right = 520.0;
    harness.state_mut().focus_pane(Pane::Chat);
    harness.run_steps(4);
    (harness, path)
}

#[test]
fn switching_chat_tabs_between_top_left_and_right_renders_vertical_rail() {
    use prw_window::framelayout::ChatTabSide;

    let (mut harness, _) = chat_window("chat-vert-switch.json", 1100.0);
    opened(&mut harness, ChatUse::ticket("API-11"));
    opened(&mut harness, ChatUse::ticket("WEB-42"));
    assert_eq!(harness.state().frame.chat_tabs, ChatTabSide::Top);

    harness.get_by_label("Chat tabs").click();
    harness.run_steps(3);
    harness.get_by_label("Top");
    harness.get_by_label("Left").click();
    harness.run_steps(4);
    assert_eq!(harness.state().frame.chat_tabs, ChatTabSide::Left);

    let api_tab = harness.get_by_label("API-11").rect();
    let web_tab = harness.get_by_label("WEB-42").rect();
    let msg = harness.get_by_label("Message").rect();
    assert!(
        api_tab.right() <= msg.left(),
        "left rail sits left of thread"
    );
    assert!(
        (api_tab.left() - web_tab.left()).abs() <= 1.0,
        "aligned rows"
    );
    assert!(
        web_tab.top() >= api_tab.bottom() - 1.0,
        "stacked vertically"
    );
    let add_btn = harness.get_by_label("New chat").rect();
    assert!(
        add_btn.top() >= web_tab.bottom() - 1.0,
        "new chat under tabs"
    );

    harness.get_by_label("Chat tabs").click();
    harness.run_steps(3);
    let left_item = harness.get_by_label("Left");
    assert_eq!(
        left_item.accesskit_node().toggled(),
        Some(eframe::egui::accesskit::Toggled::True)
    );
    harness.get_by_label("Right").click();
    harness.run_steps(4);
    assert_eq!(harness.state().frame.chat_tabs, ChatTabSide::Right);

    let api_tab = harness.get_by_label("API-11").rect();
    let msg = harness.get_by_label("Message").rect();
    assert!(
        api_tab.left() >= msg.right(),
        "right rail sits right of thread"
    );

    harness.get_by_label("Chat tabs").click();
    harness.run_steps(3);
    harness.get_by_label("Top").click();
    harness.run_steps(4);
    assert_eq!(harness.state().frame.chat_tabs, ChatTabSide::Top);
    let api_tab = harness.get_by_label("API-11").rect();
    let web_tab = harness.get_by_label("WEB-42").rect();
    assert!(
        (api_tab.top() - web_tab.top()).abs() <= 1.0,
        "top strip is horizontal"
    );
}

#[test]
fn clicking_tab_switches_and_close_hides_in_vertical_left_and_right() {
    use prw_window::framelayout::ChatTabSide;

    for side in [ChatTabSide::Left, ChatTabSide::Right] {
        let (mut harness, _) = chat_window(&format!("chat-vert-act-{side:?}.json"), 1100.0);
        harness.state_mut().frame.chat_tabs = side;
        opened(&mut harness, ChatUse::ticket("API-11"));
        opened(&mut harness, ChatUse::ticket("WEB-42"));
        assert_eq!(harness.state().state.chats.picked, 1);

        harness.get_by_label("API-11").click();
        harness.run_steps(4);
        assert_eq!(harness.state().state.chats.picked, 0);

        harness.get_by_label("Hide API-11").click();
        harness.run_steps(4);
        assert_eq!(tabs(&harness), 1);
    }
}

#[test]
fn old_layout_defaults_chat_tabs_and_width_and_resize_clamps_and_persists() {
    use prw_window::framelayout::{ChatTabSide, FrameLayout};
    use prw_window::layout::{Layout, LayoutStore};

    struct Stored(Arc<Mutex<Option<String>>>);
    impl LayoutStore for Stored {
        fn read(&self) -> Option<String> {
            self.0.lock().unwrap().clone()
        }
        fn write(&self, json: String) {
            *self.0.lock().unwrap() = Some(json);
        }
    }

    let old = serde_json::json!({
        "version": 4,
        "view": "MyPrs",
        "left_top": {"tools": [], "open": null},
        "right_top": {"tools": ["Chat"], "open": "Chat"},
        "left_bottom": {"tools": [], "open": null},
        "right_bottom": {"tools": [], "open": null}
    })
    .to_string();
    let buf = Arc::new(Mutex::new(Some(old)));
    let (mut layout, mut frame, folds) = Layout::open(Box::new(Stored(Arc::clone(&buf))));
    assert_eq!(frame.chat_tabs, ChatTabSide::Top);
    assert_eq!(frame.chat_tab_width, 156.0);

    assert_eq!(ChatTabSide::clamp_width(50.0), 120.0);
    assert_eq!(ChatTabSide::clamp_width(400.0), 260.0);
    assert_eq!(ChatTabSide::fit_width(260.0, 380.0), 180.0);

    frame.chat_tabs = ChatTabSide::Left;
    frame.chat_tab_width = 210.0;
    layout.keep(&frame, &folds);
    let saved = buf.lock().unwrap().clone().unwrap();
    let (_, reloaded, _) = Layout::open(Box::new(Stored(Arc::new(Mutex::new(Some(saved))))));
    assert_eq!(reloaded.chat_tabs, ChatTabSide::Left);
    assert_eq!(reloaded.chat_tab_width, 210.0);
    let _ = FrameLayout::default();

    let (mut harness, path) = chat_window("chat-vert-resize.json", 1100.0);
    harness.state_mut().frame.chat_tabs = ChatTabSide::Left;
    opened(&mut harness, ChatUse::ticket("API-11"));
    opened(&mut harness, ChatUse::ticket("WEB-42"));
    let before = harness.state().frame.chat_tab_width;
    let chat_rect = harness.state().pane_rect(Pane::Chat).unwrap();
    let grip_x = chat_rect.left() + before;
    let grip_y = harness.get_by_label("API-11").rect().center().y;
    let start = eframe::egui::pos2(grip_x, grip_y);
    let end = eframe::egui::pos2(grip_x + 50.0, grip_y);
    harness
        .input_mut()
        .events
        .push(eframe::egui::Event::PointerMoved(start));
    harness.step();
    harness
        .input_mut()
        .events
        .push(eframe::egui::Event::PointerButton {
            pos: start,
            button: eframe::egui::PointerButton::Primary,
            pressed: true,
            modifiers: eframe::egui::Modifiers::NONE,
        });
    harness.step();
    harness
        .input_mut()
        .events
        .push(eframe::egui::Event::PointerMoved(end));
    harness.step();
    harness
        .input_mut()
        .events
        .push(eframe::egui::Event::PointerButton {
            pos: end,
            button: eframe::egui::PointerButton::Primary,
            pressed: false,
            modifiers: eframe::egui::Modifiers::NONE,
        });
    harness.run_steps(4);
    assert!(
        harness.state().frame.chat_tab_width > before + 10.0,
        "dragging grip widens rail: before={before}, after={}",
        harness.state().frame.chat_tab_width
    );
    let saved = std::fs::read_to_string(&path).unwrap();
    let saved_json: Value = serde_json::from_str(&saved).unwrap();
    assert_eq!(saved_json["chat_tabs"], "Left");
    assert_eq!(
        saved_json["chat_tab_width"].as_f64().unwrap(),
        f64::from(harness.state().frame.chat_tab_width)
    );
}

#[test]
fn narrow_chat_pane_falls_back_to_top_and_restores_vertical_on_widen() {
    use prw_window::framelayout::ChatTabSide;

    let (mut harness, _) = chat_window("chat-vert-narrow.json", 1100.0);
    harness.state_mut().frame.chat_tabs = ChatTabSide::Left;
    opened(&mut harness, ChatUse::ticket("API-11"));
    opened(&mut harness, ChatUse::ticket("WEB-42"));
    assert!(
        harness.get_by_label("API-11").rect().right()
            <= harness.get_by_label("Message").rect().left()
    );

    harness.state_mut().frame.sizes.right = 320.0;
    harness.run_steps(4);
    assert_eq!(harness.state().frame.chat_tabs, ChatTabSide::Left);
    let api_tab = harness.get_by_label("API-11").rect();
    let msg = harness.get_by_label("Message").rect();
    assert!(
        api_tab.bottom() <= msg.top(),
        "falls back to top strip when < 360 px"
    );

    harness.state_mut().frame.sizes.right = 520.0;
    harness.run_steps(4);
    assert_eq!(harness.state().frame.chat_tabs, ChatTabSide::Left);
    assert!(
        harness.get_by_label("API-11").rect().right()
            <= harness.get_by_label("Message").rect().left(),
        "restores vertical rail when widened"
    );
}

#[test]
fn single_chat_hides_vertical_rail_and_switcher_shows_footer() {
    use prw_window::framelayout::ChatTabSide;

    let (mut harness, _) = chat_window("chat-vert-single.json", 700.0);
    harness.state_mut().frame.chat_tabs = ChatTabSide::Left;
    opened(&mut harness, ChatUse::ticket("API-11"));
    assert!(harness.query_by_label("Hide API-11").is_none());

    harness.get_by_label("Chat tabs").click();
    harness.run_steps(3);
    harness.get_by_label("Shows when 2+ chats are open.");
}

#[test]
fn settings_general_chat_tabs_dropdown_updates_layout_and_is_searchable() {
    use prw_window::framelayout::ChatTabSide;
    use prw_window::settings::Section;

    let (mut harness, path) = chat_window("chat-vert-settings.json", 1000.0);
    harness.state_mut().state.settings.section = Section::General;
    harness.state_mut().focus_pane(Pane::Settings);
    harness.run_steps(6);

    harness.get_by_label("Search settings").click();
    harness.run_steps(2);
    harness
        .get_by_label("Search settings")
        .type_text("chat tabs vertical left right top");
    harness.run_steps(4);
    harness
        .get_by_role_and_label(eframe::egui::Role::ComboBox, "Chat tabs")
        .click();
    harness.run_steps(3);
    harness.get_by_label("Right").click();
    harness.run_steps(4);

    assert_eq!(harness.state().frame.chat_tabs, ChatTabSide::Right);
    let saved: Value = serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
    assert_eq!(saved["chat_tabs"], "Right");
}

#[test]
fn switching_chat_tabs_keeps_scroll_position_separate() {
    let long_thread = |id: &str, prefix: &str| {
        let mut body: Value = serde_json::from_str(CHAT_WORLD).unwrap();
        body["chat"]["id"] = json!(id);
        let messages: Vec<Value> = (1..=30)
            .map(|n| {
                json!({
                    "n": n,
                    "at": "2026-11-23T14:40:00Z",
                    "who": if n % 2 == 0 { "session" } else { "you" },
                    "kind": "say",
                    "run": false,
                    "settled": false,
                    "buttons": [],
                    "fields": {},
                    "text": format!("{prefix} message {n}")
                })
            })
            .collect();
        body["messages"] = json!(messages);
        Told { ok: true, body }
    };
    let opened_as = |id: &str| Told {
        ok: true,
        body: json!({"ok": true, "chat": {"id": id, "state": "stopped"}}),
    };
    let (prw, _) = Watching::new();
    let prw = prw
        .tool_post_answers(
            "/api/chat/open",
            vec![opened_as("ab12cd34"), opened_as("ef56ab78")],
        )
        .tool_read_answers(
            "/api/chat",
            vec![
                long_thread("ab12cd34", "Tab A"),
                long_thread("ef56ab78", "Tab B"),
                long_thread("ab12cd34", "Tab A"),
            ],
        );
    let mut harness = dock(prw);
    harness.set_size(eframe::egui::vec2(1000.0, 480.0));
    opened(&mut harness, ChatUse::ticket("API-11"));
    assert!(
        harness.state().state.chats.tabs[0].scroll.at_end,
        "Tab A starts at the bottom"
    );

    let thread_point = harness.get_by_label("Tab A message 30").rect().center();
    common::wheel(&mut harness, thread_point, 400.0);
    assert!(
        !harness.state().state.chats.tabs[0].scroll.at_end,
        "Tab A moved away from bottom after scrolling up"
    );

    opened(&mut harness, ChatUse::ticket("WEB-42"));
    assert!(
        harness.state().state.chats.tabs[1].scroll.at_end,
        "Tab B must not inherit Tab A scroll offset"
    );

    harness.state_mut().state.chats.pick(0);
    harness.run_steps(4);
    assert!(
        !harness.state().state.chats.tabs[0].scroll.at_end,
        "Tab A keeps its own scrolled position when switching back"
    );
}
