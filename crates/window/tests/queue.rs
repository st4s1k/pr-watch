use crate::common;
use common::pane_shown;

use common::watching::{fix_clock, queue_world, window, with_row_in, Seen, Watching};
use eframe::egui::Role;
use egui_kittest::{
    kittest::{NodeT, Queryable},
    Harness,
};
use prw_answers::queue::{Cost, QueueOutcome, Raise};
use prw_ui::theme;
use prw_window::app::App;
use prw_window::pane::Pane;
use prw_window::prw::CardAction;
use prw_window::queue::{QueueMark, QueueOpens, QueueState, Way};
use prw_window::queuepress::QueuePress;
use std::sync::{Arc, Mutex};

fn queue_window(name: &str, prw: Watching) -> Harness<'static, App> {
    let mut harness = window(name, prw);
    harness.state_mut().close_pane(Pane::List);
    harness.state_mut().close_pane(Pane::Detail);
    harness.state_mut().focus_pane(Pane::Queue);
    harness.run_steps(6);
    harness
}

fn reads(seen: &Arc<Mutex<Seen>>) -> usize {
    seen.lock().unwrap().queue
}

fn pressed(seen: &Arc<Mutex<Seen>>) -> Vec<CardAction> {
    seen.lock().unwrap().presses.clone()
}

fn nth_link<'a>(
    harness: &'a Harness<'static, App>,
    words: &'a str,
    nth: usize,
) -> egui_kittest::Node<'a> {
    let mut found: Vec<_> = harness
        .get_all_by_role_and_label(Role::Link, words)
        .collect();
    found.sort_by(|a, b| a.rect().min.y.total_cmp(&b.rect().min.y));
    found.swap_remove(nth)
}

const RUNNING: &str =
    "Keep the cart across sign-in, web #77 · 120 lines, Reviewing now · step 3 of 6 · since 14:15, Next: review again, after this pass";
const PAUSED: &str =
    "Use the live price, web #75 · 310 lines, paused at 14:20 · goes on next, in its own session";
const WAITS: &str = "Drop the cache, web #78 · 45 lines, waits for its author until 15:10";
const HELD: &str = "Bump the client, web #79 · 800 lines, Waits: week budget · Tue 23:30";
const YOURS: &str = "Fix the export, api #5 · 40 lines, new push · private";

fn press(word: &str, number: u64) -> CardAction {
    CardAction::Press {
        key: format!("web#{number}"),
        repo: "web".into(),
        number: prw_types::PrNumber::new(number),
        word: word.into(),
        auto: false,
        ask: prw_types::AskFor::Full,
    }
}

#[test]
fn the_world_parses_into_two_queues_with_their_rows_marks_and_presses() {
    let answer = queue_world();
    let names: Vec<&str> = answer
        .queues
        .iter()
        .map(|queue| queue.name.as_str())
        .collect();
    assert_eq!(names, ["prs", "mine"]);
    let theirs = &answer.queues[0];
    assert_eq!(theirs.workers.words, "workers · 1 busy");
    let marks: Vec<QueueMark> = theirs.rows.iter().map(|row| row.mark).collect();
    assert_eq!(
        marks,
        [
            QueueMark::Running,
            QueueMark::Paused,
            QueueMark::Place,
            QueueMark::Place
        ]
    );
    let words = |at: usize| -> Vec<&str> {
        theirs.rows[at]
            .presses
            .iter()
            .map(|press| press.words.as_str())
            .collect()
    };
    assert_eq!(words(0), ["Pause", "Stop"]);
    assert_eq!(words(1), ["Resume", "Stop"]);
    assert!(theirs.rows[0].presses[1].ask.is_some(), "Stop asks first");
    assert_eq!(
        theirs.rows[3].held.as_ref().map(|held| held.key.as_str()),
        Some("web#79")
    );
    assert_eq!(answer.queues[1].rows[0].opens, Some(QueueOpens::Mine));
    assert_eq!(answer.notes.len(), 2);
}

