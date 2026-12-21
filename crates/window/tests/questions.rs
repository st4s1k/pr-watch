use crate::common;

use crate::common::Told;
use common::fixed::{Calls, Fixed, ASKS_WORLD, REVIEWS_WORLD, WORLD};
use common::watching::{window, Watching, CHAT_WORLD};
use eframe::egui;
use egui_kittest::kittest::Queryable;
use egui_kittest::Harness;
use prw_ui::tabs::TabMark;
use prw_window::app::App;
use prw_window::chatstate::ChatUse;
use prw_window::myprs::MyPrs;
use prw_window::pane::Pane;
use serde_json::{json, Value};
use std::sync::Arc;

const ASKED: &str =
    "Chat about A booking cancelled after check-in: refund the price, or keep the fee?";

fn asks() -> (Harness<'static, App>, Calls) {
    common::watching::fix_clock();
    let mut prs = serde_json::from_str::<MyPrs>(WORLD).expect("valid my-prs world fixture");
    prs.jira_signed_in = true;
    let fixed = Fixed::new(prs, ASKS_WORLD, REVIEWS_WORLD);
    let calls = Arc::clone(&fixed.calls);
    let layout = common::watching::fresh("questions.json");
    let mut harness =
        prw_ui::kit_harness::builder(&prw_ui::theme::SPRING_NIGHT, crate::common::setup)
            .with_size(egui::vec2(1400.0, 900.0))
            .build_eframe(move |_cc| App::new(layout, Box::new(fixed)));
    harness.run_steps(3);
    harness.state_mut().close_pane(Pane::List);
    harness.state_mut().close_pane(Pane::Detail);
    harness.state_mut().focus_pane(Pane::Tickets);
    harness.run_steps(10);
    (harness, calls)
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
        .filter(|call| *call == "POST /api/chat/open")
        .count()
}

fn picked(harness: &Harness<'static, App>) -> Value {
    harness
        .state()
        .state
        .chats
        .current()
        .and_then(|tab| tab.using.as_ref())
        .map(|using| using.args.clone())
        .unwrap_or_default()
}

fn open_api_301(harness: &mut Harness<'static, App>) {
    harness
        .query_all_by_label("Refund after check-in")
        .next()
        .unwrap()
        .click();
    harness.run_steps(10);
}

#[test]
fn the_press_on_a_question_row_opens_one_tab_with_the_question_as_its_context() {
    let (mut harness, calls) = asks();
    assert!(harness.query_by_label("Questions").is_some());
    press_last(&mut harness, ASKED);
    assert_eq!(
        picked(&harness),
        json!({"key": "API-301", "question": "q1"})
    );
    harness.state_mut().focus_pane(Pane::Tickets);
    harness.run_steps(4);
    press_last(&mut harness, ASKED);
    assert_eq!(opened(&calls), 1, "a second press selects the tab");
    assert_eq!(harness.state().state.chats.tabs.len(), 1);
}

#[test]
fn a_work_sessions_question_pressed_from_its_card_opens_the_tickets_chat() {
    let (mut harness, _) = asks();
    open_api_301(&mut harness);
    press_last(&mut harness, "Chat about API-301");
    assert_eq!(picked(&harness), json!({"key": "API-301"}));
}

#[test]
fn no_answer_box_shows_on_a_card_with_a_question() {
    let (mut harness, _) = asks();
    open_api_301(&mut harness);
    for gone in [
        "Your answer",
        "Send your answer",
        "Their answer",
        "Send to the session",
    ] {
        assert!(harness.query_by_label(gone).is_none(), "{gone}");
    }
}

fn mark_with(waits: bool) -> (TabMark, bool) {
    let mut body: Value = serde_json::from_str(CHAT_WORLD).unwrap();
    body["waits"] = json!(waits);
    body["unread"] = json!(false);
    let reads = (0..100)
        .map(|_| Told {
            ok: true,
            body: body.clone(),
        })
        .collect();
    let (prw, _) = Watching::new();
    let mut harness = window(
        &format!("question-mark-{waits}.json"),
        prw.tool_read_answers("/api/chat", reads),
    );
    harness.state_mut().close_pane(Pane::List);
    harness.state_mut().close_pane(Pane::Detail);
    harness
        .state_mut()
        .open_chat(ChatUse::question("API-301", "q1"));
    harness.run_steps(10);
    let tab = harness.state().state.chats.current().unwrap();
    let held = tab.thread.as_ref().is_some_and(|thread| thread.marks.waits);
    (tab.mark(), held)
}

#[test]
fn a_question_tab_is_amber_while_its_question_is_open_and_not_after() {
    assert_eq!(mark_with(true), (TabMark::Waits, true));
    assert!(
        !mark_with(false).1,
        "the tab no longer holds the question open"
    );
}

