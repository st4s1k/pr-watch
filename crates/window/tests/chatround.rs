use crate::common;

use crate::common::painted::{count, find, frame_around, shapes, starting, within};
use crate::common::Told;
use common::watching::{window, window_sized, Seen, Watching};
use eframe::egui::{self, vec2, Rect};
use egui_kittest::kittest::{NodeT, Queryable};
use egui_kittest::Harness;
use prw_ui::splitrow::SplitRow;
use prw_ui::{theme, widgets};
use prw_window::app::App;
use prw_window::chatstate::ChatUse;
use prw_window::pane::Pane;
use serde_json::{json, Value};
use std::sync::{Arc, Mutex};

const ROUND: &str = include_str!("worlds/chat-round.json");
const SINGLE: &str = include_str!("worlds/chat-round-single.json");
const PARTIAL: &str = include_str!("worlds/chat-round-partial.json");

fn opened(name: &str, body: &str, change: impl FnOnce(&mut Value)) -> Chat {
    let (prw, seen) = Watching::new();
    let mut body: Value = serde_json::from_str(body).unwrap();
    change(&mut body);
    let answers = vec![Told { ok: true, body }];
    let mut harness = window(name, prw.tool_read_answers("/api/chat", answers));
    harness.state_mut().close_pane(Pane::List);
    harness.state_mut().close_pane(Pane::Detail);
    harness.state_mut().open_chat(ChatUse::clean());
    harness.run_steps(10);
    Chat { harness, seen }
}

fn beside_the_list(name: &str, width: f32, body: Value) -> Chat {
    let (prw, seen) = Watching::new();
    let answers = vec![Told { ok: true, body }];
    let prw = prw.tool_read_answers("/api/chat", answers);
    let mut harness = window_sized(name, prw, vec2(width, 900.0));
    harness.state_mut().close_pane(Pane::Detail);
    harness.state_mut().open_chat(ChatUse::clean());
    harness.run_steps(10);
    Chat { harness, seen }
}

struct Chat {
    harness: Harness<'static, App>,
    seen: Arc<Mutex<Seen>>,
}

impl Chat {
    fn press(&mut self, label: &str) {
        self.harness
            .query_all_by_label(label)
            .next()
            .unwrap_or_else(|| panic!("no {label}"))
            .click();
        self.harness.run_steps(6);
    }

    fn shows(&self, label: &str) -> bool {
        self.harness.query_all_by_label(label).next().is_some()
    }

    fn marked(&self) -> Vec<Value> {
        self.seen
            .lock()
            .unwrap()
            .tool_posts
            .iter()
            .filter(|(at, _)| at == "/api/tickets/mark")
            .map(|(_, body)| body["marks"].clone())
            .collect()
    }
}

#[test]
fn accept_recommended_sends_one_accept() {
    let mut chat = opened("chat-round-single.json", SINGLE, |_| {});
    chat.press("Accept recommended");
    assert_eq!(chat.marked(), vec![json!([{"n": 0, "accept": true}])]);
}

#[test]
fn accept_sends_only_its_own_question() {
    let mut chat = opened("chat-round-accept.json", ROUND, |_| {});
    chat.press("Accept");
    assert_eq!(chat.marked(), vec![json!([{"n": 0, "accept": true}])]);
}

#[test]
fn accept_all_sends_every_open_recommended() {
    let mut chat = opened("chat-round-all.json", ROUND, |_| {});
    chat.press("Accept all (2)");
    assert_eq!(
        chat.marked(),
        vec![json!([{"n": 0, "accept": true}, {"n": 1, "accept": true}])]
    );
}

#[test]
fn undo_sends_clear() {
    let mut chat = opened("chat-round-undo.json", PARTIAL, |_| {});
    chat.press("Undo");
    assert_eq!(chat.marked(), vec![json!([{"n": 0, "clear": true}])]);
}