#[test]
fn every_row_of_both_queues_draws_with_its_title_workers_and_notes() {
    let (prw, _) = Watching::new();
    let harness = queue_window("queue-rows.json", prw);
    harness.get_by_role_and_label(Role::Label, "PR reviews");
    harness.get_by_label("workers · 1 busy");
    harness.get_by_role_and_label(Role::Label, "My PRs");
    harness.get_by_label("worker · 0 busy");
    for row in [RUNNING, PAUSED, WAITS, HELD, YOURS] {
        harness.get_by_label(row);
    }
    harness.get_by_label("Manual: Check now starts the next one");
    harness.get_by_label("4 of 10 passes today");
}

#[test]
fn a_long_queue_title_truncates_and_keeps_the_stepper_inside_the_pane() {
    let long_title = "PR reviews with a very long custom queue heading that must truncate cleanly before the workers stepper controls at every width";
    for width in [1600.0_f32, 520.0_f32] {
        let mut answer = queue_world();
        answer.queues[0].title = long_title.into();
        let (prw, _) = Watching::new();
        let prw = prw.queue_answers(vec![Ok(answer)]);
        let mut harness = common::watching::window_sized(
            &format!("queue-long-{width}.json"),
            prw,
            eframe::egui::vec2(width, 700.0),
        );
        harness.state_mut().close_pane(Pane::List);
        harness.state_mut().close_pane(Pane::Detail);
        harness.state_mut().focus_pane(Pane::Queue);
        harness.run_steps(6);
        let more_name = format!("{long_title}: one more worker");
        let less_name = format!("{long_title}: one worker less");
        let more = harness.get_by_label(&more_name).rect();
        let less = harness.get_by_label(&less_name).rect();
        let title = harness
            .get_by_role_and_label(Role::Label, long_title)
            .rect();
        assert!(
            more.max.x <= width,
            "at {width}: stepper right {} exceeds pane width {width}",
            more.max.x
        );
        assert!(
            title.max.x <= less.min.x + 1.0,
            "at {width}: title right {} overlaps stepper left {}",
            title.max.x,
            less.min.x
        );
    }
}

#[test]
fn the_workers_read_minus_number_plus_words_and_both_queues_line_up() {
    let mut answer = queue_world();
    answer.queues[0].workers.n = 2;
    let words: Vec<String> = answer
        .queues
        .iter()
        .map(|queue| queue.workers.words.clone())
        .collect();
    let (prw, _) = Watching::new();
    let harness = queue_window("queue-steps.json", prw.queue_answers(vec![Ok(answer)]));
    let left = |name: &str| harness.get_by_label(name).rect().left();
    let less = "PR reviews: one worker less";
    let more = "PR reviews: one more worker";
    let count = harness
        .query_all_by_label("2")
        .map(|node| node.rect().left())
        .find(|at| *at > left(less) && *at < left(more));
    assert!(count.is_some(), "the number stands between - and +");
    assert!(left(more) < left(&words[0]));
    assert_ne!(words[0], words[1]);
    let apart = (left(more) - left("My PRs: one more worker")).abs();
    assert!(apart < theme::KIT_STROKE, "the steppers are {apart} apart");
    let apart = (left(&words[0]) - left(&words[1])).abs();
    assert!(apart < theme::KIT_STROKE, "the words are {apart} apart");
}

