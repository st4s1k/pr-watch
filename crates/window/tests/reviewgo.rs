// The buttons that start a review on a PR reviews card, in the new window: Review now (Queuing…, Queued, or Go first while
// the PR waits for a worker), the line of a PR that was put in line, why a press did not start it, the question when every
// worker is busy, and Move to Quiet and Back to Your turn. `prw` words every one of them; these tests are of what the window
// does with its words: one press goes out once, a refusal stays on its card until the card changes, a question is asked once
// and its answer is sent once, and each finished press reads PR reviews again. Drawn headless by egui_kittest.
mod common;

use common::watching::{go_world, window, Seen, Watching};
use eframe::egui;
use egui_kittest::{kittest::Queryable, Harness};
use prw_window::app::App;
use prw_window::busyask::{BusyQuestion, BusyWay};
use prw_window::pane::Pane;
use prw_window::prw::CardAction;
use prw_window::reviewnow::Pressed;
use prw_window::reviews::Reviews;
use std::sync::{Arc, Mutex};

const QUEUED_ROW: &str =
    "Keep the customer's basket across sessions, #216, Review queued · starts after web #81";
const RETRY_ROW: &str = "Retry the settle job, #217, Review queued · next in the background";
const HELD_ROW: &str = "Refund on the first of the month, #218, Review queued · waits for a limit";

/// The window with PR reviews shown over the world of the buttons, with all the room the panes beside it leave.
fn go_window(name: &str, prw: Watching) -> Harness<'static, App> {
    go_window_reading(name, prw, vec![Ok(go_world())])
}

/// The same window, with the answers PR reviews gets for its reads, one each; the last one stands after that.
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
    harness
}

/// The world of the buttons with the card of Your turn changed, as a push or a pass changes it.
fn changed_card(stamp: &str) -> Reviews {
    let mut changed = go_world();
    let card = changed.band.bands[0].rows[0].card.as_mut().unwrap();
    card.stamp = stamp.into();
    changed
}

fn reads(seen: &Arc<Mutex<Seen>>) -> usize {
    seen.lock().unwrap().reviews
}

fn pressed_now(seen: &Arc<Mutex<Seen>>) -> Vec<(String, u32)> {
    seen.lock().unwrap().review_now.clone()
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

/// What `prw` says when every worker of the queue is busy: the three answers to the question, none of them kept yet.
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
        number: 212,
        how: how.into(),
        always,
    }
}

#[test]
fn the_world_has_each_button_on_its_card() {
    let answer = go_world();
    let card = answer.card_of("api#212").expect("Your turn has its card");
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
    harness.run_steps(4);
    link(&harness, "Queuing…");
    assert!(
        harness.query_by_label("Review now").is_none(),
        "the word answers at once: it says it is queuing"
    );
    harness.run_steps(4);
    assert_eq!(
        pressed_now(&seen),
        [("api".to_string(), 212)],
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
    // the window's last answer is older than the press: a push changed the card in between, and the first read after the
    // refusal is the first to show it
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

    // a read is on its way, with the card as the window knew it ...
    seen.lock().unwrap().holding_reviews = true;
    button(&harness, "Refresh PR reviews").click();
    harness.run_steps(4);
    link(&harness, "Review now").click();
    harness.run_steps(8);
    harness.get_by_label(why);

    // ... and the read that `prw` answered the refusal before is let go: only the read after it says what the card is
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
    assert_eq!(pressed_now(&seen), [("api".to_string(), 217)]);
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
    harness.run_steps(4);
    link(&harness, "Open in my session").click();
    harness.run_steps(4);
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
fn a_held_pass_draws_the_words_prw_gives_it() {
    let mut world = go_world();
    let held = world
        .band
        .bands
        .iter_mut()
        .flat_map(|band| &mut band.rows)
        .filter(|row| row.key == "api#218")
        .filter_map(|row| row.card.as_mut()?.queued.as_mut()?.held.as_mut())
        .next()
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
fn move_to_quiet_and_back_send_their_press_and_read_again() {
    let (prw, seen) = Watching::new();
    let mut harness = go_window("reviewgo-quiet.json", prw);
    let before = reads(&seen);
    link(&harness, "Move to Quiet").click();
    harness.run_steps(8);
    assert_eq!(
        presses(&seen),
        [CardAction::Press {
            key: "api#212".into(),
            repo: "api".into(),
            number: 212,
            word: "quiet-move".into(),
        }]
    );
    assert!(
        reads(&seen) > before,
        "the finished press reads PR reviews again"
    );

    link(&harness, "Back to Your turn").click();
    harness.run_steps(8);
    assert_eq!(
        presses(&seen)[1],
        CardAction::Press {
            key: "api#201".into(),
            repo: "api".into(),
            number: 201,
            word: "quiet-back".into(),
        },
        "Back to Your turn is the press of its own row"
    );
    assert!(
        !harness.state().state.reviews.is_open("api#201"),
        "the press on the row is no click on it"
    );
}