#[test]
fn inline_send_sends_text() {
    let mut chat = opened("chat-round-send.json", PARTIAL, |_| {});
    chat.harness
        .get_by_label("Or type another answer\u{2026}")
        .click();
    chat.harness.run_steps(4);
    chat.harness
        .get_by_label("Or type another answer\u{2026}")
        .type_text("Keep both");
    chat.harness.run_steps(4);
    chat.harness
        .query_all_by_label("Send")
        .last()
        .expect("the inline Send")
        .click();
    chat.harness.run_steps(6);
    assert_eq!(chat.marked(), vec![json!([{"n": 1, "text": "Keep both"}])]);
}

#[test]
fn settled_round_has_no_buttons() {
    let chat = opened("chat-round-settled.json", PARTIAL, |body| {
        let card = &mut body["messages"][0]["fields"]["round"];
        card["open"] = json!(false);
        card["at"] = json!("2026-11-23T12:06:00Z");
    });
    assert!(chat.shows("Answered \u{b7} 1 of 2 accepted"));
    for label in ["Accept", "Undo", "Reply in chat"] {
        assert!(!chat.shows(label), "{label}");
    }
}

#[test]
fn a_round_without_recommended_is_a_plain_bubble() {
    let chat = opened("chat-round-plain.json", SINGLE, |body| {
        body["messages"][0]["fields"]["round"]["items"][0]["recommended"] = json!("");
    });
    assert!(!chat.shows("Reply in chat"));
}

struct PendingMarkPrw {
    marks: Mutex<Vec<String>>,
    presses: Mutex<Vec<String>>,
    held_units: Mutex<Vec<std::sync::mpsc::Sender<Result<String, String>>>>,
    held_chats:
        Mutex<Vec<std::sync::mpsc::Sender<Result<prw_answers::chat::ChatPressOutcome, String>>>>,
}

impl Default for PendingMarkPrw {
    fn default() -> Self {
        Self {
            marks: Mutex::new(Vec::new()),
            presses: Mutex::new(Vec::new()),
            held_units: Mutex::new(Vec::new()),
            held_chats: Mutex::new(Vec::new()),
        }
    }
}

impl prw_window::prw::Prw for PendingMarkPrw {
    fn chat_press(
        &self,
        press: prw_answers::chat::ChatPress,
    ) -> std::sync::mpsc::Receiver<Result<prw_answers::chat::ChatPressOutcome, String>> {
        self.presses.lock().unwrap().push(format!("{press:?}"));
        let (tx, rx) = std::sync::mpsc::channel();
        self.held_chats.lock().unwrap().push(tx);
        rx
    }

    fn ticket_mark(
        &self,
        key: String,
        _marks: Vec<Value>,
    ) -> std::sync::mpsc::Receiver<Result<String, String>> {
        self.marks.lock().unwrap().push(key);
        let (tx, rx) = std::sync::mpsc::channel();
        self.held_units.lock().unwrap().push(tx);
        rx
    }
}

#[test]
fn round_mark_blocks_concurrent_round_and_stop_until_settled() {
    let prw = PendingMarkPrw::default();
    let mut state = prw_window::chatstate::ChatState::opening(&prw, ChatUse::clean());
    state.id = Some("chat-1".into());
    prw.presses.lock().unwrap().clear();

    state.go(
        &prw,
        &prw_window::desk::NoDesk,
        Some(prw_window::chatpane::ChatGo::Round(
            "API-1".into(),
            json!([{"n": 0, "accept": true}]),
        )),
    );
    assert_eq!(prw.marks.lock().unwrap().len(), 1);

    state.go(
        &prw,
        &prw_window::desk::NoDesk,
        Some(prw_window::chatpane::ChatGo::Round(
            "API-1".into(),
            json!([{"n": 1, "accept": true}]),
        )),
    );
    state.go(
        &prw,
        &prw_window::desk::NoDesk,
        Some(prw_window::chatpane::ChatGo::Stop),
    );
    assert_eq!(prw.marks.lock().unwrap().len(), 1);
    assert!(prw.presses.lock().unwrap().is_empty());
}

