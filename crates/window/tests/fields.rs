// The other sections of Settings in the new window: General, Checking, Automation, Reviews, My PRs, Tickets, Updates and
// Advanced, drawn from what `prw` gives (`GET /api/settings/fields`) and saved through `prw` at once. The wire types are
// tested alone, then the window over a `prw` that records what it was asked and saved: each section reads as Settings
// opens, a switch, a list, a time and a text each send their key and value, a refused change says its rule and shows the
// old value, a part hung on a switch is greyed while it is off, the Advanced fold is closed at first and stays as it was
// left, and Usage keeps Resume under its own Advanced fold and a link to the model of each kind of session. Drawn headless
// by egui_kittest; nothing opens a window.
mod common;

use common::watching::{fields_world, usage_world, window, Seen, Watching};
use eframe::egui::{Key, Role};
use egui_kittest::{
    kittest::{NodeT, Queryable},
    Harness,
};
use prw_window::app::App;
use prw_window::fields::{FieldKind, Fields};
use prw_window::folds::Folds;
use prw_window::pane::Pane;
use prw_window::settings::Section;
use std::sync::{Arc, Mutex};

/// The window with Settings on `section`, with all the room the panes beside it leave.
fn settings_window(name: &str, section: Section, prw: Watching) -> Harness<'static, App> {
    let mut harness = window(name, prw);
    harness.state_mut().close_pane(Pane::List);
    harness.state_mut().close_pane(Pane::Detail);
    harness.state_mut().state.settings.section = section;
    harness.state_mut().focus_pane(Pane::Settings);
    harness.run_steps(6);
    harness
}

fn saved(seen: &Arc<Mutex<Seen>>) -> Vec<(String, String)> {
    seen.lock().unwrap().settings.clone()
}

fn reads(seen: &Arc<Mutex<Seen>>) -> usize {
    seen.lock().unwrap().fields
}

fn pair(key: &str, value: &str) -> (String, String) {
    (key.to_string(), value.to_string())
}

/// What the list `name` shows.
fn shown(harness: &Harness<'static, App>, name: &str) -> String {
    harness
        .get_by_role_and_label(Role::ComboBox, name)
        .accesskit_node()
        .value()
        .unwrap_or_default()
        .to_string()
}

/// Opens the list `name` and picks `words` in it.
fn pick(harness: &mut Harness<'static, App>, name: &str, words: &str) {
    harness
        .get_by_role_and_label(Role::ComboBox, name)
        .scroll_to_me();
    harness.run_steps(3);
    harness.get_by_role_and_label(Role::ComboBox, name).click();
    harness.run_steps(3);
    harness.get_by_label(words).click();
    harness.run_steps(4);
}

/// Opens the Advanced fold of the section on screen.
fn open_advanced(harness: &mut Harness<'static, App>) {
    press_advanced(harness);
}

/// The fold header Advanced, the second of that name after the index's own entry.
fn press_advanced(harness: &mut Harness<'static, App>) {
    harness
        .get_all_by_label("Advanced")
        .last()
        .expect("the fold")
        .click();
    harness.run_steps(3);
}

/// Whether something on screen is named `name`.
fn has(harness: &Harness<'static, App>, name: &str) -> bool {
    harness.query_all_by_label(name).next().is_some()
}

#[test]
fn the_world_parses_into_sections_of_settings_with_their_parts_kinds_and_choices() {
    let fields = fields_world();
    let title = &fields.section("general")[0];
    assert_eq!(title.name, "Title");
    let part = &title.parts[0];
    assert_eq!(
        (part.kind, part.value.as_str(), part.default.as_str()),
        (FieldKind::Text, "PR watch", "PR watch")
    );
    let check = &fields.section("checking")[0].parts[0];
    assert_eq!(check.kind, FieldKind::Time);
    assert_eq!(check.value, "300");
    assert_eq!(check.choices[0], ["0", "Manual"]);
    let hours = &fields
        .section("checking")
        .iter()
        .find(|s| s.name == "Working hours")
        .expect("working hours")
        .parts;
    assert_eq!(
        hours.iter().map(|p| p.kind).collect::<Vec<_>>(),
        [FieldKind::Switch, FieldKind::Clock, FieldKind::Clock]
    );
    assert!(hours.iter().all(|p| p.live), "the world has the hours on");
    assert!(fields.section("nowhere").is_empty());
    assert_eq!(
        fields
            .part("auto_review.models.full.model")
            .map(|p| p.value.as_str()),
        Some("sonnet")
    );
}

