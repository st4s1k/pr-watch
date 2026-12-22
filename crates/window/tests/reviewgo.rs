use crate::common;
use prw_types::AskFor;

use common::watching::{go_world, window, Seen, Watching};
use eframe::egui;
use egui_kittest::{
    kittest::{NodeT, Queryable},
    Harness,
};
use prw_window::app::App;
use prw_window::autoreview::AutoReviewLine;
use prw_window::busyask::{BusyQuestion, BusyWay};
use prw_window::detail::Detail;
use prw_window::mainview::MainView;
use prw_window::myprs::{Card, MyPrs};
use prw_window::pane::Pane;
use prw_window::prw::CardAction;
use prw_window::reviewask::ReviewAsk;
use prw_window::reviewnow::Pressed;
use prw_window::reviews::Reviews;
use prw_window::state::State;
use std::sync::{Arc, Mutex};

const QUEUED_ROW: &str =
    "Keep the customer's basket across sessions, #216, Review queued · starts after web #81";
const RETRY_ROW: &str = "Retry the settle job, #217, Review queued · next in the background";
const HELD_ROW: &str = "Refund on the first of the month, #218, Review queued · waits for a limit";

fn go_window(name: &str, prw: Watching) -> Harness<'static, App> {
    go_window_reading(name, prw, vec![Ok(go_world())])
}

fn go_window_reading(
    name: &str,
    prw: Watching,
    answers: Vec<Result<Reviews, String>>,
) -> Harness<'static, App> {
    let mut harness = window(name, prw.review_answers(answers));
    harness.state_mut().close_pane(Pane::List);
    harness.state_mut().close_pane(Pane::Detail);
    harness.state_mut().focus_pane(Pane::Reviews);
    harness.run_steps(6);
    harness.get_by_label("Open Detail for api#212").click();
    harness.run_steps(4);
    harness
}

fn changed_card(stamp: &str) -> Reviews {
    let mut changed = go_world();
    let card = changed.band.bands[0].rows[0].card.as_mut().unwrap();
    card.stamp = stamp.into();
    changed
}

fn reads(seen: &Arc<Mutex<Seen>>) -> usize {
    seen.lock().unwrap().reviews
}

fn pressed_now(seen: &Arc<Mutex<Seen>>) -> Vec<(String, prw_types::PrNumber)> {
    seen.lock().unwrap().review_now.clone()
}

fn pressed_auto(seen: &Arc<Mutex<Seen>>) -> Vec<bool> {
    seen.lock().unwrap().review_now_auto.clone()
}

fn presses(seen: &Arc<Mutex<Seen>>) -> Vec<CardAction> {
    seen.lock().unwrap().presses.clone()
}

fn link<'a>(harness: &'a Harness<'static, App>, words: &'a str) -> egui_kittest::Node<'a> {
    harness.get_by_role_and_label(egui::Role::Link, words)
}

fn button<'a>(harness: &'a Harness<'static, App>, words: &'a str) -> egui_kittest::Node<'a> {
    harness.get_by_role_and_label(egui::Role::Button, words)
}

fn busy() -> BusyQuestion {
    let way = |title: &str, text: &str| {
        Some(BusyWay {
            title: title.into(),
            text: text.into(),
        })
    };
    BusyQuestion {
        key: "api#212".into(),
        queue: "prs".into(),
        title: "All 2 PR-review workers are busy".into(),
        sub: "Start api #212 now?".into(),
        pause: way(
            "Pause web #81 and start it",
            "web #81 started by itself at 11:02. It keeps its work and goes on next.",
        ),
        add: way(
            "Add another worker and start it",
            "3 reviews at the same time: more of your usage at once.",
        ),
        wait: way("Wait at the front", "It starts when a worker is free."),
        kept: None,
    }
}

fn asking(question: BusyQuestion) -> Pressed {
    Pressed {
        message: "api #212: waits at the front, its queue's workers are busy".into(),
        busy: Some(question),
    }
}

fn busy_press(how: &str, always: bool) -> CardAction {
    CardAction::Busy {
        key: "api#212".into(),
        repo: "api".into(),
        number: prw_types::PrNumber::new(212),
        how: how.into(),
        always,
    }
}

