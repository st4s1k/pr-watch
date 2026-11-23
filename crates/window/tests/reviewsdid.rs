// Stages and What it did on PR reviews, in the new window. A row of a PR of someone else has Stages, which opens that PR's map
// in the dialog the tickets use (`prw` works the ten states and the rounds out); a card that has a pass with steps has What it
// did, which opens the pass's panel: its steps at the left, the picked step's rows at the right, and a picker over the PR's
// runs. `prw` words all of it; these tests are of what the window does with its words. Drawn headless by egui_kittest.
mod common;

use common::watching::{cards_world, window, Seen, Watching};
use eframe::egui::{Key, Role};
use egui_kittest::{kittest::Queryable, Harness};
use prw_window::app::App;
use prw_window::pane::Pane;
use std::sync::{Arc, Mutex};

const AUTHOR_ROW: &str = "Cap the daily orders per customer, #209, Checks failed · Inês fixes them";
const RUNNING_ROW: &str = "Rework the lock around the review, #81, Reviewing";

fn open(harness: &mut Harness<'static, App>, row: &str) {
    harness.get_by_role_and_label(Role::Button, row).click();
    harness.run_steps(4);
}

fn press(harness: &mut Harness<'static, App>, words: &str) {
    harness.get_by_label(words).click();
    harness.run_steps(6);
}

fn has(harness: &Harness<'static, App>, words: &str) -> bool {
    harness.query_all_by_label(words).next().is_some()
}

fn did_reads(seen: &Arc<Mutex<Seen>>) -> Vec<String> {
    let all = seen.lock().unwrap().tool_reads.clone();
    all.into_iter()
        .filter(|path| path.starts_with("/api/did"))
        .collect()
}

fn window_over(name: &str) -> (Harness<'static, App>, Arc<Mutex<Seen>>) {
    let (prw, seen) = Watching::new();
    let mut harness = window(name, prw.review_answers(vec![Ok(cards_world())]));
    harness.state_mut().close_pane(Pane::List);
    harness.state_mut().close_pane(Pane::Detail);
    harness.state_mut().focus_pane(Pane::Reviews);
    harness.run_steps(6);
    (harness, seen)
}

#[test]
fn a_row_has_stages_which_opens_its_map_by_the_review_key() {
    let (mut harness, seen) = window_over("did-stages.json");
    harness
        .query_all_by_label("Stages")
        .next()
        .expect("a row has Stages")
        .click();
    harness.run_steps(6);
    assert_eq!(
        seen.lock().unwrap().stages,
        ["review:api#212"],
        "the first row, by its PR"
    );
    assert!(
        has(&harness, "Close Stages"),
        "the dialog of the map is open"
    );
    assert!(
        has(&harness, "web #78 \u{b7} by Ines Ramos"),
        "whose PR it is"
    );
}

#[test]
fn stages_is_no_click_on_the_row() {
    let (mut harness, _) = window_over("did-stages-no-click.json");
    harness
        .query_all_by_label("Stages")
        .last()
        .expect("a row has Stages")
        .click();
    harness.run_steps(6);
    assert!(has(&harness, "Close Stages"));
    assert!(
        harness.query_by_label("Approve again").is_none(),
        "the row of the card did not open"
    );
}

#[test]
fn what_it_did_opens_the_pass_with_its_steps_summary_and_result() {
    let (mut harness, seen) = window_over("did-open.json");
    open(&mut harness, AUTHOR_ROW);
    press(&mut harness, "What it did");
    assert!(has(&harness, "What the review did"));
    for step in ["Lock", "Ticket", "Code", "Find"] {
        harness.get_by_role_and_label(Role::Button, step);
    }
    for words in ["3 steps done", "1 skipped", "26 actions", "2 findings"] {
        assert!(has(&harness, words), "{words}");
    }
    assert!(
        has(&harness, "to take the lock"),
        "it opens on the first step with rows"
    );
    assert_eq!(
        did_reads(&seen),
        ["/api/did?repo=api&pr=209"],
        "the PR's runs are read once, for the picker"
    );
}

#[test]
fn a_press_on_a_step_shows_its_rows_and_a_skipped_one_says_why() {
    let (mut harness, _) = window_over("did-steps.json");
    open(&mut harness, AUTHOR_ROW);
    press(&mut harness, "What it did");
    harness.get_by_role_and_label(Role::Button, "Code").click();
    harness.run_steps(3);
    assert!(has(&harness, "to see the new defaults"));
    assert!(
        !has(&harness, "to take the lock"),
        "only the picked step's rows"
    );
    harness
        .get_by_role_and_label(Role::Button, "Ticket")
        .click();
    harness.run_steps(3);
    assert!(has(&harness, "Skipped: it did nothing here."));
}

#[test]
fn the_arrow_keys_pick_the_step_below_and_above() {
    let (mut harness, _) = window_over("did-arrows.json");
    open(&mut harness, AUTHOR_ROW);
    press(&mut harness, "What it did");
    harness.key_press(Key::ArrowDown);
    harness.run_steps(3);
    assert!(
        has(&harness, "Skipped: it did nothing here."),
        "Ticket is the second step"
    );
    harness.key_press(Key::ArrowUp);
    harness.run_steps(3);
    assert!(has(&harness, "to take the lock"));
}

#[test]
fn the_picker_lists_the_runs_and_a_pick_reads_that_run_and_shows_it() {
    let (mut harness, seen) = window_over("did-picker.json");
    open(&mut harness, AUTHOR_ROW);
    press(&mut harness, "What it did");
    harness
        .get_by_role_and_label(Role::ComboBox, "Pick a run")
        .click();
    harness.run_steps(3);
    harness
        .get_by_label("Sat 09:30 · 41ac0e2 · nothing new")
        .click();
    harness.run_steps(6);
    assert_eq!(
        did_reads(&seen),
        [
            "/api/did?repo=api&pr=209",
            "/api/did?repo=api&pr=209&at=2026-11-21T09:30:00Z"
        ]
    );
    assert!(has(&harness, "nothing new"), "that run's result");
    assert!(has(&harness, "to take the lock"));
}

#[test]
fn a_pass_that_runs_opens_on_its_running_step_and_says_it_is_doing_not_did() {
    let (mut harness, _) = window_over("did-running.json");
    open(&mut harness, RUNNING_ROW);
    press(&mut harness, "What it did");
    assert!(has(&harness, "What the review is doing"));
    assert!(
        has(&harness, "to see how the lock is taken"),
        "it opens on Code, which works"
    );
    harness.get_by_role_and_label(Role::ComboBox, "Pick a run");
}

#[test]
fn close_escape_and_a_press_outside_close_the_panel() {
    let (mut harness, _) = window_over("did-close.json");
    open(&mut harness, AUTHOR_ROW);
    press(&mut harness, "What it did");
    press(&mut harness, "Close What it did");
    assert!(!has(&harness, "What the review did"));
    press(&mut harness, "What it did");
    harness.key_press(Key::Escape);
    harness.run_steps(4);
    assert!(!has(&harness, "What the review did"));
}