#[test]
fn a_typed_answer_sent_while_an_undo_waits_is_sent_or_kept() {
    const FIELD: &str = "Or type another answer\u{2026}";
    let (prw, seen) = Watching::new();
    let body: Value = serde_json::from_str(PARTIAL).unwrap();
    let prw = prw
        .holding_tool_posts("/api/tickets/mark")
        .tool_read_answers("/api/chat", vec![Told { ok: true, body }]);
    let mut harness = window("chat-round-held.json", prw);
    harness.state_mut().close_pane(Pane::List);
    harness.state_mut().close_pane(Pane::Detail);
    harness.state_mut().open_chat(ChatUse::clean());
    harness.run_steps(10);
    let mut chat = Chat { harness, seen };
    chat.press("Undo");
    chat.harness.get_by_label(FIELD).click();
    chat.harness.run_steps(4);
    chat.harness.get_by_label(FIELD).type_text("Keep both");
    chat.harness.run_steps(4);
    chat.harness
        .query_all_by_label("Send")
        .last()
        .expect("the inline Send")
        .click();
    chat.harness.run_steps(6);
    let marked = chat.marked();
    let sent = marked.contains(&json!([{"n": 1, "text": "Keep both"}]));
    let kept = chat.harness.get_by_label(FIELD).accesskit_node().value();
    assert!(
        sent || kept.as_deref() == Some("Keep both"),
        "marked {marked:?}, the field holds {kept:?}"
    );
}

#[test]
fn the_recommended_answer_stands_a_space_after_its_label() {
    let chat = opened("round-gap.json", SINGLE, |_| {});
    let label = chat.harness.get_by_label("Recommended:").rect();
    let answer = chat.harness.get_by_label("Start from now.").rect();
    let gap = answer.left() - label.right();
    assert!(gap > prw_ui::theme::ROW_GAP - 1.0, "{gap}");
}

const WIDTHS: [f32; 2] = [800.0, 1100.0];

#[test]
fn an_open_round_shows_its_time_and_that_it_waits_clear_of_its_buttons() {
    for width in WIDTHS {
        for (world, press) in [(SINGLE, "Accept recommended"), (ROUND, "Accept all (2)")] {
            let mut body: Value = serde_json::from_str(world).unwrap();
            body["messages"][0]["at"] = json!("2026-11-23T14:33:00Z");
            let chat = beside_the_list(&format!("round-time-{width}-{press}.json"), width, body);
            let bubble = frame_around(&chat.harness, &starting(&chat.harness, "PRJ-42 asks")).rect;
            let time = within(&chat.harness, "14:33", bubble).rect;
            let waits = within(&chat.harness, "Waits for you", bubble).rect;
            for label in [press, "Reply in chat"] {
                let button = chat.harness.get_by_label(label).rect();
                assert!(
                    !button.intersects(time) && !button.intersects(waits),
                    "{width} {label}: {button:?} {waits:?} {time:?}"
                );
            }
            let edge = bubble.right() - time.right();
            let expected = f32::from(theme::CARD_PAD_X) + theme::KIT_STROKE;
            assert!((edge - expected).abs() < 1.0, "{width} {press}: {edge}");
            assert_eq!(count(&chat.harness, "14:33"), 1);
            assert_eq!(count(&chat.harness, "Waits for you"), 1);
        }
    }
}

#[test]
fn an_answered_round_shows_only_the_time_of_its_answer() {
    let mut body: Value = serde_json::from_str(PARTIAL).unwrap();
    body["messages"][0]["at"] = json!("2026-11-23T14:31:00Z");
    body["messages"][0]["fields"]["round"]["open"] = json!(false);
    body["messages"][0]["fields"]["round"]["at"] = json!("2026-11-23T14:33:00Z");
    let chat = beside_the_list("round-time-answered.json", 1100.0, body);
    let shown = ["14:33", "14:31", "Waits for you"].map(|words| count(&chat.harness, words));
    assert_eq!(shown, [1, 0, 0]);
}

