use crate::common;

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
use prw_window::prw::Told;
use prw_window::window::Window;
use serde_json::{json, Value};
use std::sync::Arc;

const ASKED: &str =
    "Chat about A booking cancelled after check-in: refund the price, or keep the fee?";

fn asks() -> (Harness<'static, App>, Calls) {
    common::watching::fix_clock();
    let mut prs = MyPrs::parse(WORLD).expect("valid my-prs world fixture");
    prs.jira_signed_in = true;
    let fixed = Fixed::new(prs, ASKS_WORLD, REVIEWS_WORLD);
    let calls = Arc::clone(&fixed.calls);
    let layout = common::watching::fresh("questions.json");
    let mut harness = Harness::builder()
        .with_size(egui::vec2(1400.0, 900.0))
        .with_context_setup(Window::setup)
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
    assert!(harness.query_by_label("Questions 1").is_some());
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