#[test]
fn the_world_has_each_button_on_its_card() {
    let answer = go_world();
    let card = answer
        .card_of("api#212")
        .expect("Review requested has its card");
    assert_eq!(
        card.go.as_ref().map(|go| go.words.as_str()),
        Some("Review now")
    );
    assert_eq!(
        card.quiet.as_ref().map(|quiet| quiet.does.as_str()),
        Some("quiet-move")
    );
    let queued = answer.card_of("api#216").unwrap();
    assert_eq!(
        queued.go.as_ref().map(|go| (go.words.as_str(), go.off)),
        Some(("Queued", true))
    );
    assert_eq!(
        queued.queued.as_ref().map(|line| line.words.as_str()),
        Some("Review queued · starts after web #81")
    );
    assert!(
        answer.card_of("api#201").is_none(),
        "a Quiet row has no card"
    );
}

#[test]
fn review_now_goes_out_once_and_shows_queuing() {
    let (prw, seen) = Watching::new();
    let mut harness = go_window("reviewgo-once.json", prw.holding_review_now());
    link(&harness, "Review now").click();
    harness.run_steps(2);
    harness.get_by_label("Queuing\u{2026}");
    assert!(
        harness.query_by_label("Review now").is_none(),
        "the word answers at once: it says it is queuing"
    );
    harness.run_steps(4);
    assert_eq!(
        pressed_now(&seen),
        [("api".to_string(), prw_types::PrNumber::new(212))],
        "once while it is in flight, on the PR the card is of"
    );

    let before = reads(&seen);
    let answer = Pressed {
        message: "api #212: waits at the front".into(),
        busy: None,
    };
    seen.lock().unwrap().held_now[0].send(Ok(answer)).unwrap();
    harness.run_steps(6);
    assert!(
        harness.query_by_label("Queuing…").is_none(),
        "the answer ends the wait"
    );
    assert!(
        reads(&seen) > before,
        "PR reviews is read again for the card it changed"
    );
}

#[test]
fn a_refusal_stays_on_its_card_until_the_card_changes() {
    let why = "its review runs now";
    let (prw, seen) = Watching::new();
    let prw = prw.review_now_answers(vec![Err(why.to_string())]);
    let answers = vec![
        Ok(go_world()),
        Ok(go_world()),
        Ok(changed_card(
            "me 9f9f9f9 Lena asked you for a review false ",
        )),
        Ok(go_world()),
    ];
    let mut harness = go_window_reading("reviewgo-refused.json", prw, answers);

    link(&harness, "Review now").click();
    harness.run_steps(8);
    harness.get_by_label(why);
    assert!(
        reads(&seen) >= 2,
        "the press read PR reviews again, and the card is as it was"
    );
    harness.run_steps(4);
    harness.get_by_label(why);

    harness
        .get_by_role_and_label(egui::Role::Button, "Refresh PR reviews")
        .click();
    harness.run_steps(8);
    assert!(
        harness.query_by_label(why).is_none(),
        "a push, a pass or a new limit changed the card: the line goes"
    );
    link(&harness, "Review now");

    harness
        .get_by_role_and_label(egui::Role::Button, "Refresh PR reviews")
        .click();
    harness.run_steps(8);
    assert!(
        harness.query_by_label(why).is_none(),
        "the card went back to what it was, but the line was said no more"
    );
}

#[test]
fn a_refusal_is_of_the_card_as_it_is_after_prw_answered() {
    let why = "its review runs now";
    let (prw, _) = Watching::new();
    let prw = prw.review_now_answers(vec![Err(why.to_string())]);
    let pushed = "me 9f9f9f9 Lena asked you for a review false ";
    let answers = vec![
        Ok(go_world()),
        Ok(changed_card(pushed)),
        Ok(changed_card(pushed)),
        Ok(changed_card(
            "me aaaaaaa Lena asked you for a review false ",
        )),
    ];
    let mut harness = go_window_reading("reviewgo-refused-pushed.json", prw, answers);

    link(&harness, "Review now").click();
    harness.run_steps(8);
    harness.get_by_label(why);

    button(&harness, "Refresh PR reviews").click();
    harness.run_steps(8);
    harness.get_by_label(why);

    button(&harness, "Refresh PR reviews").click();
    harness.run_steps(8);
    assert!(
        harness.query_by_label(why).is_none(),
        "a later change of the card still takes the line away"
    );
}

