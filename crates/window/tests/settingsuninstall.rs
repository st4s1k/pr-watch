use crate::common;

use crate::common::{settings_window, Told};
use common::watching::{Seen, Watching};
use eframe::egui::Role;
use egui_kittest::{kittest::Queryable, Harness};
use prw_answers::uninstall::AppFate;
use prw_window::app::App;
use prw_window::settings::Section;
use serde_json::{json, Value};
use std::sync::{Arc, Mutex};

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
    let mut harness = settings_window("uninstall-cancel.json", Section::Accounts, prw);
    press(&mut harness, "Uninstall PR Watch");
    assert!(has(&harness, "Uninstall PR Watch?"));
    assert!(
        posts(&seen).is_empty(),
        "the question comes before anything"
    );
    harness.get_by_label("Cancel").click();
    harness.run_steps(4);
    assert_eq!(posts(&seen), []);
    assert!(!has(&harness, "Uninstall PR Watch?"));
}

#[test]
fn the_question_of_the_only_copy_says_the_app_and_its_login_item_go() {
    let (prw, _seen) = Watching::new();
    let mut harness = settings_window("uninstall-words.json", Section::Accounts, prw);
    press(&mut harness, "Uninstall PR Watch");
    let removed_line = if cfg!(target_os = "macos") {
        "The watcher, the skill links, the session hook and the login item are removed."
    } else {
        "The watcher, the skill links and the session hook are removed."
    };
    for line in [
        "Uninstall PR Watch?",
        "Nothing of it keeps running. A reinstall brings it back; your settings are gone for good if Keep my settings is unticked.",
        "The watcher, the review sessions and the dashboard stop.",
        removed_line,
        "Nothing else changes on GitHub: a review that runs is stopped, and its lock comes off its PR.",
        "Your ticket notes and review records stay.",
    ] {
        assert!(has(&harness, line), "{line}");
    }
    harness.get_by_label("Keep my settings").hover();
    harness.run_steps(40);
    assert!(has(
        &harness,
        "Your settings, your own team presets, review marks, logs and saved tokens stay, so a reinstall picks up where it left off. Unticked: those go too."
    ));
}

#[test]
fn the_question_of_a_second_copy_says_its_saved_logins_stay_either_way() {
    let (prw, _seen) = Watching::new();
    let mut harness = settings_window("uninstall-words-second.json", Section::Accounts, prw);
    harness.state_mut().state.settings.tools.uninstall.app = AppFate::Stays;
    press(&mut harness, "Uninstall PR Watch");
    harness.get_by_label("Keep my settings").hover();
    harness.run_steps(40);
    assert!(has(
        &harness,
        "Your settings, your own team presets, review marks and logs stay. Unticked: those go too. The logins in your password store stay either way."
    ));
}

#[test]
fn uninstall_keeps_your_settings_unless_the_box_is_unticked() {
    let (prw, seen) = Watching::new();
    let mut harness = settings_window("uninstall-keep.json", Section::Accounts, prw);
    press(&mut harness, "Uninstall PR Watch");
    harness.get_by_label("Uninstall").click();
    harness.run_steps(4);
    assert_eq!(
        posts(&seen),
        [("/api/setup/uninstall".to_string(), json!({"keep": true}))]
    );

    let (prw, seen) = Watching::new();
    let mut harness = settings_window("uninstall-purge.json", Section::Accounts, prw);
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
    let mut harness = settings_window("uninstall-done.json", Section::Accounts, prw);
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
    let mut harness = settings_window("uninstall-left.json", Section::Accounts, prw);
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
    let mut harness = settings_window("uninstall-refused.json", Section::Accounts, prw);
    press(&mut harness, "Uninstall PR Watch");
    harness.get_by_label("Uninstall").click();
    harness.run_steps(6);
    assert!(has(&harness, "Uninstall did not finish"));
    assert!(has(
        &harness,
        "the uninstall did not finish: no such folder"
    ));
    assert!(!has(&harness, "Still running:"));
    assert!(!has(&harness, "Nothing of PR Watch is left running."));
    harness
        .query_all_by_label("Close")
        .last()
        .expect("the dialog has Close")
        .click();
    harness.run_steps(3);
    assert!(!has(&harness, "Uninstall did not finish"));
}