#[test]
fn a_queue_row_with_no_room_for_its_repo_and_size_says_them_on_hover() {
    let shown = |width: f32, repo: &str| {
        let mut answer = queue_world();
        let row = answer.queues[0].rows.last_mut().unwrap();
        row.what = format!("{repo} #78 \u{b7} 45 lines");
        let (what, label) = (row.what.clone(), row.label());
        let (prw, _) = Watching::new();
        let mut harness = common::watching::window_sized(
            "queue-what.json",
            prw.queue_answers(vec![Ok(answer)]),
            eframe::egui::vec2(width, 700.0),
        );
        harness.state_mut().close_pane(Pane::List);
        harness.state_mut().close_pane(Pane::Detail);
        harness.state_mut().focus_pane(Pane::Queue);
        harness.run_steps(6);
        let at = harness.get_by_label(&label).rect();
        harness.hover_at(at.left_center() + eframe::egui::vec2(theme::PAD, 0.0));
        harness.run_steps(8);
        harness.query_all_by_label(&what).count()
    };
    assert_eq!(shown(480.0, "warehouse-shipping-notifications-api"), 1);
    assert_eq!(shown(1400.0, "web"), 0, "the row draws them");
}

#[cfg(feature = "plus")]
#[test]
fn a_queue_with_no_row_says_so_and_a_pass_with_no_card_reads_only() {
    let mut answer = queue_world();
    answer.queues[1].rows.clear();
    answer.queues[1].empty = Some("Nothing queued".into());
    answer.queues[0].rows[2].opens = None;
    answer.queues[0].rows[2].stub = true;
    let (prw, seen) = Watching::new();
    let prw = prw.queue_answers(vec![Ok(answer)]);
    let mut harness = queue_window("queue-empty.json", prw);
    harness.get_by_label("Nothing queued");
    assert!(harness.query_by_label(YOURS).is_none());
    harness.get_by_label(WAITS).click();
    harness.run_steps(3);
    assert!(
        !pane_shown(&harness, Pane::Reviews),
        "a pass with no card opens nothing"
    );
    assert_eq!(pressed(&seen), []);
}

#[test]
fn the_queue_is_read_with_each_my_prs_round_and_as_the_pane_comes_on_screen_and_refresh_reads_once()
{
    let (prw, seen) = Watching::new();
    let mut harness = window("queue-reads.json", prw.answering_checks());
    assert_eq!(reads(&seen), 1, "the round that reads My PRs reads it");
    harness.get_by_label("Check now").click();
    harness.run_steps(4);
    assert_eq!(reads(&seen), 2, "so does the round after Check now");
    harness.state_mut().focus_pane(Pane::Queue);
    harness.run_steps(4);
    assert_eq!(reads(&seen), 3, "and the pane as it comes on screen");
    harness.run_steps(4);
    assert_eq!(reads(&seen), 3, "not again while it stays");
    harness.get_by_label("Refresh Review queue").click();
    harness.run_steps(4);
    assert_eq!(reads(&seen), 4, "Refresh reads once");
}

#[test]
fn a_failed_read_keeps_the_rows_and_says_why() {
    let (prw, seen) = Watching::new();
    let prw = prw.queue_answers(vec![
        Ok(queue_world()),
        Err("prw serve is not running".into()),
    ]);
    let mut harness = window("queue-failed.json", prw);
    harness.state_mut().focus_pane(Pane::Queue);
    harness.run_steps(6);
    assert_eq!(reads(&seen), 2);
    harness.get_by_label("Review queue did not answer: prw serve is not running");
    harness.get_by_label(RUNNING);
    harness.get_by_label(YOURS);
}

#[test]
fn pause_says_pausing_and_resume_says_resuming_and_each_is_sent_once() {
    let (prw, seen) = Watching::new();
    let mut harness = queue_window("queue-pause.json", prw.holding_presses());
    nth_link(&harness, "Pause", 0).click();
    harness.run_steps(2);
    harness.get_by_label("Pausing\u{2026}");
    assert!(harness
        .query_by_role_and_label(Role::Link, "Pause")
        .is_none());
    assert_eq!(pressed(&seen), [press("review-pause", 77)]);

    nth_link(&harness, "Resume", 0).click();
    harness.run_steps(2);
    harness.get_by_label("Resuming\u{2026}");
    assert!(harness
        .query_by_role_and_label(Role::Link, "Resume")
        .is_none());
    assert_eq!(
        pressed(&seen),
        [press("review-pause", 77), press("review-resume", 75)]
    );
}