#[test]
fn a_read_that_left_before_the_refusal_is_let_go() {
    let why = "its review runs now";
    let (prw, seen) = Watching::new();
    let prw = prw.review_now_answers(vec![Err(why.to_string())]);
    let mut harness = go_window("reviewgo-refused-late.json", prw);

    seen.lock().unwrap().holding_reviews = true;
    button(&harness, "Refresh PR reviews").click();
    harness.run_steps(4);
    link(&harness, "Review now").click();
    harness.run_steps(8);
    harness.get_by_label(why);

    let (old, fresh) = {
        let mut seen = seen.lock().unwrap();
        assert_eq!(seen.held_reviews.len(), 2, "the refusal read again");
        (seen.held_reviews.remove(0), seen.held_reviews.remove(0))
    };
    let _ = old.send(Ok(go_world()));
    harness.run_steps(4);
    fresh
        .send(Ok(changed_card(
            "me 9f9f9f9 Lena asked you for a review false ",
        )))
        .unwrap();
    harness.run_steps(4);
    harness.get_by_label(why);
}

#[test]
fn a_busy_answer_asks_and_a_pick_sends_review_busy_once() {
    let (prw, seen) = Watching::new();
    let prw = prw.review_now_answers(vec![Ok(asking(busy()))]);
    let mut harness = go_window("reviewgo-busy.json", prw.holding_presses());
    link(&harness, "Review now").click();
    harness.run_steps(8);
    harness.get_by_label("All 2 PR-review workers are busy");
    harness.get_by_label("Start api #212 now?");
    button(&harness, "Add another worker and start it");
    button(&harness, "Wait at the front");
    assert!(
        presses(&seen).is_empty(),
        "nothing is sent before the answer"
    );

    button(&harness, "Pause web #81 and start it").click();
    harness.run_steps(6);
    assert!(
        harness
            .query_by_label("All 2 PR-review workers are busy")
            .is_none(),
        "the answer closes the question"
    );
    assert_eq!(
        presses(&seen),
        [busy_press("pause", false)],
        "the box answers once"
    );
}

#[test]
fn a_busy_pick_says_starting_the_review_before_the_answer() {
    let (prw, seen) = Watching::new();
    let prw = prw.review_now_answers(vec![Ok(asking(busy()))]);
    let mut harness = go_window("reviewgo-busy-pick.json", prw.holding_presses());
    link(&harness, "Review now").click();
    harness.run_steps(8);
    button(&harness, "Add another worker and start it").click();
    harness.run_steps(6);
    harness.get_by_label("Starting the review\u{2026}");
    assert_eq!(seen.lock().unwrap().held.len(), 1, "no answer yet");
}

#[test]
fn a_refused_busy_pick_says_why_in_detail() {
    let (prw, seen) = Watching::new();
    let prw = prw.review_now_answers(vec![Ok(asking(busy()))]);
    let mut harness = go_window("reviewgo-busy-refused.json", prw.holding_presses());
    link(&harness, "Review now").click();
    harness.run_steps(8);
    button(&harness, "Add another worker and start it").click();
    harness.run_steps(6);
    let answer = seen.lock().unwrap().held.remove(0);
    answer.send(Err("no free worker".into())).unwrap();
    harness.run_steps(6);
    let detail = harness.state().pane_rect(Pane::Detail).unwrap();
    assert!(harness
        .query_all_by_label("no free worker")
        .any(|node| detail.contains_rect(node.rect())));
}

#[test]
fn do_this_every_time_keeps_the_answer() {
    let (prw, seen) = Watching::new();
    let prw = prw.review_now_answers(vec![Ok(asking(busy()))]);
    let mut harness = go_window("reviewgo-always.json", prw.holding_presses());
    link(&harness, "Review now").click();
    harness.run_steps(8);
    harness.get_by_label("Do this every time").click();
    harness.run_steps(3);
    button(&harness, "Add another worker and start it").click();
    harness.run_steps(6);
    assert_eq!(presses(&seen), [busy_press("add", true)]);
}

