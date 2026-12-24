use crate::common;

use crate::common::painted::{shapes, starting};
use crate::common::Told;
use common::*;
use eframe::egui::Shape;
use egui_kittest::{
    kittest::{NodeT, Queryable},
    Harness,
};
use prw_ui::theme;
use prw_window::app::App;
use prw_window::chatstate::ChatUse;
use prw_window::prw::{CardAction, TicketPress};
use prw_window::tickets::{CardQuestion, RoundQuestion, TicketRow, Tickets};
use serde_json::{json, Value};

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

fn has(harness: &Harness<'static, App>, label: &str) -> bool {
    harness.query_all_by_label(label).next().is_some()
}

fn posts(handles: &Handles) -> Vec<(String, Value)> {
    handles.posts.lock().unwrap().clone()
}

fn actions(handles: &Handles) -> Vec<CardAction> {
    handles.actions.lock().unwrap().clone()
}

fn ticket(key: &str, version: i64, press: TicketPress) -> CardAction {
    CardAction::Ticket {
        key: key.into(),
        version: Some(prw_types::StateVersion::new(version)),
        press,
    }
}

#[test]
fn build_it_sends_the_ticket_with_the_version_of_its_plan() {
    let (mut harness, handles) = window("asks-build.json");
    click(&mut harness, "Build it");
    assert_eq!(
        actions(&handles),
        vec![ticket("API-302", 12, TicketPress::Build)]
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
            13,
            TicketPress::Choose {
                id: "toolu_1".into(),
                question: 0,
                choice: 1
            }
        )]
    );
}

fn row<'a>(tickets: &'a mut Tickets, key: &str) -> &'a mut TicketRow {
    tickets.groups[0]
        .rows
        .iter_mut()
        .find(|row| row.key == key)
        .expect("the world has the row")
}

fn asked(name: &str, edit: impl FnOnce(&mut CardQuestion)) -> Harness<'static, App> {
    let mut tickets = world();
    let card = row(&mut tickets, "API-301").card.as_mut().expect("a card");
    edit(&mut card.questions[0]);
    let (mut harness, _, _) = window_answering(name, vec![Ok(tickets)]);
    click(&mut harness, "Refund after check-in");
    harness
}

fn card_chats<'a>(
    harness: &'a Harness<'static, App>,
    key: &str,
    under: &'a str,
) -> Vec<egui_kittest::Node<'a>> {
    let top = first(harness, under).rect().max.y;
    let end = harness
        .query_all_by_label("Plan")
        .map(|node| node.rect().min.y)
        .filter(|y| *y > top)
        .fold(f32::INFINITY, f32::min);
    let name = format!("Chat about {key}");
    harness
        .query_all_by_role(eframe::egui::Role::Button)
        .filter(|node| node.accesskit_node().label().as_deref() == Some(name.as_str()))
        .filter(|node| node.rect().min.y >= top && node.rect().max.y <= end)
        .collect()
}

fn press_card_chat(harness: &mut Harness<'static, App>, key: &str, under: &str) {
    let chats = card_chats(harness, key, under);
    assert_eq!(chats.len(), 1, "the card draws one Chat button");
    chats[0].click();
    drop(chats);
    harness.run_steps(6);
    let tab = harness.state().state.chats.current().expect("a chat");
    let using = tab.using.as_ref().expect("a chat about something");
    assert_eq!(using.title, ChatUse::ticket(key).title);
}

#[test]
fn a_dialog_with_several_choices_draws_the_chat_button() {
    let mut tickets = world();
    let card = row(&mut tickets, "API-303").card.as_mut().expect("a card");
    card.dialog.as_mut().expect("a dialog").multi = true;
    let (mut harness, _, _) = window_answering("asks-multi.json", vec![Ok(tickets)]);
    click(&mut harness, "Pick the target branch");
    let choices = "main \u{b7} release/2.4";
    assert!(has(&harness, choices));
    assert!(harness
        .query_by_label_contains("answer it in its window")
        .is_none());
    press_card_chat(&mut harness, "API-303", choices);
}

#[test]
fn a_round_draws_the_chat_button() {
    let mut harness = asked("asks-round.json", |question| {
        question.round = vec![RoundQuestion {
            text: "Refund the fee too?".into(),
            ..RoundQuestion::default()
        }];
    });
    assert!(!has(&harness, "Answer the round in its session."));
    press_card_chat(&mut harness, "API-301", "Refund the fee too?");
}