#[test]
fn a_kind_the_window_does_not_know_reads_as_other_and_a_null_as_its_default() {
    let fields = Fields::parse(
        r#"{"sections":{"x":[{"name":"N","help":null,"parts":[{"key":"k","kind":"futuristic","value":null,"live":null}]}]}}"#,
    )
    .unwrap();
    let part = &fields.section("x")[0].parts[0];
    assert_eq!(part.kind, FieldKind::Other);
    assert_eq!(part.value, "");
    assert!(!part.live);
}

#[test]
fn settings_reads_the_fields_as_it_opens_and_not_again_while_it_stays() {
    let (prw, seen) = Watching::new();
    let mut harness = window("fields-reads.json", prw);
    assert_eq!(
        reads(&seen),
        0,
        "nothing reads them while Settings is out of sight"
    );
    harness.state_mut().focus_pane(Pane::Settings);
    harness.run_steps(6);
    assert_eq!(reads(&seen), 1);
    harness.run_steps(6);
    assert_eq!(reads(&seen), 1);
}

#[test]
fn every_section_the_page_has_is_listed_and_each_one_draws_its_settings() {
    for (section, name) in [
        (Section::General, "Title"),
        (Section::Checking, "Check PRs every"),
        (Section::Automation, "Auto-fix"),
        (Section::Reviews, "What a review may do"),
        (Section::MyPrs, "Merge my PRs with"),
        (Section::Tickets, "Sessions at once"),
        (Section::Updates, "Install updates automatically"),
        (Section::Advanced, "Update from branch"),
    ] {
        let (prw, _) = Watching::new();
        let mut harness = settings_window("fields-each.json", section, prw);
        if section == Section::Tickets {
            open_advanced(&mut harness); // Jira moves and Open groups need Jira statuses: only what is under Advanced stands
        }
        harness.run_steps(2);
        assert!(has(&harness, name), "{name}");
    }
    let (prw, _) = Watching::new();
    let harness = settings_window("fields-index.json", Section::General, prw);
    for label in [
        "General",
        "GitHub",
        "Checking",
        "Automation",
        "Reviews",
        "My PRs",
        "Tickets",
        "Jira",
        "Updates",
        "Advanced",
        "Credentials",
        "Keys",
    ] {
        assert!(has(&harness, label), "{label}");
    }
}

#[test]
fn a_switch_saves_its_key_at_once_and_shows_what_was_picked_until_prw_answers() {
    let (prw, seen) = Watching::new();
    let mut harness = settings_window("fields-switch.json", Section::Automation, prw);
    let on = |h: &Harness<'static, App>| {
        h.get_by_role_and_label(Role::CheckBox, "Auto-fix")
            .accesskit_node()
            .toggled()
    };
    assert_eq!(on(&harness), Some(eframe::egui::accesskit::Toggled::True));
    harness
        .get_by_role_and_label(Role::CheckBox, "Auto-fix")
        .click();
    harness.run_steps(4);
    assert_eq!(saved(&seen), [pair("auto_fix.on", "false")]);
    assert_eq!(reads(&seen), 2, "a saved change is read again");
}