#[cfg(feature = "plus")]
#[test]
fn stop_asks_first_and_sends_nothing_until_the_red_button() {
    let (prw, seen) = Watching::new();
    let mut harness = queue_window("queue-stop.json", prw);
    let question = "Stop the review of web #77?";
    nth_link(&harness, "Stop", 0).click();
    harness.run_steps(3);
    harness.get_by_label(question);
    assert!(
        pressed(&seen).is_empty(),
        "nothing is sent before the answer"
    );
    assert!(
        !pane_shown(&harness, Pane::Reviews),
        "the press is no click on the row"
    );

    harness.get_by_label("Cancel").click();
    harness.run_steps(3);
    assert!(harness.query_by_label(question).is_none());
    assert!(pressed(&seen).is_empty(), "Cancel sends nothing");

    nth_link(&harness, "Stop", 0).click();
    harness.run_steps(3);
    harness.get_by_role_and_label(Role::Button, "Stop").click();
    harness.run_steps(4);
    assert_eq!(pressed(&seen), [press("review-stop", 77)], "once, by word");
}

#[test]
fn a_press_that_was_answered_reads_the_queue_again() {
    let (prw, seen) = Watching::new();
    let mut harness = queue_window("queue-press-reads.json", prw);
    let before = reads(&seen);
    nth_link(&harness, "Pause", 0).click();
    harness.run_steps(6);
    assert!(
        reads(&seen) > before,
        "the rows show what the press changed"
    );
}

#[test]
fn a_click_on_a_row_of_others_picks_it_in_detail() {
    let (prw, _) = Watching::new();
    let mut harness = queue_window("queue-open-theirs.json", prw);
    harness.get_by_label(WAITS).click();
    harness.run_steps(4);
    assert!(pane_shown(&harness, Pane::Reviews));
    assert_eq!(harness.state().state.reviews.picked(), Some("web#78"));
    assert!(pane_shown(&harness, Pane::Detail));
    assert!(
        !pane_shown(&harness, Pane::Queue),
        "Detail takes the queue's place"
    );
}

#[test]
fn a_click_on_a_row_of_others_opens_its_band_and_scrolls_to_its_card() {
    let (prw, _) = Watching::new();
    let prw = prw.review_answers(vec![Ok(with_row_in("in_review", true))]);
    let mut harness = queue_window("queue-open-theirs-folded.json", prw);
    harness.get_by_label(WAITS).click();
    harness.run_steps(8);
    assert!(pane_shown(&harness, Pane::Reviews));
    let row = harness
        .query_by_label_contains("#78, Nothing outstanding")
        .expect("the In review band opened for its card");
    let rect = row.rect();
    assert!(
        rect.min.y > 0.0 && rect.max.y < 880.0,
        "the card is in view, not below the pane: {rect:?}"
    );
    harness.get_by_label("In review");
}

#[test]
fn a_click_on_a_row_that_moved_since_pr_reviews_was_read_opens_the_band_it_stands_in_now() {
    let (prw, seen) = Watching::new();
    let prw = prw.review_answers(vec![
        Ok(with_row_in("review_requested", false)),
        Ok(with_row_in("in_review", true)),
    ]);
    let mut harness = queue_window("queue-open-theirs-moved.json", prw);
    harness.state_mut().focus_pane(Pane::Reviews);
    harness.run_steps(6);
    harness.state_mut().focus_pane(Pane::Queue);
    harness.run_steps(4);
    assert_eq!(seen.lock().unwrap().reviews, 1);
    harness.get_by_label(WAITS).click();
    harness.run_steps(8);
    assert_eq!(
        seen.lock().unwrap().reviews,
        2,
        "the link reads PR reviews again"
    );
    let row = harness
        .query_by_label_contains("#78, Nothing outstanding")
        .expect("the In review band, where the PR stands now, opened for its card");
    let rect = row.rect();
    assert!(
        rect.min.y > 0.0 && rect.max.y < 880.0,
        "the card is in view, not below the pane: {rect:?}"
    );
}