#[test]
fn cancel_and_escape_send_nothing() {
    let (prw, seen) = Watching::new();
    let prw = prw.review_now_answers(vec![Ok(asking(busy()))]);
    let mut harness = go_window("reviewgo-cancel.json", prw.holding_presses());
    link(&harness, "Review now").click();
    harness.run_steps(8);
    harness.get_by_label("Cancel").click();
    harness.run_steps(4);
    assert!(harness
        .query_by_label("All 2 PR-review workers are busy")
        .is_none());
    assert!(
        presses(&seen).is_empty(),
        "Cancel sends nothing: the PR stays at the front"
    );

    link(&harness, "Review now").click();
    harness.run_steps(8);
    harness.get_by_label("All 2 PR-review workers are busy");
    harness.key_press(egui::Key::Escape);
    harness.run_steps(4);
    assert!(harness
        .query_by_label("All 2 PR-review workers are busy")
        .is_none());
    assert!(presses(&seen).is_empty(), "Escape sends nothing");
}

#[test]
fn a_kept_answer_sends_review_busy_without_asking() {
    let (prw, seen) = Watching::new();
    let kept = BusyQuestion {
        kept: Some("add".into()),
        ..busy()
    };
    let prw = prw.review_now_answers(vec![Ok(asking(kept))]);
    let mut harness = go_window("reviewgo-kept.json", prw.holding_presses());
    link(&harness, "Review now").click();
    harness.run_steps(8);
    assert!(
        harness
            .query_by_label("All 2 PR-review workers are busy")
            .is_none(),
        "the answer kept with Do this every time asks nothing"
    );
    assert_eq!(presses(&seen), [busy_press("add", false)]);
}

#[test]
fn go_first_is_the_same_press() {
    let (prw, seen) = Watching::new();
    let mut harness = go_window("reviewgo-first.json", prw);
    harness.get_by_label(RETRY_ROW).click();
    harness.run_steps(4);
    link(&harness, "Go first").click();
    harness.run_steps(6);
    assert_eq!(
        pressed_now(&seen),
        [("api".to_string(), prw_types::PrNumber::new(217))]
    );
}

#[test]
fn queued_is_a_word_that_cannot_be_pressed_and_its_line_says_when() {
    let (prw, seen) = Watching::new();
    let mut harness = go_window("reviewgo-queued.json", prw);
    harness.get_by_label(QUEUED_ROW).click();
    harness.run_steps(4);
    harness.get_by_label("Review queued · starts after web #81");
    link(&harness, "Queued").click();
    harness.run_steps(4);
    assert!(
        pressed_now(&seen).is_empty(),
        "Queued says what is so: it presses nothing"
    );
}

#[test]
fn a_limit_held_pass_can_be_opened_in_your_own_session() {
    let (prw, seen) = Watching::new();
    let mut harness = go_window("reviewgo-held.json", prw.holding_presses());
    harness.get_by_label(HELD_ROW).click();
    harness.run_steps(4);
    harness.get_by_label("Review queued · Waits: week budget · 15:00");
    link(&harness, "Open in my session").click();
    harness.run_steps(2);
    harness.get_by_label("Opening\u{2026}");
    assert!(harness.query_by_label("Open in my session").is_none());
    assert_eq!(
        presses(&seen),
        [CardAction::HeldMine {
            key: "api#218".into()
        }],
        "your session opens once"
    );
    link(&harness, "Copy as prompt");
}

#[test]
fn copy_as_prompt_in_detail_copies_the_held_prompt() {
    let (prw, _) = Watching::new();
    let mut harness = go_window("reviewgo-copy.json", prw);
    harness.get_by_label(HELD_ROW).click();
    harness.run_steps(4);
    let world = go_world();
    let prompt = world
        .card_of("api#218")
        .and_then(|card| card.queued.as_ref()?.held.as_ref())
        .map(|held| held.prompt.clone())
        .expect("the held row has its prompt");
    link(&harness, "Copy as prompt").click();
    harness.step();
    let copied =
        harness.output().platform_output.commands.iter().any(
            |command| matches!(command, egui::OutputCommand::CopyText(text) if *text == prompt),
        );
    assert!(copied, "the prompt is on the clipboard");
}

