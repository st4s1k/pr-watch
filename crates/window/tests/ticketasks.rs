mod common;

use common::*;
use egui_kittest::{
    kittest::{NodeT, Queryable},
    Harness,
};
use prw_window::app::App;
use prw_window::linkfield::MISSING;
use prw_window::prw::{CardAction, TicketPress, Told};
use prw_window::tickets::Tickets;
use serde_json::{json, Value};

const OTHERS: &str = "A booking cancelled after check-in: refund the price, or keep the fee?";

fn world() -> Tickets {
    Tickets::parse(ASKS_WORLD).expect("a valid asks world")
}

fn window(name: &str) -> (Harness<'static, App>, Handles) {
    let (harness, _, handles) = window_answering(name, vec![Ok(world())]);
    (harness, handles)
}

fn click(harness: &mut Harness<'static, App>, label: &str) {
    first(harness, label).scroll_to_me();
    harness.run_steps(3);
    first(harness, label).click();
    harness.run_steps(6);
}

fn type_into(harness: &mut Harness<'static, App>, label: &str, words: &str) {
    click(harness, label);
    harness.get_by_label(label).type_text(words);
    harness.run_steps(3);
}

fn has(harness: &Harness<'static, App>, label: &str) -> bool {
    harness.query_all_by_label(label).next().is_some()
}

fn posts(handles: &Handles) -> Vec<(String, Value)> {
    handles.posts.lock().unwrap().clone()
}

fn actions(handles: &Handles) -> Vec<CardAction> {
    handles.actions.lock().unwrap().clone()
}

fn ticket(key: &str, version: &str, press: TicketPress) -> CardAction {
    CardAction::Ticket {
        key: key.into(),
        version: version.into(),
        press,
    }
}

#[test]
fn build_it_sends_the_ticket_with_the_version_of_its_plan() {
    let (mut harness, handles) = window("asks-build.json");
    click(&mut harness, "Build it");
    assert_eq!(
        actions(&handles),
        vec![ticket("API-302", "1.2", TicketPress::Build)]
    );
}

#[test]
fn build_it_says_building_until_the_answer() {
    let (mut harness, handles) = window("asks-building.json");
    *handles.answer.lock().unwrap() = None;
    click(&mut harness, "Build it");
    assert!(has(&harness, "Building\u{2026}"));
    assert!(harness
        .query_by_role_and_label(eframe::egui::Role::Button, "Build it")
        .is_none());
    assert_eq!(actions(&handles).len(), 1);
}

#[test]
fn a_choice_says_sending_in_its_place_until_the_answer() {
    let (mut harness, handles) = window("asks-choosing.json");
    *handles.answer.lock().unwrap() = None;
    click(&mut harness, "Pick the target branch");
    click(&mut harness, "release/2.4");
    assert!(has(&harness, "Sending\u{2026}"));
    assert!(harness
        .query_by_role_and_label(eframe::egui::Role::Link, "release/2.4")
        .is_none());
    assert_eq!(actions(&handles).len(), 1);
}

#[test]
fn a_choice_of_the_dialog_sends_the_dialog_the_question_and_the_choice() {
    let (mut harness, handles) = window("asks-choose.json");
    click(&mut harness, "Pick the target branch");
    assert!(has(&harness, "Which branch should the PR target?"));
    click(&mut harness, "release/2.4");
    assert_eq!(
        actions(&handles),
        vec![ticket(
            "API-303",
            "1.3",
            TicketPress::Choose {
                id: "toolu_1".into(),
                question: 0,
                choice: 1
            }
        )]
    );
}

#[test]
fn your_answer_says_it_is_sending_until_prw_answers_and_a_refusal_brings_the_box_back_with_its_words(
) {
    let (mut harness, handles) = window("asks-answer.json");
    *handles.answer.lock().unwrap() = None;
    click(&mut harness, "Refund after check-in");
    type_into(&mut harness, "Your answer", "Both, Voided and Cancelled");
    click(&mut harness, "Send your answer");
    assert_eq!(
        actions(&handles),
        vec![ticket(
            "API-301",
            "1.1",
            TicketPress::Answer {
                text: "Both, Voided and Cancelled".into()
            }
        )]
    );
    assert!(
        has(
            &harness,
            "Your answer: Both, Voided and Cancelled \u{b7} sending\u{2026}"
        ),
        "its words stand in the box's place"
    );
    assert!(!has(&harness, "Send your answer"));

    handles.answer_first_held(Err(
        "Its session did not get your answer: the session is gone".into(),
    ));
    harness.run_steps(6);
    assert!(has(&harness, "Send your answer"), "the box is back");
    assert!(has(
        &harness,
        "Its session did not get your answer: the session is gone"
    ));
    assert_eq!(
        harness.get_by_label("Your answer").accesskit_node().value(),
        Some("Both, Voided and Cancelled".to_string()),
        "with what was written"
    );
}

#[test]
fn a_draft_is_read_when_its_fold_opens_and_once() {
    let (mut harness, handles) = window("asks-draft.json");
    click(&mut harness, "Refund after check-in");
    let drafts = |handles: &Handles| {
        handles
            .tool_reads
            .lock()
            .unwrap()
            .iter()
            .filter(|read| read.starts_with("/api/tickets/draft"))
            .count()
    };
    assert_eq!(drafts(&handles), 0, "a fold that is closed reads nothing");
    click(&mut harness, "Draft \u{b7} jira-comment-API-301.md");
    harness.run_steps(4);
    assert_eq!(drafts(&handles), 1);
    assert!(has(
        &harness,
        "Hi Nicu,\n\nWe added the chart values for payments.\n\nThe ticket stays with you."
    ));
    click(&mut harness, "Draft \u{b7} jira-comment-API-301.md");
    click(&mut harness, "Draft \u{b7} jira-comment-API-301.md");
    assert_eq!(drafts(&handles), 1, "opened again, it is not read again");
}