#[test]
fn a_press_on_the_heading_of_a_band_a_click_opened_folds_it_again() {
    let (prw, seen) = Watching::new();
    let prw = prw.review_answers(vec![Ok(with_row_in("in_review", true))]);
    let mut harness = queue_window("queue-open-theirs-fold.json", prw);
    harness.get_by_label(WAITS).click();
    harness.run_steps(8);
    harness.get_by_label("In review").click();
    harness.run_steps(4);
    assert!(
        harness
            .query_by_label_contains("#78, Nothing outstanding")
            .is_none(),
        "the band is closed again"
    );
    assert!(
        pressed(&seen).is_empty(),
        "the window keeps the fold, `prw` is told nothing"
    );
}

#[cfg(feature = "plus")]
#[test]
fn a_click_on_a_row_of_yours_selects_it_in_detail() {
    let (prw, _) = Watching::new();
    let mut harness = queue_window("queue-open-mine.json", prw);
    harness.state_mut().focus_pane(Pane::Reviews);
    harness.state_mut().focus_pane(Pane::Queue);
    harness.run_steps(4);
    assert!(!pane_shown(&harness, Pane::Detail));
    harness.get_by_label(YOURS).click();
    harness.run_steps(4);
    assert_eq!(harness.state().state.selected.as_deref(), Some("api#5"));
    assert!(
        pane_shown(&harness, Pane::List),
        "Detail draws my PR on My PRs"
    );
    assert!(pane_shown(&harness, Pane::Detail));
}

#[test]
fn open_in_my_session_says_opening_and_is_sent_once() {
    let (prw, seen) = Watching::new();
    let mut harness = queue_window("queue-held.json", prw.holding_presses());
    harness.get_by_label("Open in my session").click();
    harness.run_steps(2);
    harness.get_by_label("Opening\u{2026}");
    assert!(harness.query_by_label("Open in my session").is_none());
    harness.get_by_role_and_label(Role::Link, "Copy as prompt");
    assert_eq!(
        pressed(&seen),
        [CardAction::HeldMine {
            key: "web#79".into()
        }]
    );
}

#[test]
fn open_in_my_session_answered_during_a_queue_read_reads_the_queue_again() {
    let (prw, seen) = Watching::new();
    let mut harness = queue_window("queue-held-reading.json", prw.holding_presses());
    harness.get_by_label("Open in my session").click();
    harness.run_steps(3);
    seen.lock().unwrap().holding_queue = true;
    harness.get_by_label("Refresh Review queue").click();
    harness.run_steps(3);
    let before = reads(&seen);

    let press = seen.lock().unwrap().held.remove(0);
    press.send(Ok("Done".into())).unwrap();
    harness.run_steps(4);
    assert!(reads(&seen) > before, "an older read does not stand");
    harness.get_by_label("Opening\u{2026}");

    let read = seen.lock().unwrap().held_queue.pop().unwrap();
    read.send(Ok(queue_world())).unwrap();
    harness.run_steps(4);
    assert!(harness.query_by_label("Opening\u{2026}").is_none());
    harness.get_by_role_and_label(Role::Link, "Open in my session");
}

#[cfg(feature = "plus")]
#[test]
fn the_status_bar_says_both_queues_and_a_click_shows_the_tab() {
    let (prw, _) = Watching::new();
    let mut harness = window("queue-status.json", prw);
    assert!(!pane_shown(&harness, Pane::Queue));
    harness.get_by_label("My PRs: 1 queued, 1 worker");
    harness
        .get_by_label("PR reviews: 1 running, 2 workers")
        .click();
    harness.run_steps(4);
    assert!(pane_shown(&harness, Pane::Queue), "a click opens the tab");
}

