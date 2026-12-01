mod common;

use common::fixed::{Calls, Fixed, REVIEWS_WORLD, STARTED_WORLD, TICKETS_WORLD, WORLD};
use eframe::egui;
use egui_kittest::kittest::Queryable;
use egui_kittest::Harness;
use prw_window::app::App;
use prw_window::myprs::MyPrs;
use prw_window::pane::Pane;
use prw_window::window::Window;
use serde_json::{json, Value};
use std::sync::Arc;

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