#[test]
fn a_question_for_others_needs_its_link_before_it_is_sent() {
    let (mut harness, handles) = window("asks-others-link.json");
    click(&mut harness, OTHERS);
    type_into(&mut harness, "Their answer", "Both, per ADR-012");
    click(&mut harness, "Send to the session");
    assert!(posts(&handles).is_empty(), "nothing is sent without a link");
    assert!(has(&harness, MISSING));
}

#[test]
fn a_question_for_others_sends_its_words_and_its_link() {
    let (mut harness, handles) = window("asks-others-send.json");
    click(&mut harness, OTHERS);
    type_into(&mut harness, "Their answer", "Both, per ADR-012");
    type_into(
        &mut harness,
        "Link to where it was decided",
        "https://example.org/thread/1",
    );
    click(&mut harness, "Send to the session");
    assert_eq!(
        posts(&handles),
        vec![(
            "/api/tickets/question".to_string(),
            json!({"key": "API-301", "id": "q1", "text": "Both, per ADR-012", "link": "https://example.org/thread/1"})
        )]
    );
}

#[test]
fn a_refused_question_says_why_and_keeps_what_was_written() {
    let (mut harness, handles) = window("asks-others-refused.json");
    *handles.told.lock().unwrap() = Told {
        ok: false,
        body: json!({"ok": false, "message": "No session of PR Watch's took your answer: no process of it runs"}),
    };
    click(&mut harness, OTHERS);
    type_into(&mut harness, "Their answer", "Both, per ADR-012");
    type_into(
        &mut harness,
        "Link to where it was decided",
        "https://example.org/thread/1",
    );
    click(&mut harness, "Send to the session");
    harness.run_steps(4);
    assert!(has(
        &harness,
        "No session of PR Watch's took your answer: no process of it runs"
    ));
    assert_eq!(
        harness
            .get_by_label("Their answer")
            .accesskit_node()
            .value(),
        Some("Both, per ADR-012".to_string())
    );
}

#[test]
fn a_decision_is_kept_on_the_ticket_with_its_link() {
    let (mut harness, handles) = window("asks-decision.json");
    click(&mut harness, "Expand ticket");
    click(&mut harness, "Add a decision");
    type_into(
        &mut harness,
        "Decision",
        "A refund never exceeds the amount captured.",
    );
    type_into(
        &mut harness,
        "Link to where it was decided",
        "https://example.org/thread/2",
    );
    click(&mut harness, "Decide");
    assert_eq!(
        posts(&handles),
        vec![(
            "/api/tickets/decision".to_string(),
            json!({"key": "API-301", "text": "A refund never exceeds the amount captured.", "link": "https://example.org/thread/2"})
        )]
    );
    assert!(
        has(&harness, "Kept on API-301: its PRs' reviews read it."),
        "the box closes and says where it was kept"
    );
}

#[test]
fn a_ticket_that_is_needed_stands_under_its_story_and_each_press_names_its_ask() {
    let (mut harness, handles) = window("asks-needed.json");
    *handles.needed.lock().unwrap() = NEEDED_WORLD;
    click(&mut harness, "Refresh My tickets");
    harness.run_steps(6);
    assert!(has(
        &harness,
        "Close the payment check when an order is voided"
    ));
    let story = harness.get_by_label("Refund after check-in").rect();
    let ask = harness
        .get_by_label("Close the payment check when an order is voided")
        .rect();
    assert!(ask.min.y > story.max.y, "under the row of its story");

    click(&mut harness, "Open a ticket");
    click(&mut harness, "Chat about it");
    click(&mut harness, "Not needed");
    click(&mut harness, "hide");
    let sent: Vec<(String, Value)> = posts(&handles);
    assert_eq!(
        sent,
        vec![
            (
                "/api/newticket/needed/open".to_string(),
                json!({"id": "ab12cd34", "how": "open"})
            ),
            (
                "/api/newticket/needed/open".to_string(),
                json!({"id": "ab12cd34", "how": "chat"})
            ),
            (
                "/api/newticket/needed/dismiss".to_string(),
                json!({"id": "ab12cd34"})
            ),
            (
                "/api/newticket/needed/dismiss".to_string(),
                json!({"id": "cd34ef56"})
            ),
        ]
    );
}

#[test]
fn a_press_that_went_reads_the_list_and_the_asks_again() {
    let (mut harness, handles) = window("asks-again.json");
    *handles.needed.lock().unwrap() = NEEDED_WORLD;
    click(&mut harness, "Refresh My tickets");
    click(&mut harness, "Not needed");
    harness.run_steps(6);
    let reads = handles.tool_reads.lock().unwrap().clone();
    let needed = reads
        .iter()
        .filter(|read| read.as_str() == "/api/newticket/needed")
        .count();
    assert!(
        needed >= 3,
        "read with the first list, with the refresh and after the press: {reads:?}"
    );
}

fn first<'a>(harness: &'a Harness<'static, App>, label: &'a str) -> egui_kittest::Node<'a> {
    harness
        .query_all_by_label(label)
        .next()
        .unwrap_or_else(|| panic!("no control labelled {label}"))
}