#[test]
fn before_the_first_answer_the_status_bar_says_nothing_of_the_queues() {
    let (prw, seen) = Watching::new();
    let prw = prw.queue_answers(vec![Err("prw serve is not running".into())]);
    let harness = window("queue-status-failed.json", prw);
    assert!(reads(&seen) >= 1, "the queue was asked");
    assert_eq!(
        harness.state().state.queue.failed(),
        Some("prw serve is not running")
    );
    harness.get_by_label("Check now");
    assert!(harness.query_by_label_contains("PR reviews: ").is_none());
    assert!(harness.query_by_label_contains("My PRs: ").is_none());
}

#[test]
fn the_state_reads_one_at_a_time_and_a_press_lets_the_read_in_flight_go() {
    fix_clock();
    let (prw, seen) = Watching::new();
    let mut state = QueueState::default();
    state.read_round(&prw);
    state.read_round(&prw);
    assert_eq!(reads(&seen), 1, "one read at a time");
    state.refresh(&prw);
    assert_eq!(reads(&seen), 1, "Refresh waits for the one in flight");
    state.read_after_press(&prw);
    assert_eq!(
        reads(&seen),
        2,
        "a press reads at once: the one in flight left before `prw` answered it"
    );
    state.poll(&prw);
    assert!(state.answer().is_some() && state.failed().is_none());
}

fn queue_presses(seen: &Arc<Mutex<Seen>>) -> Vec<QueuePress> {
    seen.lock().unwrap().queue_presses.clone()
}

fn buttons<'a>(harness: &'a Harness<'static, App>, label: &'a str) -> Vec<egui_kittest::Node<'a>> {
    let mut found: Vec<_> = harness.query_all_by_label(label).collect();
    found.sort_by(|a, b| a.rect().min.y.total_cmp(&b.rect().min.y));
    found
}

fn raise_question() -> QueueOutcome {
    QueueOutcome::Raise(Raise {
        title: "Add another PR review worker?".into(),
        sub: "3 reviews would run at the same time, each using your Claude usage.".into(),
        queue: "prs".into(),
        n: 3,
        yes: "Add a worker".into(),
        costs: vec![Cost {
            reviews: "PR reviews".into(),
            mb: None,
            of: None,
        }],
        least: 5,
        always: false,
        past: 4,
    })
}

#[test]
fn only_a_pr_that_waits_has_move_up_and_move_down_and_each_is_greyed_at_its_end() {
    let (prw, _) = Watching::new();
    let harness = queue_window("queue-move-ends.json", prw);
    let up = buttons(&harness, "Move up");
    let down = buttons(&harness, "Move down");
    assert_eq!(
        up.len(),
        3,
        "web #78, web #79 and api #5: the running and the paused rows have none"
    );
    assert!(
        up[0].accesskit_node().is_disabled(),
        "web #78 is first of PR reviews"
    );
    assert!(!up[1].accesskit_node().is_disabled());
    assert!(!down[0].accesskit_node().is_disabled());
    assert!(
        down[1].accesskit_node().is_disabled(),
        "web #79 is last of PR reviews"
    );
    assert!(
        up[2].accesskit_node().is_disabled() && down[2].accesskit_node().is_disabled(),
        "api #5 stands alone in My PRs"
    );
}

#[test]
fn a_move_sends_the_card_and_the_way_and_the_queue_is_read_again() {
    let (prw, seen) = Watching::new();
    let mut harness = queue_window("queue-move.json", prw);
    let before = reads(&seen);
    buttons(&harness, "Move down")[0].click();
    harness.run_steps(6);
    assert_eq!(
        queue_presses(&seen),
        [QueuePress::Order {
            key: "web#78".into(),
            way: Way::Down,
        }]
    );
    assert!(reads(&seen) > before, "the rows show the new order");
}