#[test]
fn a_plain_answer_and_a_work_sessions_bubble_share_their_edges() {
    const PLAIN: &str = "The void closes the payment check, and the order keeps its history as it was before the void.";
    const ASKS: &str = "The plan asks which of the two routes should close the payment check of a voided order first.";
    let mut body: Value = serde_json::from_str(SINGLE).unwrap();
    let said = |n: i64, kind: &str, text: &str| {
        json!({"n": n, "at": "2026-11-23T14:33:00Z", "who": "session", "kind": kind,
            "run": false, "settled": false, "buttons": [], "fields": {}, "text": text})
    };
    body["messages"] = json!([said(1, "say", PLAIN), said(2, "ask", ASKS)]);
    for width in WIDTHS {
        let chat = beside_the_list(&format!("bubble-edges-{width}.json"), width, body.clone());
        let [plain, asks] = [PLAIN, ASKS].map(|words| find(&chat.harness, words));
        let [one, other]: [Rect; 2] =
            [&plain, &asks].map(|text| frame_around(&chat.harness, text).rect);
        let off = [
            plain.ink_left - asks.ink_left,
            one.left() - other.left(),
            one.right() - other.right(),
        ];
        assert!(
            off.iter().all(|px| px.abs() <= 0.25),
            "{width}: ink, left and right edge differ by {off:?}"
        );
    }
}

fn answered_row(ui: &mut egui::Ui) {
    let kept = SplitRow::link_w(ui, "Undo", false);
    SplitRow::wrap(kept, theme::KIT_INLINE_WIDTH).show(
        ui,
        |ui| ui.label("1. Accepted"),
        |ui| widgets::link(ui, "Undo", false),
    );
}

fn changed_line(ui: &mut egui::Ui) {
    ui.horizontal_wrapped(|ui| {
        ui.label("1. Accepted");
        widgets::link(ui, "Undo", false);
    });
}

fn plain_line(ui: &mut egui::Ui) {
    ui.horizontal(|ui| {
        ui.label("1. Accepted");
        widgets::link(ui, "Undo", false);
    });
}

fn feet_of_undo_and_its_words(draw: fn(&mut egui::Ui), scale: f32, scrolled: f32) -> (f32, f32) {
    let mut harness =
        prw_ui::kit_harness::builder(&prw_ui::theme::SPRING_NIGHT, crate::common::setup)
            .with_size(egui::vec2(400.0, 80.0))
            .with_pixels_per_point(scale)
            .build_ui(move |ui| {
                ui.add_space(scrolled);
                draw(ui);
            });
    harness.run_steps(3);
    let foot = |words: &str| {
        shapes(&harness.output().shapes)
            .into_iter()
            .find_map(|shape| match shape {
                egui::Shape::Text(text) if text.galley.text() == words => {
                    let row = &text.galley.rows[0];
                    let top = (text.pos.y * scale).round() / scale;
                    Some(top + row.pos.y + row.glyphs[0].pos.y)
                }
                _ => None,
            })
            .expect("the words")
    };
    (foot("Undo"), foot("1. Accepted"))
}

#[test]
fn undo_and_the_words_beside_it_stand_on_one_line_at_every_scroll() {
    for (name, draw) in [
        ("answered", answered_row as fn(&mut egui::Ui)),
        ("changed", changed_line),
        ("plain", plain_line),
    ] {
        for scale in [1.0, 1.5, 2.0] {
            for scrolled in [0.0, 0.25, 0.5, 0.75] {
                let (undo, beside) = feet_of_undo_and_its_words(draw, scale, scrolled);
                assert!(
                    (undo - beside).abs() < 0.01,
                    "{name} {scale} {scrolled}: {undo} against {beside}"
                );
            }
        }
    }
}