#[test]
fn an_answered_question_draws_no_chat_button_on_the_card() {
    let harness = asked("asks-answered.json", |question| {
        question.answer = Some("You said: post it".into());
    });
    assert!(card_chats(&harness, "API-301", "You said: post it").is_empty());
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
    assert!(has(&harness, "Hi Ann,"));
    assert!(has(&harness, "We added the chart values for payments."));
    assert!(has(&harness, "The ticket stays with you."));
    click(&mut harness, "Draft \u{b7} jira-comment-API-301.md");
    click(&mut harness, "Draft \u{b7} jira-comment-API-301.md");
    assert_eq!(drafts(&handles), 1, "opened again, it is not read again");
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
    click(&mut harness, "Hide");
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

fn hairs_between(harness: &Harness<'static, App>, above: &str, below: &str) -> usize {
    let hair = theme::tokens(&harness.ctx).hair;
    let gap = starting(harness, above).rect.bottom()..starting(harness, below).rect.top();
    shapes(&harness.output().shapes)
        .into_iter()
        .filter(|shape| {
            matches!(shape, Shape::LineSegment { points, stroke }
                if stroke.color == hair
                    && (points[0].y - points[1].y).abs() < 0.1
                    && gap.contains(&points[0].y))
        })
        .count()
}

#[test]
fn the_line_that_ends_a_ticket_stands_under_the_ticket_its_session_asked_for() {
    let (harness, _) = needed_window("asks-needed-line.json", NEEDED_WORLD);
    for (ticket, ask, next) in [
        (
            "Refund after check-in",
            "A ticket is needed",
            "Cancel the order state",
        ),
        (
            "Cancel the order state",
            "API-321 created",
            "Pick the target branch",
        ),
    ] {
        let apart = hairs_between(&harness, ticket, ask);
        assert_eq!(apart, 0, "no line between {ticket:?} and {ask:?}");
        let ended = hairs_between(&harness, ask, next);
        assert_eq!(ended, 1, "one line between {ask:?} and {next:?}");
    }
}

const NEEDED_IN_CHAT: &str = include_str!("worlds/needed-chat.json");

#[test]
fn an_ask_in_its_chat_opens_that_chat_and_posts_nothing() {
    let (mut harness, handles) = window("asks-needed-chat.json");
    *handles.needed.lock().unwrap() = NEEDED_IN_CHAT;
    click(&mut harness, "Refresh My tickets");
    harness.run_steps(6);
    assert!(has(
        &harness,
        "New ticket chat started \u{b7} drafting from API-301's ask"
    ));
    click(&mut harness, "Open the chat");
    harness.run_steps(6);
    let sent = posts(&handles);
    assert!(
        sent.iter()
            .all(|(path, _)| !path.starts_with("/api/newticket")),
        "the press posts nothing to the ask: {sent:?}"
    );
    let tab = harness.state().state.chats.current().expect("a chat");
    assert_eq!(tab.using, Some(ChatUse::needed("ef56ab12")));
    assert!(harness.state().on_screen(prw_window::pane::Pane::Chat));
}

#[test]
fn chat_ask_not_needed_dismisses_the_ask() {
    let (mut harness, handles) = needed_window("asks-chat-not-needed.json", NEEDED_IN_CHAT);
    click(&mut harness, "Not needed");
    assert_eq!(
        posts(&handles),
        vec![(
            "/api/newticket/needed/dismiss".to_string(),
            json!({"id": "ef56ab12"})
        )]
    );
}

#[test]
fn needed_card_sits_below_last_subtask() {
    let mut tickets = world();
    row(&mut tickets, "API-301").subtasks = vec![
        TicketRow {
            key: "API-311".into(),
            title: "First subtask".into(),
            status: "Closed".into(),
            ..TicketRow::default()
        },
        TicketRow {
            key: "API-312".into(),
            title: "Last subtask".into(),
            status: "Closed".into(),
            ..TicketRow::default()
        },
    ];
    let (mut harness, _, handles) = window_answering(
        "asks-below-subtask.json",
        vec![Ok(tickets.clone()), Ok(tickets)],
    );
    *handles.needed.lock().unwrap() = NEEDED_WORLD;
    click(&mut harness, "Refresh My tickets");
    harness.run_steps(6);
    click(&mut harness, "Refund after check-in");
    harness.run_steps(6);
    let last_subtask = harness.get_by_label("Last subtask").rect();
    let card = harness
        .get_by_label("Close the payment check when an order is voided")
        .rect();
    assert!(
        card.min.y > last_subtask.max.y,
        "needed card ({card:?}) sits below last subtask ({last_subtask:?})"
    );
}

fn needed_window(name: &str, needed: &'static str) -> (Harness<'static, App>, Handles) {
    let (mut harness, handles) = window(name);
    *handles.needed.lock().unwrap() = needed;
    click(&mut harness, "Refresh My tickets");
    harness.run_steps(6);
    (harness, handles)
}

fn answer(handles: &Handles, ok: bool, body: Value) {
    *handles.told.lock().unwrap() = Told { ok, body };
}

fn new_ticket_chats(harness: &Harness<'static, App>) -> usize {
    let chats = &harness.state().state.chats;
    chats
        .tabs
        .iter()
        .filter(|tab| tab.using == Some(ChatUse::needed("ab12cd34")))
        .count()
}

fn is_enabled(harness: &Harness<'static, App>, label: &str) -> bool {
    !first(harness, label).accesskit_node().is_disabled()
}

#[test]
fn open_a_ticket_on_my_tickets_opens_the_new_ticket_chat() {
    let (mut harness, handles) = needed_window("asks-needed-opens.json", NEEDED_WORLD);
    answer(
        &handles,
        true,
        json!({"ok": true, "chat": {"id": "77aa88bb"}}),
    );
    click(&mut harness, "Open a ticket");
    assert_eq!(new_ticket_chats(&harness), 1);
    let tab = harness.state().state.chats.current().expect("a chat");
    assert_eq!(tab.using, Some(ChatUse::needed("ab12cd34")));

    harness
        .state_mut()
        .focus_pane(prw_window::pane::Pane::Tickets);
    harness.run_steps(6);
    assert!(is_enabled(&harness, "Open a ticket"));
    click(&mut harness, "Open a ticket");
    let opens = posts(&handles)
        .into_iter()
        .filter(|(path, _)| path == "/api/newticket/needed/open")
        .count();
    assert_eq!(opens, 2);
    assert_eq!(new_ticket_chats(&harness), 1);
}

#[test]
fn a_refused_open_shows_under_the_ask_and_opens_no_tab() {
    let (mut harness, handles) = needed_window("asks-needed-refused.json", NEEDED_WORLD);
    answer(
        &handles,
        false,
        json!({"ok": false, "message": "That ask is gone."}),
    );
    click(&mut harness, "Open a ticket");
    assert!(has(&harness, "That ask is gone."));
    assert_eq!(new_ticket_chats(&harness), 0);
    assert!(is_enabled(&harness, "Open a ticket"));
}

#[test]
fn a_failed_read_of_the_asks_says_why() {
    let (harness, _) = needed_window(
        "asks-needed-unread.json",
        r#"{"asks": [{"id": "ab12cd34", "at": "x"}]}"#,
    );
    assert!(harness.query_by_label_contains("invalid type").is_some());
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

#[test]
fn a_needed_ticket_is_indented_as_the_row_it_belongs_to() {
    let (harness, _) = needed_window("asks-needed-indent.json", NEEDED_WORLD);
    let left = |words: &str| {
        let mut found = Vec::new();
        for clipped in &harness.output().shapes {
            text_lefts(&clipped.shape, words, &mut found);
        }
        found.into_iter().fold(f32::INFINITY, f32::min)
    };
    let (row, ask) = (left("API-301 \u{2197}"), left("A ticket is needed"));
    assert!(row.is_finite() && ask.is_finite(), "{row} {ask}");
    assert!(
        (row - ask).abs() <= 1.0,
        "the row is at {row}, the ask at {ask}"
    );
}

fn text_lefts(shape: &eframe::egui::Shape, words: &str, found: &mut Vec<f32>) {
    match shape {
        eframe::egui::Shape::Vec(items) => {
            for item in items {
                text_lefts(item, words, found);
            }
        }
        eframe::egui::Shape::Text(text) if text.galley.text() == words => {
            found.push(text.pos.x);
        }
        _ => {}
    }
}

#[test]
fn subtask_question_chat_button_opens_its_owning_chat_key() {
    let mut harness = asked("asks-subtask-chat-key.json", |q| {
        q.key = "API-11".into();
        q.chat_key = "API-10".into();
    });
    press_card_chat(&mut harness, "API-10", "Refund after check-in");
}

#[test]
fn question_chat_button_falls_back_to_question_key_when_chat_key_empty() {
    let mut harness = asked("asks-subtask-chat-key-empty.json", |q| {
        q.key = "API-11".into();
        q.chat_key.clear();
    });
    press_card_chat(&mut harness, "API-11", "Refund after check-in");
}