#[test]
fn a_move_up_sends_the_card_and_up() {
    let (prw, seen) = Watching::new();
    let mut harness = queue_window("queue-move-first.json", prw);
    buttons(&harness, "Move up")[1].click();
    harness.run_steps(6);
    assert_eq!(
        queue_presses(&seen),
        [QueuePress::Order {
            key: "web#79".into(),
            way: Way::Up,
        }]
    );
}

#[test]
fn a_move_says_moving_in_its_row_until_the_answer() {
    let (prw, seen) = Watching::new();
    let prw = prw.holding_queue_presses();
    let mut harness = queue_window("queue-move-moving.json", prw);
    buttons(&harness, "Move down")[0].click();
    harness.run_steps(2);
    harness.get_by_label("Moving\u{2026}");
    let up = buttons(&harness, "Move up");
    assert_eq!(up.len(), 2, "its own row has the word in place of arrows");
    assert!(up.iter().all(|arrow| arrow.accesskit_node().is_disabled()));
    buttons(&harness, "Move down")[0].click();
    harness.run_steps(2);
    assert_eq!(queue_presses(&seen).len(), 1);
    assert!(
        pane_shown(&harness, Pane::Queue),
        "a click on a greyed arrow is no click on the row"
    );

    let press = seen.lock().unwrap().held_queue_presses.remove(0);
    press.send(Ok(QueueOutcome::Done("Saved.".into()))).unwrap();
    harness.run_steps(6);
    assert!(harness.query_by_label("Moving\u{2026}").is_none());
    assert_eq!(buttons(&harness, "Move up").len(), 3);
}

#[cfg(feature = "plus")]
#[test]
fn a_move_is_no_click_on_the_row() {
    let (prw, _) = Watching::new();
    let mut harness = queue_window("queue-move-no-click.json", prw);
    buttons(&harness, "Move down")[0].click();
    harness.run_steps(4);
    assert!(!pane_shown(&harness, Pane::Reviews));
}

#[test]
fn reset_to_automatic_order_stands_only_when_you_ordered_the_queue_and_sends_reset() {
    let (prw, seen) = Watching::new();
    let mut harness = queue_window("queue-reset.json", prw);
    harness.get_by_label("Reset to automatic order").click();
    harness.run_steps(6);
    assert_eq!(queue_presses(&seen), [QueuePress::Reset]);

    let mut unplaced = queue_world();
    unplaced.placed = false;
    let (prw, _) = Watching::new();
    let harness = queue_window("queue-no-reset.json", prw.queue_answers(vec![Ok(unplaced)]));
    assert!(harness.query_by_label("Reset to automatic order").is_none());
}

#[test]
fn reset_says_resetting_until_the_answer() {
    let (prw, seen) = Watching::new();
    let prw = prw.holding_queue_presses();
    let mut harness = queue_window("queue-reset-resetting.json", prw);
    harness.get_by_label("Reset to automatic order").click();
    harness.run_steps(2);
    harness.get_by_label("Resetting\u{2026}");
    assert!(harness.query_by_label("Reset to automatic order").is_none());
    assert_eq!(queue_presses(&seen).len(), 1);
}

#[test]
fn a_workers_press_greys_both_steppers_until_the_answer() {
    let (prw, seen) = Watching::new();
    let prw = prw.holding_queue_presses();
    let mut harness = queue_window("queue-workers-setting.json", prw);
    harness.get_by_label("PR reviews: one worker less").click();
    harness.run_steps(2);
    for stepper in ["PR reviews: one worker less", "PR reviews: one more worker"] {
        assert!(harness.get_by_label(stepper).accesskit_node().is_disabled());
    }
    harness.get_by_label("PR reviews: one more worker").click();
    harness.run_steps(2);
    assert_eq!(queue_presses(&seen).len(), 1);
}