#[test]
fn a_held_pass_draws_the_words_prw_gives_it() {
    let mut world = go_world();
    let held = world
        .band
        .bands
        .iter_mut()
        .flat_map(|band| &mut band.rows)
        .filter(|row| row.key == "api#218")
        .find_map(|row| row.card.as_mut()?.queued.as_mut()?.held.as_mut())
        .expect("the held row has its line");
    held.copy.words = "Copy the line".into();
    held.mine.words = "Carry on in my session".into();
    let (prw, seen) = Watching::new();
    let mut harness = go_window_reading("reviewgo-held-words.json", prw, vec![Ok(world)]);
    harness.get_by_label(HELD_ROW).click();
    harness.run_steps(4);
    link(&harness, "Copy the line");
    assert!(
        harness.query_by_label("Copy as prompt").is_none(),
        "the window has no words of its own for it"
    );
    assert!(
        harness.query_by_label("Open in my session").is_none(),
        "nor for the other"
    );
    link(&harness, "Carry on in my session").click();
    harness.run_steps(4);
    assert_eq!(
        presses(&seen),
        [CardAction::HeldMine {
            key: "api#218".into()
        }],
        "a word of any name presses the same press"
    );
}

#[test]
fn the_quiet_link_says_moving_at_once() {
    let (prw, _) = Watching::new();
    let mut harness = go_window("reviewgo-quiet-held.json", prw.holding_presses());
    link(&harness, "Move to Not reviewed").click();
    harness.run_steps(2);
    harness.get_by_label("Moving\u{2026}");
    assert!(harness.query_by_label("Move to Not reviewed").is_none());
}

#[test]
fn move_to_not_reviewed_sends_quiet_move() {
    let (prw, seen) = Watching::new();
    let mut harness = go_window("reviewgo-quiet.json", prw);
    let before = reads(&seen);
    link(&harness, "Move to Not reviewed").click();
    harness.run_steps(8);
    assert_eq!(
        presses(&seen),
        [CardAction::Press {
            key: "api#212".into(),
            repo: "api".into(),
            number: prw_types::PrNumber::new(212),
            word: "quiet-move".into(),
            auto: false,
            ask: AskFor::Full,
        }]
    );
    assert!(
        reads(&seen) > before,
        "the finished press reads PR reviews again"
    );
    assert_eq!(
        harness.state().state.reviews.picked(),
        Some("api#212"),
        "a press in Detail keeps the pick"
    );
}

fn switched(on: bool) -> Reviews {
    let mut world = go_world();
    let card = world.band.bands[0].rows[0].card.as_mut().unwrap();
    card.auto_review = Some(AutoReviewLine {
        on,
        words: "From the repo rule".into(),
    });
    card.go.as_mut().unwrap().asks = !on;
    world
}

fn switch_press() -> CardAction {
    CardAction::PrAutoReview {
        key: "api#212".into(),
        repo: "api".into(),
        number: prw_types::PrNumber::new(212),
        on: true,
    }
}

fn asked_window(name: &str, prw: Watching) -> Harness<'static, App> {
    let mut harness = go_window_reading(name, prw, vec![Ok(switched(false))]);
    link(&harness, "Review now").click();
    harness.run_steps(4);
    harness
}

fn answered(harness: &mut Harness<'static, App>, words: &str) {
    button(harness, words).click();
    harness.run_steps(4);
}

fn on_212() -> [(String, prw_types::PrNumber); 1] {
    [("api".to_string(), prw_types::PrNumber::new(212))]
}

#[test]
fn review_now_with_the_switch_off_asks_and_sends_nothing_before_a_click() {
    let (prw, seen) = Watching::new();
    let harness = asked_window("reviewask-asks.json", prw);
    button(&harness, "Review once");
    button(&harness, "Review and turn Auto review on");
    button(&harness, "Cancel");
    assert_eq!(pressed_now(&seen), []);
    assert_eq!(presses(&seen), []);
}

#[test]
fn review_once_sends_review_now_only() {
    let (prw, seen) = Watching::new();
    let mut harness = asked_window("reviewask-once.json", prw);
    answered(&mut harness, "Review once");
    assert_eq!(pressed_now(&seen), on_212());
    assert_eq!(pressed_auto(&seen), [false]);
    assert_eq!(presses(&seen), []);
    assert!(harness.query_by_label("Review once").is_none());
}

