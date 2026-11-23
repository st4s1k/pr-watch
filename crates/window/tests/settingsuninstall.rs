// Uninstall PR Watch, at the foot of the section index of Settings: it asks first (Cancel sends nothing), sends whether to keep the
// settings, and says what `prw` did and what still runs. Drawn headless by egui_kittest; nothing opens a window.
mod common;

use common::watching::{window, Seen, Watching};
use eframe::egui::Role;
use egui_kittest::{kittest::Queryable, Harness};
use prw_window::app::App;
use prw_window::pane::Pane;
use prw_window::prw::Told;
use prw_window::settings::Section;
use serde_json::{json, Value};
use std::sync::{Arc, Mutex};

fn settings_window(name: &str, section: Section, prw: Watching) -> Harness<'static, App> {
    let mut harness = window(name, prw);
    harness.state_mut().close_pane(Pane::List);
    harness.state_mut().close_pane(Pane::Detail);
    harness.state_mut().state.settings.section = section;
    harness.state_mut().focus_pane(Pane::Settings);
    harness.run_steps(8);
    harness
}

fn posts(seen: &Arc<Mutex<Seen>>) -> Vec<(String, Value)> {
    seen.lock().unwrap().tool_posts.clone()
}

fn has(harness: &Harness<'static, App>, name: &str) -> bool {
    harness.query_all_by_label(name).next().is_some()
}

fn press(harness: &mut Harness<'static, App>, name: &str) {
    harness.get_by_label(name).scroll_to_me();
    harness.run_steps(3);
    harness.get_by_label(name).click();
    harness.run_steps(4);
}

fn said(ok: bool, body: Value) -> Told {
    Told { ok, body }
}

#[test]
fn uninstall_asks_first_and_cancel_sends_nothing() {
    let (prw, seen) = Watching::new();
    let mut harness = settings_window("uninstall-cancel.json", Section::Github, prw);
    press(&mut harness, "Uninstall PR Watch");
    assert!(has(&harness, "Uninstall PR Watch?"));
    assert!(
        posts(&seen).is_empty(),
        "the question comes before anything"
    );
    harness.get_by_label("Cancel").click();
    harness.run_steps(4);
    assert!(posts(&seen).is_empty());
    assert!(!has(&harness, "Uninstall PR Watch?"));
}

#[test]
fn uninstall_keeps_your_settings_unless_the_box_is_unticked() {
    let (prw, seen) = Watching::new();
    let mut harness = settings_window("uninstall-keep.json", Section::Github, prw);
    press(&mut harness, "Uninstall PR Watch");
    harness.get_by_label("Uninstall").click();
    harness.run_steps(4);
    assert_eq!(
        posts(&seen),
        [("/api/setup/uninstall".to_string(), json!({"keep": true}))]
    );

    let (prw, seen) = Watching::new();
    let mut harness = settings_window("uninstall-purge.json", Section::Github, prw);
    press(&mut harness, "Uninstall PR Watch");
    harness
        .get_by_role_and_label(Role::CheckBox, "Keep my settings")
        .click();
    harness.run_steps(2);
    harness.get_by_label("Uninstall").click();
    harness.run_steps(4);
    assert_eq!(
        posts(&seen),
        [("/api/setup/uninstall".to_string(), json!({"keep": false}))]
    );
}

#[test]
fn an_uninstall_that_finished_says_what_it_did_and_that_nothing_runs() {
    let (prw, _seen) = Watching::new();
    let prw = prw.tool_post_answers(
        "/api/setup/uninstall",
        vec![said(
            true,
            json!({"ok": true, "lines": ["The watcher is removed"], "left": [], "nothingLeft": true}),
        )],
    );
    let mut harness = settings_window("uninstall-done.json", Section::Github, prw);
    press(&mut harness, "Uninstall PR Watch");
    harness.get_by_label("Uninstall").click();
    harness.run_steps(6);
    assert!(has(&harness, "PR Watch is uninstalled"));
    assert!(has(&harness, "The watcher is removed"));
    assert!(has(&harness, "Nothing of PR Watch is left running."));
}

#[test]
fn an_uninstall_with_something_still_running_says_it_did_not_finish_and_what_runs() {
    let (prw, _seen) = Watching::new();
    let prw = prw.tool_post_answers(
        "/api/setup/uninstall",
        vec![said(
            true,
            json!({"ok": true, "lines": ["The watcher is removed"], "left": ["a review session still runs"], "nothingLeft": false}),
        )],
    );
    let mut harness = settings_window("uninstall-left.json", Section::Github, prw);
    press(&mut harness, "Uninstall PR Watch");
    harness.get_by_label("Uninstall").click();
    harness.run_steps(6);
    assert!(has(&harness, "Uninstall did not finish"));
    assert!(has(&harness, "Still running:"));
    assert!(has(&harness, "a review session still runs"));
}

#[test]
fn an_uninstall_prw_refused_says_why_and_can_be_closed() {
    let (prw, _seen) = Watching::new();
    let prw = prw.tool_post_answers(
        "/api/setup/uninstall",
        vec![said(
            false,
            json!({"ok": false, "lines": ["the uninstall did not finish: no such folder"]}),
        )],
    );
    let mut harness = settings_window("uninstall-refused.json", Section::Github, prw);
    press(&mut harness, "Uninstall PR Watch");
    harness.get_by_label("Uninstall").click();
    harness.run_steps(6);
    assert!(has(&harness, "Uninstall did not finish"));
    assert!(has(
        &harness,
        "the uninstall did not finish: no such folder"
    ));
    harness
        .query_all_by_label("Close")
        .last()
        .expect("the dialog has Close")
        .click();
    harness.run_steps(3);
    assert!(!has(&harness, "Uninstall did not finish"));
}