#[test]
fn the_workers_minus_sends_at_once_and_stands_greyed_at_one() {
    let (prw, seen) = Watching::new();
    let mut harness = queue_window("queue-workers-less.json", prw);
    assert!(harness
        .get_by_label("My PRs: one worker less")
        .accesskit_node()
        .is_disabled());
    harness.get_by_label("PR reviews: one worker less").click();
    harness.run_steps(6);
    assert_eq!(
        queue_presses(&seen),
        [QueuePress::Workers {
            queue: "prs".into(),
            n: 1,
            ack: false,
        }]
    );
}

#[test]
fn the_workers_plus_asks_what_a_worker_costs_and_a_yes_sends_it_again_with_ack() {
    let (prw, seen) = Watching::new();
    let prw = prw.queue_press_answers(vec![
        Ok(raise_question()),
        Ok(QueueOutcome::Done("PR review workers: 3".into())),
    ]);
    let mut harness = queue_window("queue-workers-more.json", prw);
    harness.get_by_label("PR reviews: one more worker").click();
    harness.run_steps(6);
    harness.get_by_label("Add another PR review worker?");
    harness.get_by_label("3 reviews would run at the same time, each using your Claude usage.");
    harness.get_by_label("Each review here used: not known yet.");
    harness.get_by_label("Fewer than 5 PR reviews so far.");
    assert_eq!(
        queue_presses(&seen),
        [QueuePress::Workers {
            queue: "prs".into(),
            n: 3,
            ack: false,
        }],
        "only the ask so far"
    );
    harness.get_by_label("Add a worker").click();
    harness.run_steps(6);
    assert_eq!(
        queue_presses(&seen)[1],
        QueuePress::Workers {
            queue: "prs".into(),
            n: 3,
            ack: true,
        }
    );
    assert!(harness
        .query_by_label("Add another PR review worker?")
        .is_none());
}

#[test]
fn cancel_on_the_raise_question_changes_nothing() {
    let (prw, seen) = Watching::new();
    let prw = prw.queue_press_answers(vec![Ok(raise_question())]);
    let mut harness = queue_window("queue-workers-cancel.json", prw);
    harness.get_by_label("PR reviews: one more worker").click();
    harness.run_steps(6);
    harness.get_by_label("Cancel").click();
    harness.run_steps(4);
    assert!(harness
        .query_by_label("Add another PR review worker?")
        .is_none());
    assert_eq!(queue_presses(&seen).len(), 1, "Cancel sends nothing");
}

#[test]
fn a_refused_workers_press_says_why_on_its_queue() {
    let (prw, _) = Watching::new();
    let prw = prw.queue_press_answers(vec![Err("workers are 1 to 8".into())]);
    let mut harness = queue_window("queue-workers-refused.json", prw);
    harness.get_by_label("PR reviews: one worker less").click();
    harness.run_steps(6);
    harness.get_by_label("workers are 1 to 8");
}

#[test]
fn review_queue_draws_fewer_rows_than_it_holds() {
    crate::screen::Screen::named("Review queue").draws_fewer_rows_than_it_holds();
}

#[test]
fn queues_with_different_worker_counts_align_their_plus_and_minus_buttons() {
    let (prw, _) = Watching::new();
    let harness = queue_window("queue-align-steppers.json", prw);
    let prs_plus = harness
        .get_by_label("PR reviews: one more worker")
        .rect()
        .center()
        .x;
    let mine_plus = harness
        .get_by_label("My PRs: one more worker")
        .rect()
        .center()
        .x;
    let prs_minus = harness
        .get_by_label("PR reviews: one worker less")
        .rect()
        .center()
        .x;
    let mine_minus = harness
        .get_by_label("My PRs: one worker less")
        .rect()
        .center()
        .x;
    assert!(
        (prs_plus - mine_plus).abs() <= 0.5,
        "plus centres differ: {prs_plus} vs {mine_plus}"
    );
    assert!(
        (prs_minus - mine_minus).abs() <= 0.5,
        "minus centres differ: {prs_minus} vs {mine_minus}"
    );
}