const NOTE_AND_BLOCKS_WORLD: &str = r#"{
  "login": true,
  "kept": true,
  "lastRead": "as of 14:41",
  "note": "",
  "stale": false,
  "refused": false,
  "count": 0,
  "waiting": 2,
  "checking": false,
  "startFull": false,
  "versions": { "API-301": "11" },
  "questions": [
    {
      "key": "API-301",
      "id": "q1",
      "kind": "blocks",
      "title": "A booking cancelled after check-in: refund the price, or keep the fee?",
      "role": "Architect",
      "at": "2026-11-23T14:30:00Z",
      "blocks": "AC 3",
      "answer": null
    },
    {
      "key": "API-301",
      "id": "q2",
      "kind": "note",
      "title": "CI skips the nightly smoke test on forks.",
      "role": "Engineer",
      "at": "2026-11-23T14:35:00Z",
      "blocks": "",
      "answer": null
    }
  ],
  "groups": []
}"#;

fn with_tickets(world: &'static str, file: &str) -> (Harness<'static, App>, Calls) {
    common::watching::fix_clock();
    let mut prs = serde_json::from_str::<MyPrs>(WORLD).expect("valid my-prs world fixture");
    prs.jira_signed_in = true;
    let fixed = Fixed::new(prs, world, REVIEWS_WORLD);
    let calls = Arc::clone(&fixed.calls);
    let layout = common::watching::fresh(file);
    let mut harness =
        prw_ui::kit_harness::builder(&prw_ui::theme::SPRING_NIGHT, crate::common::setup)
            .with_size(egui::vec2(1400.0, 900.0))
            .build_eframe(move |_cc| App::new(layout, Box::new(fixed)));
    harness.run_steps(3);
    harness.state_mut().close_pane(Pane::List);
    harness.state_mut().close_pane(Pane::Detail);
    harness.state_mut().focus_pane(Pane::Tickets);
    harness.run_steps(10);
    (harness, calls)
}

#[test]
fn a_note_row_shows_a_close_mark_that_dismisses_it_while_blocks_stays_chat_only() {
    let (mut harness, calls) = with_tickets(NOTE_AND_BLOCKS_WORLD, "questions-note-dismiss.json");
    assert!(
        harness
            .query_by_label(
                "Dismiss A booking cancelled after check-in: refund the price, or keep the fee?"
            )
            .is_none(),
        "Blocks row must not show a close mark"
    );
    let blocks_chat = harness
        .query_all_by_label(ASKED)
        .last()
        .expect("Blocks row Chat button")
        .rect();
    let note_chat = harness
        .query_all_by_label("Chat about CI skips the nightly smoke test on forks.")
        .last()
        .expect("Note row Chat button")
        .rect();
    assert!(
        (blocks_chat.center().x - note_chat.center().x).abs() < 0.5,
        "Chat buttons must align vertically: blocks={}, note={}",
        blocks_chat.center().x,
        note_chat.center().x
    );
    let dismiss = harness
        .query_by_label("Dismiss CI skips the nightly smoke test on forks.")
        .expect("Note row close mark");
    assert!(
        dismiss.rect().left() > note_chat.right(),
        "close mark sits to the right of Chat"
    );
    dismiss.click();
    harness.run_steps(10);
    assert!(
        calls
            .lock()
            .unwrap()
            .iter()
            .any(|call| call == "POST /api/tickets/question-dismiss"),
        "clicking close mark sends POST /api/tickets/question-dismiss"
    );
}

#[test]
fn chat_sits_at_the_far_right_when_no_question_row_is_a_note() {
    let (blocks_only, _) = with_tickets(ASKS_WORLD, "questions-blocks-only.json");
    let (with_note, _) = with_tickets(NOTE_AND_BLOCKS_WORLD, "questions-with-note.json");
    let x_blocks_only = blocks_only
        .query_all_by_label(ASKED)
        .last()
        .expect("Blocks-only Chat button")
        .rect()
        .center()
        .x;
    let x_with_note = with_note
        .query_all_by_label(ASKED)
        .last()
        .expect("Mixed Chat button")
        .rect()
        .center()
        .x;
    assert!(
        x_blocks_only > x_with_note + 10.0,
        "without Notes, Chat sits further right: blocks_only={x_blocks_only}, with_note={x_with_note}"
    );
}

#[test]
fn card_question_does_not_repeat_matching_round_text() {
    let mut world: Value = serde_json::from_str(ASKS_WORLD).unwrap();
    let question_text = "Refund the price, or keep the fee?";
    world["groups"][0]["rows"][0]["card"]["questions"][0]["text"] = json!(question_text);
    world["groups"][0]["rows"][0]["card"]["questions"][0]["round"] = json!([
        {
            "text": question_text,
            "recommended": "Keep the fee",
            "said": ""
        }
    ]);
    let json: &'static str = Box::leak(serde_json::to_string(&world).unwrap().into_boxed_str());
    let (mut harness, _) = with_tickets(json, "questions-dedup.json");
    open_api_301(&mut harness);
    let shown = harness.query_all_by_label(question_text).count();
    assert_eq!(shown, 1, "identical round text should not repeat");
}