#[test]
fn review_and_turn_on_sends_one_review_now_and_no_switch_press() {
    let (prw, seen) = Watching::new();
    let mut harness = asked_window("reviewask-on.json", prw);
    answered(&mut harness, "Review and turn Auto review on");
    assert_eq!(presses(&seen), []);
    assert_eq!(pressed_now(&seen), on_212());
    assert_eq!(pressed_auto(&seen), [true]);
}

#[test]
fn cancel_sends_nothing() {
    let (prw, seen) = Watching::new();
    let mut harness = asked_window("reviewask-cancel.json", prw);
    answered(&mut harness, "Cancel");
    assert_eq!(pressed_now(&seen), []);
    assert_eq!(presses(&seen), []);
    assert!(harness.query_by_label("Review once").is_none());
}

#[test]
fn review_now_with_the_switch_on_sends_at_once() {
    let (prw, seen) = Watching::new();
    let mut harness = go_window_reading("reviewask-none.json", prw, vec![Ok(switched(true))]);
    link(&harness, "Review now").click();
    harness.run_steps(4);
    assert!(harness.query_by_label("Review once").is_none());
    assert_eq!(pressed_now(&seen), on_212());
}

#[test]
fn the_press_of_a_card_says_which_button_it_was() {
    for ask in [AskFor::Full, AskFor::First] {
        let mut world = switched(true);
        let card = world.band.bands[0].rows[0].card.as_mut().unwrap();
        card.go.as_mut().unwrap().ask_for = ask;
        let (prw, seen) = Watching::new();
        let mut harness = go_window_reading("reviewgo-ask.json", prw, vec![Ok(world)]);
        link(&harness, "Review now").click();
        harness.run_steps(4);
        assert_eq!(seen.lock().unwrap().review_now_asks, [ask]);
    }
}

#[test]
fn the_pr_switch_sends_its_press_and_shows_pending() {
    let (prw, seen) = Watching::new();
    let mut harness = go_window_reading(
        "reviewask-switch.json",
        prw.holding_presses(),
        vec![Ok(switched(false))],
    );
    harness
        .get_by_role_and_label(egui::Role::Button, "Auto review")
        .click();
    harness.run_steps(4);
    harness
        .get_by_role_and_label(egui::Role::CheckBox, "Auto review")
        .click();
    harness.run_steps(4);
    assert_eq!(presses(&seen), [switch_press()]);
    let switch = harness.get_by_role_and_label(egui::Role::CheckBox, "Auto review");
    assert!(switch.accesskit_node().is_busy());
}

#[test]
fn my_prs_review_now_asks_the_same_and_sends_which_button_it_was() {
    let card: Card = serde_json::from_value(serde_json::json!({
        "key": "api#221", "repo": "api", "number": 221, "title": "Retry upload on timeout",
        "go": {"do": "review-mine", "words": "Review now", "tip": "", "asks": true, "askFor": "first"},
        "autoReview": {"on": false, "words": "From the repo rule"},
    }))
    .expect("a card");
    let mut state = State::new();
    let mut data = MyPrs::default();
    data.band.count = 1;
    state.selected = Some(card.key.clone());
    data.band.cards.push(card);
    state.my_prs = Some(data);
    let mut harness =
        prw_ui::kit_harness::builder(&prw_ui::theme::SPRING_NIGHT, crate::common::setup)
            .with_size(egui::vec2(800.0, 600.0))
            .build_ui_state(
                |ui, (state, sent): &mut (State, Vec<CardAction>)| {
                    let view = MainView::MyPrs;
                    sent.extend(Detail { state, view }.ui(ui));
                    sent.extend(ReviewAsk::show(ui.ctx(), &mut state.review_ask));
                },
                (state, Vec::new()),
            );
    harness.run();
    harness
        .get_by_role_and_label(egui::Role::Link, "Review now")
        .click();
    harness.run();
    assert_eq!(harness.state().1, [], "nothing before a choice");
    harness
        .get_by_role_and_label(egui::Role::Button, "Review and turn Auto review on")
        .click();
    harness.run();
    let number = prw_types::PrNumber::new(221);
    assert_eq!(
        harness.state().1,
        [CardAction::Press {
            key: "api#221".into(),
            repo: "api".into(),
            number,
            word: "review-mine".into(),
            auto: true,
            ask: AskFor::First,
        },]
    );
}