#[test]
fn a_refused_switch_shows_its_old_value_and_the_rule_prw_gave() {
    let (prw, seen) = Watching::new();
    let prw = prw.setting_answers(vec![Err("on or off".into())]);
    let mut harness = settings_window("fields-switch-refused.json", Section::Automation, prw);
    harness
        .get_by_role_and_label(Role::CheckBox, "Auto-fix")
        .click();
    harness.run_steps(4);
    assert_eq!(saved(&seen), [pair("auto_fix.on", "false")]);
    harness.get_by_label("on or off");
    assert_eq!(
        harness
            .get_by_role_and_label(Role::CheckBox, "Auto-fix")
            .accesskit_node()
            .toggled(),
        Some(eframe::egui::accesskit::Toggled::True),
        "the old value shows again"
    );
    assert_eq!(reads(&seen), 1, "nothing changed, nothing is read again");
}

#[test]
fn a_list_saves_the_value_of_the_pick_and_shows_what_prw_gave() {
    let (prw, seen) = Watching::new();
    let mut harness = settings_window("fields-pick.json", Section::MyPrs, prw);
    assert_eq!(shown(&harness, "Merge my PRs with"), "Squash");
    pick(&mut harness, "Merge my PRs with", "Rebase");
    assert_eq!(saved(&seen), [pair("auto_merge.method", "rebase")]);
}

#[test]
fn an_interval_lists_its_presets_and_saves_the_seconds_of_the_one_picked() {
    let (prw, seen) = Watching::new();
    let mut harness = settings_window("fields-time.json", Section::Checking, prw);
    assert_eq!(shown(&harness, "Check PRs every"), "5 min");
    pick(&mut harness, "Check PRs every", "15 min");
    assert_eq!(saved(&seen), [pair("check_interval", "900")]);
}

#[test]
fn a_text_saves_on_enter_with_what_was_typed_and_a_refusal_keeps_it_under_its_rule() {
    let (prw, seen) = Watching::new();
    let prw = prw.setting_answers(vec![Err("a whole number of minutes, 0 or more".into())]);
    let mut harness = settings_window("fields-text.json", Section::General, prw);
    open_advanced(&mut harness);
    let days = harness.get_by_role_and_label(Role::TextInput, "Keep logs for");
    days.click();
    days.type_text("x");
    harness.key_press(Key::Enter);
    harness.run_steps(4);
    assert_eq!(saved(&seen), [pair("keep_logs_days", "x")]);
    harness.get_by_label("a whole number of minutes, 0 or more");
    assert_eq!(
        harness
            .get_by_role_and_label(Role::TextInput, "Keep logs for")
            .accesskit_node()
            .value()
            .as_deref(),
        Some("x"),
        "what was typed stays under its rule"
    );
}

#[test]
fn a_text_left_unchanged_saves_nothing() {
    let (prw, seen) = Watching::new();
    let mut harness = settings_window("fields-same.json", Section::General, prw);
    let title = harness.get_by_role_and_label(Role::TextInput, "Title");
    title.click();
    harness.key_press(Key::Enter);
    harness.run_steps(4);
    assert!(saved(&seen).is_empty());
}

#[test]
fn the_hours_are_greyed_while_their_switch_is_off() {
    let mut fields = fields_world();
    for setting in fields.sections.get_mut("checking").unwrap() {
        if setting.name == "Working hours" {
            for part in &mut setting.parts {
                part.live = part.kind == FieldKind::Switch;
            }
            setting.parts[0].value = "false".into();
        }
    }
    let (prw, _) = Watching::new();
    let harness = settings_window(
        "fields-gated.json",
        Section::Checking,
        prw.field_answers(vec![Ok(fields)]),
    );
    assert!(harness
        .get_by_role_and_label(Role::TextInput, "From")
        .accesskit_node()
        .is_disabled());
    assert!(!harness
        .get_by_role_and_label(Role::CheckBox, "Working hours")
        .accesskit_node()
        .is_disabled());
    let on = settings_window("fields-gated-on.json", Section::Checking, Watching::new().0);
    assert!(!on
        .get_by_role_and_label(Role::TextInput, "From")
        .accesskit_node()
        .is_disabled());
}

#[test]
fn what_the_page_keeps_under_advanced_is_folded_at_first_and_stays_as_it_was_left() {
    let (prw, _) = Watching::new();
    let mut harness = settings_window("fields-advanced.json", Section::General, prw);
    assert!(harness.query_by_label("Keep logs for").is_none());
    open_advanced(&mut harness);
    harness.get_by_label("Keep logs for");
    assert!(harness
        .state()
        .state
        .folds
        .open(&Folds::advanced("general"), false));
    harness.state_mut().state.settings.section = Section::Reviews;
    harness.run_steps(3);
    assert!(
        harness.query_by_label("Time limit per pass").is_none(),
        "another section's fold is its own"
    );
    harness.state_mut().state.settings.section = Section::General;
    harness.run_steps(3);
    harness.get_by_label("Keep logs for");
    open_advanced(&mut harness);
    assert!(harness.query_by_label("Keep logs for").is_none());
}

#[test]
fn the_model_of_each_kind_of_session_is_a_pair_of_lists_under_reviews_advanced() {
    let (prw, seen) = Watching::new();
    let mut harness = settings_window("fields-models.json", Section::Reviews, prw);
    open_advanced(&mut harness);
    harness.get_by_label("Model per kind of session");
    assert_eq!(
        shown(&harness, "Full review of others' PRs, Model"),
        "Sonnet"
    );
    assert_eq!(
        shown(&harness, "Full review of others' PRs, Effort"),
        "High"
    );
    pick(&mut harness, "Full review of others' PRs, Model", "Opus");
    assert_eq!(
        saved(&seen),
        [pair("auto_review.models.full.model", "opus")]
    );
}

#[test]
fn a_number_shows_its_unit_after_it() {
    let (prw, _) = Watching::new();
    let mut harness = settings_window("fields-unit.json", Section::Reviews, prw);
    open_advanced(&mut harness);
    assert!(has(&harness, "(min)"));
}

#[test]
fn a_failed_read_says_why_and_retry_reads_again() {
    let (prw, seen) = Watching::new();
    let prw = prw.field_answers(vec![
        Err("prw serve is not running".into()),
        Ok(fields_world()),
    ]);
    let mut harness = settings_window("fields-failed.json", Section::General, prw);
    harness.get_by_label("prw serve is not running");
    harness.get_by_label("Retry").click();
    harness.run_steps(4);
    assert_eq!(reads(&seen), 2);
    assert!(has(&harness, "Title"));
}

#[test]
fn usage_keeps_resume_under_its_own_advanced_fold_closed_at_first() {
    let (prw, seen) = Watching::new();
    let mut harness = window("fields-usage-resume.json", prw);
    harness.state_mut().close_pane(Pane::List);
    harness.state_mut().close_pane(Pane::Detail);
    harness.state_mut().focus_pane(Pane::Usage);
    harness.run_steps(6);
    assert!(harness
        .query_by_role_and_label(Role::CheckBox, "Resume")
        .is_none());
    harness
        .get_all_by_label("Advanced")
        .last()
        .expect("the fold")
        .scroll_to_me();
    harness.run_steps(3);
    press_advanced(&mut harness);
    harness
        .get_by_role_and_label(Role::CheckBox, "Resume")
        .scroll_to_me();
    harness.run_steps(3);
    harness
        .get_by_role_and_label(Role::CheckBox, "Resume")
        .click();
    harness.run_steps(4);
    assert_eq!(saved(&seen), [pair("usage.resume", "false")]);
    assert!(usage_world().limits.resume);
}

#[test]
fn model_per_review_opens_reviews_with_its_advanced_fold_open() {
    let (prw, _) = Watching::new();
    let mut harness = window("fields-model-per-review.json", prw);
    harness.state_mut().close_pane(Pane::List);
    harness.state_mut().close_pane(Pane::Detail);
    harness.state_mut().focus_pane(Pane::Usage);
    harness.run_steps(6);
    harness.get_by_label("Model per review ›").scroll_to_me();
    harness.run_steps(3);
    harness.get_by_label("Model per review ›").click();
    harness.run_steps(8);
    assert_eq!(harness.state().state.settings.section, Section::Reviews);
    harness.get_by_label("Model per kind of session");
}
