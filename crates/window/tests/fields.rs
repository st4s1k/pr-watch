use crate::common;

use common::watching::{fields_with, fields_world, usage_world, window, Seen, Watching};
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
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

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

fn shown(harness: &Harness<'static, App>, name: &str) -> String {
    harness
        .get_by_role_and_label(Role::ComboBox, name)
        .accesskit_node()
        .value()
        .unwrap_or_default()
        .clone()
}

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

fn open_advanced(harness: &mut Harness<'static, App>) {
    press_advanced(harness);
}

fn press_advanced(harness: &mut Harness<'static, App>) {
    harness
        .get_all_by_label("Advanced")
        .last()
        .expect("the fold")
        .click();
    harness.run_steps(3);
}

fn has(harness: &Harness<'static, App>, name: &str) -> bool {
    harness.query_all_by_label(name).next().is_some()
}

#[test]
fn the_world_parses_into_sections_of_settings_with_their_parts_kinds_and_choices() {
    let fields = fields_world();
    let folder = fields
        .section("tickets")
        .iter()
        .find(|s| s.name == "Tickets folder")
        .expect("tickets folder");
    let part = &folder.parts[0];
    assert_eq!(
        (part.kind, part.value.as_str(), part.default.as_str()),
        (FieldKind::Text, "", "~/tickets")
    );
    let check = &fields.section("general")[0].parts[0];
    assert_eq!(check.kind, FieldKind::Time);
    assert_eq!(check.value, "300");
    assert_eq!(check.choices[0], ["0", "Manual"]);
    let hours = &fields
        .section("general")
        .iter()
        .find(|s| s.name == "Working hours")
        .expect("working hours")
        .parts;
    assert_eq!(
        hours.iter().map(|p| p.kind).collect::<Vec<_>>(),
        [FieldKind::Switch, FieldKind::Clock, FieldKind::Clock]
    );
    assert!(hours.iter().all(|p| p.live), "the world has the hours on");
    assert_eq!(fields.section("nowhere"), []);
    assert_eq!(
        fields
            .part("auto_review.models.full.model")
            .map(|p| p.value.as_str()),
        Some("sonnet")
    );
}

#[test]
fn a_kind_the_window_does_not_know_reads_as_other_and_a_null_as_its_default() {
    let fields: Fields = serde_json::from_str(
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

#[cfg(feature = "plus")]
#[test]
fn every_section_the_page_has_is_listed_and_each_one_draws_its_settings() {
    assert_eq!(Section::ALL.len(), 8);
    assert_eq!(Section::BASE.len(), 6);
    for (section, name) in [
        (Section::General, "Check PRs every"),
        (Section::General, "Merged PRs stay for"),
        (Section::General, "Update from branch"),
        (Section::Reviews, "Auto review"),
        (Section::Reviews, "What a review may do"),
        (Section::MyPrs, "Auto-fix"),
        (Section::MyPrs, "Merge my PRs with"),
        (Section::Tickets, "Sessions at once"),
    ] {
        let (prw, _) = Watching::new();
        let mut harness = settings_window("fields-each.json", section, prw);
        if matches!(
            name,
            "Merged PRs stay for" | "Update from branch" | "Sessions at once"
        ) {
            open_advanced(&mut harness);
        }
        harness.run_steps(2);
        assert!(has(&harness, name), "{name}");
    }
    let (prw, _) = Watching::new();
    let harness = settings_window("fields-index.json", Section::General, prw);
    for label in [
        "General",
        "Accounts",
        "Repos & rules",
        "Reviews",
        "My PRs",
        "Tickets",
        "AI provider",
        "Shortcuts",
    ] {
        assert!(has(&harness, label), "{label}");
    }
    assert!(!has(&harness, "Credentials"));
    assert!(!has(&harness, "Keys"));
}

struct Pointer {
    line: usize,
    arrow: char,
    target: String,
}

impl Pointer {
    fn all(text: &str) -> Vec<Pointer> {
        let text = text.replace(r"\u{203a}", "›").replace(r"\u{2192}", "→");
        text.match_indices("Settings")
            .filter(|(at, _)| !text[..*at].ends_with("System "))
            .filter_map(|(at, word)| {
                let mut after = Self::unwrapped(&text[at + word.len()..]).chars();
                let arrow = after.next().filter(|sign| matches!(sign, '›' | '→'))?;
                let target = Self::unwrapped(after.as_str());
                Some(Pointer {
                    line: text[..at].matches('\n').count() + 1,
                    arrow,
                    target: target.lines().next().unwrap_or_default().to_string(),
                })
            })
            .collect()
    }

    fn unwrapped(text: &str) -> &str {
        text.trim_start_matches(|sign: char| sign.is_whitespace() || sign == '\\')
    }

    fn names_a_section(&self) -> bool {
        self.arrow == '›'
            && Section::ALL.iter().any(|section| {
                self.target
                    .strip_prefix(section.label())
                    .is_some_and(|rest| !rest.starts_with(char::is_alphanumeric))
            })
    }
}

fn shipped_sources(folder: &Path, found: &mut Vec<PathBuf>) {
    for entry in std::fs::read_dir(folder).unwrap() {
        let path = entry.unwrap().path();
        let name = path.file_name().unwrap();
        if path.is_dir() {
            if name != "tests" {
                shipped_sources(&path, found);
            }
        } else if name != "tests.rs" && path.extension().is_some_and(|kind| kind == "rs") {
            found.push(path);
        }
    }
}

#[test]
fn every_hint_that_sends_you_to_settings_names_a_section_that_is_there() {
    let crates = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let mut files = Vec::new();
    for parent in [crates.clone(), crates.join("features")] {
        for entry in std::fs::read_dir(parent).unwrap() {
            let sources = entry.unwrap().path().join("src");
            if sources.is_dir() {
                shipped_sources(&sources, &mut files);
            }
        }
    }
    let mut right = 0;
    let mut wrong = Vec::new();
    for file in &files {
        for pointer in Pointer::all(&std::fs::read_to_string(file).unwrap()) {
            if pointer.names_a_section() {
                right += 1;
            } else {
                wrong.push(format!(
                    "{}:{}: Settings {} {}",
                    file.strip_prefix(&crates).unwrap().display(),
                    pointer.line,
                    pointer.arrow,
                    pointer.target
                ));
            }
        }
    }
    assert!(
        wrong.is_empty(),
        "{} hints name no section of Settings:\n{}",
        wrong.len(),
        wrong.join("\n")
    );
    assert!(right > 0, "no hint was found in {} files", files.len());
}

#[test]
fn a_hint_is_right_only_with_the_name_of_a_section_after_its_arrow() {
    let planted = [
        "Paste a token in Settings › Accounts.",
        "Turn it on in System Settings → General → Login Items.",
        "Paste a token in Settings › Jira.",
        "Pick it in Settings → Reviews.",
        r"Pick it in Settings \u{203a} My PRs.",
        r"Pick it in Settings \u{2192} Rules.",
        "Look in Settings \\\n    › Reviewsheet.",
        "Settings changed",
    ]
    .join("\n");
    let found: Vec<(usize, bool)> = Pointer::all(&planted)
        .iter()
        .map(|pointer| (pointer.line, pointer.names_a_section()))
        .collect();
    assert_eq!(
        found,
        [
            (1, true),
            (3, false),
            (4, false),
            (5, true),
            (6, false),
            (7, false)
        ]
    );
}

#[test]
fn a_switch_saves_its_key_at_once_and_shows_what_was_picked_until_prw_answers() {
    let (prw, seen) = Watching::new();
    let mut harness = settings_window("fields-switch.json", Section::MyPrs, prw);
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
    let mut harness = settings_window("fields-switch-refused.json", Section::MyPrs, prw);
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

#[cfg(feature = "plus")]
#[test]
fn a_list_saves_the_value_of_the_pick_and_shows_what_prw_gave() {
    let (prw, seen) = Watching::new();
    let mut harness = settings_window("fields-pick.json", Section::MyPrs, prw);
    assert_eq!(shown(&harness, "Merge my PRs with"), "Squash");
    pick(&mut harness, "Merge my PRs with", "Rebase");
    assert_eq!(saved(&seen), [pair("auto_merge.method", "rebase")]);
}

fn my_prs_with(key: &str, value: &str) -> (Harness<'static, App>, Arc<Mutex<Seen>>) {
    let (prw, seen) = Watching::new();
    let prw = prw.field_answers(vec![Ok(fields_with(key, value))]);
    let name = format!("fields-turn-on-{key}-{value}.json");
    (settings_window(&name, Section::MyPrs, prw), seen)
}

fn click_box(harness: &mut Harness<'static, App>, name: &str) {
    harness.get_by_role_and_label(Role::CheckBox, name).click();
    harness.run_steps(4);
}

fn click_name(harness: &mut Harness<'static, App>, name: &str) {
    harness
        .get_all_by_role(Role::Label)
        .find(|node| node.accesskit_node().value().as_deref() == Some(name))
        .expect("the row's label")
        .click();
    harness.run_steps(4);
}

fn is_on(harness: &Harness<'static, App>, name: &str) -> bool {
    harness
        .get_by_role_and_label(Role::CheckBox, name)
        .accesskit_node()
        .toggled()
        == Some(eframe::egui::accesskit::Toggled::True)
}

fn answer(harness: &mut Harness<'static, App>, words: &str) {
    harness.get_by_role_and_label(Role::Button, words).click();
    harness.run_steps(4);
}

fn turning_on_asks_first(
    name: &str,
    key: &str,
    title: &str,
    click: fn(&mut Harness<'static, App>, &str),
) {
    let (mut harness, seen) = my_prs_with(key, "false");
    click(&mut harness, name);
    assert!(has(&harness, title), "the question shows");
    assert_eq!(saved(&seen), [], "nothing is saved before the answer");

    answer(&mut harness, "Cancel");
    assert!(!has(&harness, title), "Cancel closes the question");
    assert!(!is_on(&harness, name), "the box stays off");
    assert_eq!(saved(&seen), []);

    click(&mut harness, name);
    harness.key_press(Key::Escape);
    harness.run_steps(4);
    assert!(!has(&harness, title), "Escape closes the question");
    assert_eq!(saved(&seen), []);

    click(&mut harness, name);
    answer(&mut harness, "Turn on");
    assert!(!has(&harness, title), "the yes closes the question");
    assert_eq!(saved(&seen), [pair(key, "true")]);
}

#[cfg(feature = "plus")]
#[test]
fn turning_on_auto_merge_by_its_box_asks_first() {
    turning_on_asks_first(
        "Auto-merge",
        "auto_merge.on",
        "Turn on Auto-merge?",
        click_box,
    );
}

#[cfg(feature = "plus")]
#[test]
fn turning_on_auto_merge_by_its_label_asks_first() {
    turning_on_asks_first(
        "Auto-merge",
        "auto_merge.on",
        "Turn on Auto-merge?",
        click_name,
    );
}

#[cfg(feature = "plus")]
#[test]
fn turning_on_auto_rebase_asks_first() {
    turning_on_asks_first(
        "Auto-rebase",
        "auto_rebase.on",
        "Turn on Auto-rebase?",
        click_box,
    );
}

#[cfg(feature = "plus")]
#[test]
fn turning_auto_merge_off_saves_at_once() {
    let (mut harness, seen) = my_prs_with("auto_merge.on", "true");
    click_box(&mut harness, "Auto-merge");
    assert_eq!(saved(&seen), [pair("auto_merge.on", "false")]);
    assert!(!has(&harness, "Turn on Auto-merge?"));
}

#[cfg(feature = "plus")]
#[test]
fn a_switch_that_does_not_act_by_itself_saves_at_once_both_ways() {
    for (before, after) in [("false", "true"), ("true", "false")] {
        let (mut harness, seen) = my_prs_with("auto_fix.on", before);
        click_box(&mut harness, "Auto-fix");
        assert_eq!(saved(&seen), [pair("auto_fix.on", after)]);
        assert!(!has(&harness, "Turn on"));
    }
}

#[test]
fn an_interval_lists_its_presets_and_saves_the_seconds_of_the_one_picked() {
    let (prw, seen) = Watching::new();
    let mut harness = settings_window("fields-time.json", Section::General, prw);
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
    harness
        .get_by_role_and_label(Role::TextInput, "Keep logs for")
        .scroll_to_me();
    harness.run_steps(3);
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
    open_advanced(&mut harness);
    let branch = harness.get_by_role_and_label(Role::TextInput, "Update from branch");
    branch.click();
    harness.key_press(Key::Enter);
    harness.run_steps(4);
    assert_eq!(saved(&seen), []);
}

#[test]
fn the_hours_are_greyed_while_their_switch_is_off() {
    let mut fields = fields_world();
    for setting in fields.sections.get_mut("general").unwrap() {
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
        Section::General,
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
    let on = settings_window("fields-gated-on.json", Section::General, Watching::new().0);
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
fn the_model_of_each_kind_of_session_is_a_pair_of_lists_under_ai_provider_model_per_kind() {
    let (prw, seen) = Watching::new();
    let mut harness = settings_window("fields-models.json", Section::Claude, prw);
    assert!(harness
        .query_by_label("Full review of others' PRs")
        .is_none());
    harness.get_by_label("Model per kind").click();
    harness.run_steps(3);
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
    let mut harness = settings_window("fields-failed.json", Section::Reviews, prw);
    harness.get_by_label("prw serve is not running");
    harness.get_by_label("Retry").click();
    harness.run_steps(4);
    assert_eq!(reads(&seen), 2);
    assert!(has(&harness, "Auto review"));
}

#[test]
fn a_failed_read_in_general_says_why_and_retry_reads_again() {
    let (prw, seen) = Watching::new();
    let prw = prw.field_answers(vec![
        Err("prw serve is not running".into()),
        Ok(fields_world()),
    ]);
    let mut harness = settings_window("fields-failed-general.json", Section::General, prw);
    harness.get_by_label("prw serve is not running");
    harness.get_by_label("Retry").click();
    harness.run_steps(4);
    assert_eq!(reads(&seen), 2);
    assert!(has(&harness, "Check PRs every"));
}

#[test]
fn usage_keeps_resume_in_its_pace_gate_grid() {
    let (prw, seen) = Watching::new();
    let mut harness = window("fields-usage-resume.json", prw);
    harness.state_mut().close_pane(Pane::List);
    harness.state_mut().close_pane(Pane::Detail);
    harness.state_mut().focus_pane(Pane::Usage);
    harness.run_steps(6);
    harness
        .get_by_role_and_label(Role::Switch, "Resume")
        .scroll_to_me();
    harness.run_steps(3);
    harness
        .get_by_role_and_label(Role::Switch, "Resume")
        .click();
    harness.run_steps(4);
    assert_eq!(saved(&seen), [pair("usage.resume", "false")]);
    assert!(usage_world().limits.resume);
}

#[test]
fn model_per_review_opens_ai_provider_with_model_per_kind_fold_open() {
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
    assert_eq!(harness.state().state.settings.section, Section::Claude);
    assert!(harness
        .state()
        .state
        .folds
        .open(&Folds::named("claude", "Model per kind"), false));
    assert!(has(&harness, "Full review of others' PRs"));
}

#[test]
fn two_column_rows_right_align_controls_without_overlap() {
    let (prw, _) = Watching::new();
    let harness = settings_window("fields-layout.json", Section::Reviews, prw);
    let label_rect = harness
        .get_by_role_and_label(Role::Label, "Auto review")
        .rect();
    let switch_rect = harness
        .get_by_role_and_label(Role::CheckBox, "Auto review")
        .rect();
    assert!(
        switch_rect.left() >= label_rect.right(),
        "switch {switch_rect:?} overlaps label {label_rect:?}"
    );
    let approve_rect = harness
        .get_by_role_and_label(Role::CheckBox, "Approve when clear")
        .rect();
    assert!(
        (switch_rect.right() - approve_rect.right()).abs() <= 2.0,
        "switches not right-aligned: {switch_rect:?} vs {approve_rect:?}"
    );
}

#[cfg(feature = "plus")]
#[test]
fn tickets_shows_everyday_switches_above_folded_jira_moves() {
    let (prw, _) = Watching::new();
    let mut harness = settings_window("fields-tickets.json", Section::Tickets, prw);
    let plan = harness.get_by_label("Plan by itself").rect();
    let build = harness.get_by_label("Build by itself").rect();
    let full = harness.get_by_label("Fully automatic").rect();
    let moves_fold = harness.get_by_label("Jira moves · 5 steps").rect();
    assert!(plan.bottom() < build.top());
    assert!(build.bottom() < full.top());
    assert!(full.bottom() < moves_fold.top());
    assert!(harness.query_by_label("Read again").is_none());
    harness.get_by_label("Jira moves · 5 steps").click();
    harness.run_steps(4);
    assert!(has(&harness, "Read again"));
}

#[cfg(feature = "plus")]
#[test]
fn ai_provider_shows_your_instructions_top_level_and_folds_models_and_skills_hooks() {
    let (prw, _) = Watching::new();
    let mut harness = settings_window("fields-claude.json", Section::Claude, prw);
    assert!(has(&harness, "Your instructions"));
    assert!(has(&harness, "Model per kind"));
    assert!(has(&harness, "Skills & hooks"));
    assert!(harness
        .query_by_label("Full review of others' PRs")
        .is_none());
    assert!(harness.query_by_label("Review skills").is_none());
    harness.get_by_label("Skills & hooks").click();
    harness.run_steps(4);
    assert!(has(&harness, "Review skills"));
    assert!(has(&harness, "Permission rules"));
}

#[test]
fn a_typed_working_hour_is_saved_when_you_leave_for_another_section() {
    let (prw, seen) = Watching::new();
    let mut harness = settings_window("fields-hours-leave.json", Section::General, prw);
    harness
        .get_by_role_and_label(Role::TextInput, "From")
        .scroll_to_me();
    harness.run_steps(3);
    let from = harness.get_by_role_and_label(Role::TextInput, "From");
    from.click();
    from.type_text("x");
    harness.run_steps(2);
    let typed = harness
        .state()
        .state
        .settings
        .drafts
        .get("working_hours.from")
        .cloned();
    assert!(
        typed.as_deref().is_some_and(|v| v.contains('x')),
        "typed: {typed:?}"
    );
    harness
        .get_by_role_and_label(Role::Button, "Accounts")
        .click();
    harness.run_steps(6);
    let sent = saved(&seen);
    assert!(
        sent.iter()
            .any(|(key, value)| key == "working_hours.from" && value.contains('x')),
        "the typed hour is saved, sent: {sent:?}"
    );
}

#[test]
fn a_typed_working_hour_is_saved_once_when_settings_pane_closes() {
    let (prw, seen) = Watching::new();
    let mut harness = settings_window("fields-hours-close.json", Section::General, prw);
    harness
        .get_by_role_and_label(Role::TextInput, "From")
        .scroll_to_me();
    harness.run_steps(3);
    let from = harness.get_by_role_and_label(Role::TextInput, "From");
    from.click();
    from.type_text("x");
    harness.run_steps(2);
    harness.state_mut().close_pane(Pane::Settings);
    harness.run_steps(6);
    let sent = saved(&seen);
    assert_eq!(sent.len(), 1, "sent once: {sent:?}");
    assert_eq!(sent[0].0, "working_hours.from");
    assert!(sent[0].1.contains('x'));
}

#[test]
fn a_typed_working_hour_is_saved_once_when_the_window_hides() {
    let (prw, seen) = Watching::new();
    let mut harness = settings_window("fields-hours-hide.json", Section::General, prw);
    harness
        .get_by_role_and_label(Role::TextInput, "From")
        .scroll_to_me();
    harness.run_steps(3);
    let from = harness.get_by_role_and_label(Role::TextInput, "From");
    from.click();
    from.type_text("x");
    harness.run_steps(2);
    harness
        .input_mut()
        .viewports
        .entry(eframe::egui::ViewportId::ROOT)
        .or_default()
        .events
        .push(eframe::egui::ViewportEvent::Close);
    harness.run_steps(6);
    let sent = saved(&seen);
    assert_eq!(sent.len(), 1, "sent once: {sent:?}");
    assert_eq!(sent[0].0, "working_hours.from");
    assert!(sent[0].1.contains('x'));
}

#[test]
fn an_unchanged_working_hour_draft_is_not_sent_on_section_switch() {
    let (prw, seen) = Watching::new();
    let mut harness = settings_window("fields-hours-same.json", Section::General, prw);
    harness
        .get_by_role_and_label(Role::TextInput, "From")
        .scroll_to_me();
    harness.run_steps(3);
    let from = harness.get_by_role_and_label(Role::TextInput, "From");
    from.click();
    harness.run_steps(2);
    harness
        .get_by_role_and_label(Role::Button, "Accounts")
        .click();
    harness.run_steps(6);
    assert_eq!(saved(&seen), Vec::<(String, String)>::new());
}

#[test]
fn pressing_escape_discards_a_typed_working_hour_and_switching_sends_nothing() {
    let (prw, seen) = Watching::new();
    let mut harness = settings_window("fields-hours-esc.json", Section::General, prw);
    harness
        .get_by_role_and_label(Role::TextInput, "From")
        .scroll_to_me();
    harness.run_steps(3);
    let from = harness.get_by_role_and_label(Role::TextInput, "From");
    from.click();
    from.type_text("x");
    harness.run_steps(2);
    harness.key_press(eframe::egui::Key::Escape);
    harness.run_steps(6);
    assert_eq!(saved(&seen), Vec::<(String, String)>::new());
}

#[test]
fn saved_provider_rules_with_one_unreadable_rule_still_show_the_good_one() {
    let mut state = prw_window::settings::SettingsState::new();
    state.fields.answer = Some(Arc::new(fields_world()));
    state.fields.patch(
        "sessions.provider_rules",
        r#"[{"session":"review","cli":"agy","effort":3},{"session":"build","cli":"agy"}]"#,
    );
    assert!(prw_window::providerrules::ProviderRulesSection::has_rules(
        &state
    ));
}

#[test]
fn a_second_provider_rule_change_made_while_the_first_saves_is_saved_too() {
    let (prw, seen) = Watching::new();
    let mut state = prw_window::settings::SettingsState::new();
    state.fields.answer = Some(Arc::new(fields_world()));
    let key = "sessions.provider_rules";
    let first = r#"[{"session":"review","cli":"agy","model":"","effort":""}]"#;
    let second = r#"[{"session":"review","cli":"agy","model":"","effort":"high"}]"#;
    for value in [first, second] {
        state.drafts.insert(key.into(), value.into());
        state.send(
            prw_window::settings::SettingsAsk::Set {
                key: key.into(),
                value: value.into(),
            },
            &prw,
        );
    }
    state.poll(&prw, 0.0);
    assert_eq!(state.fields.value(key), Some(first));
    state.poll(&prw, 0.1);
    assert_eq!(saved(&seen), [pair(key, first), pair(key, second)]);
    assert_eq!(state.fields.value(key), Some(second));
}

#[test]
fn three_provider_rule_changes_while_the_first_saves_send_first_and_third() {
    let (prw, seen) = Watching::new();
    let mut state = prw_window::settings::SettingsState::new();
    state.fields.answer = Some(Arc::new(fields_world()));
    let key = "sessions.provider_rules";
    let first = r#"[{"session":"review","cli":"agy","model":"","effort":""}]"#;
    let second = r#"[{"session":"review","cli":"agy","model":"","effort":"medium"}]"#;
    let third = r#"[{"session":"review","cli":"agy","model":"","effort":"high"}]"#;
    for value in [first, second, third] {
        state.drafts.insert(key.into(), value.into());
        state.send(
            prw_window::settings::SettingsAsk::Set {
                key: key.into(),
                value: value.into(),
            },
            &prw,
        );
    }
    state.poll(&prw, 0.0);
    state.poll(&prw, 0.1);
    assert_eq!(state.fields.value(key), Some(third));
    state.poll(&prw, 0.2);
    assert_eq!(saved(&seen), [pair(key, first), pair(key, third)]);
}

#[test]
fn working_hours_from_label_and_field_text_share_one_top_edge() {
    fn collect_texts(
        shape: &eframe::egui::epaint::Shape,
        out: &mut Vec<(String, eframe::egui::Rect)>,
    ) {
        match shape {
            eframe::egui::epaint::Shape::Vec(items) => {
                for item in items {
                    collect_texts(item, out);
                }
            }
            eframe::egui::epaint::Shape::Text(text) => {
                out.push((text.galley.text().to_owned(), text.visual_bounding_rect()));
            }
            _ => {}
        }
    }
    let harness = settings_window(
        "fields-from-align.json",
        Section::General,
        Watching::new().0,
    );
    let from_rect = harness
        .get_by_role_and_label(Role::TextInput, "From")
        .rect();
    let mut texts = Vec::new();
    for clipped in &harness.output().shapes {
        collect_texts(&clipped.shape, &mut texts);
    }
    let label_top = texts
        .iter()
        .find(|(words, rect)| {
            words == "From"
                && (rect.center().y - from_rect.center().y).abs() < 12.0
                && rect.right() <= from_rect.left() + 4.0
        })
        .map(|(_, rect)| rect.top())
        .expect("From label is painted beside the From field");
    let field_top = texts
        .iter()
        .find(|(words, rect)| words == "08:00" && from_rect.expand(4.0).contains(rect.center()))
        .map(|(_, rect)| rect.top())
        .expect("08:00 is painted inside the From field");
    let offset = field_top - label_top;
    assert!(
        offset.abs() <= 0.5,
        "From label top {label_top:.2} vs 08:00 top {field_top:.2} (offset {offset:.2} px)"
    );
}

#[cfg(feature = "plus")]
#[test]
fn model_per_kind_shows_executor_beside_effort_only_on_orchestrator_rows_and_saves_pick() {
    let mut fields = fields_world();
    let claude = fields.sections.get_mut("claude").unwrap();
    let building = claude
        .iter_mut()
        .find(|s| s.name == "Building a ticket")
        .expect("Building a ticket row");
    building.parts = vec![
        prw_window::fields::FieldPart {
            key: "auto_review.models.building.model".into(),
            label: "Model".into(),
            kind: FieldKind::Pick,
            value: "gemini-pro-orchestrator-neon".into(),
            default: "gemini-pro-orchestrator-neon".into(),
            live: true,
            choices: vec![
                ["gemini-4-neon".into(), "Gemini Neon".into()],
                [
                    "gemini-pro-orchestrator-neon".into(),
                    "Orchestrator (Neon)".into(),
                ],
            ],
        },
        prw_window::fields::FieldPart {
            key: "auto_review.models.building.effort".into(),
            label: "Effort".into(),
            kind: FieldKind::Pick,
            value: "high".into(),
            default: "high".into(),
            live: true,
            choices: vec![
                ["low".into(), "Low".into()],
                ["medium".into(), "Medium".into()],
                ["high".into(), "High".into()],
                ["xhigh".into(), "Extra high".into()],
            ],
        },
        prw_window::fields::FieldPart {
            key: "auto_review.models.building.executor".into(),
            label: "Executor".into(),
            kind: FieldKind::Pick,
            value: "gemini-4-hydrogen".into(),
            default: "gemini-4-hydrogen".into(),
            live: true,
            choices: vec![
                ["gemini-4-neon".into(), "Gemini Neon".into()],
                ["gemini-helium".into(), "Gemini Helium".into()],
                ["gemini-4-hydrogen".into(), "Gemini Hydrogen".into()],
                ["claude-opus-5-5".into(), "Claude Opus 5.5".into()],
            ],
        },
    ];
    let (prw, seen) = Watching::new();
    let mut harness = settings_window(
        "fields-model-executor.json",
        Section::Claude,
        prw.field_answers(vec![Ok(fields)]),
    );
    harness.get_by_label("Model per kind").click();
    harness.run_steps(4);

    assert!(harness
        .query_by_role_and_label(Role::ComboBox, "Full review of others' PRs, Executor")
        .is_none());
    let effort_rect = harness
        .get_by_role_and_label(Role::ComboBox, "Building a ticket, Effort")
        .rect();
    let exec_rect = harness
        .get_by_role_and_label(Role::ComboBox, "Building a ticket, Executor")
        .rect();
    assert!(
        exec_rect.left() > effort_rect.right(),
        "Executor ({exec_rect:?}) must sit right beside Effort ({effort_rect:?})"
    );
    assert_eq!(
        shown(&harness, "Building a ticket, Executor"),
        "Gemini Hydrogen"
    );

    pick(&mut harness, "Building a ticket, Executor", "Gemini Helium");
    assert_eq!(
        saved(&seen),
        [pair(
            "auto_review.models.building.executor",
            "gemini-helium"
        )]
    );
}

#[test]
fn auto_pick_renders_in_model_per_kind_header_and_disables_when_signed_out() {
    let mut signed_out = common::watching::accounts_world();
    signed_out.provider.claude.signed_in = false;
    signed_out.provider.claude.why = "Not signed in".into();
    signed_out.provider.agy = None;

    let (prw, _) = Watching::new();
    let harness = settings_window(
        "fields-autopick-disabled.json",
        Section::Claude,
        prw.with_accounts(signed_out),
    );
    let btn = harness.get_by_role_and_label(Role::Button, "Auto-pick");
    assert!(
        btn.accesskit_node().is_disabled(),
        "Auto-pick is disabled when no AI provider is signed in"
    );

    let (prw, _) = Watching::new();
    let harness = settings_window(
        "fields-autopick-enabled.json",
        Section::Claude,
        prw.with_accounts(common::watching::accounts_world()),
    );
    let fold_rect = harness.get_by_label("Model per kind").rect();
    let btn = harness.get_by_role_and_label(Role::Button, "Auto-pick");
    assert!(!btn.accesskit_node().is_disabled());
    assert!(
        btn.rect().left() >= fold_rect.right(),
        "Auto-pick ({:?}) sits beside Model per kind ({:?}) without overlap",
        btn.rect(),
        fold_rect
    );
}

#[test]
fn auto_pick_runs_async_shows_summary_and_undo_restores_snapshot() {
    let snapshot = prw_answers::settings::ModelsSnapshot {
        cli: "claude".into(),
        slots: std::collections::BTreeMap::from([(
            "full".into(),
            Some(serde_json::json!({"model": "sonnet", "effort": "high"})),
        )]),
    };
    let updated_fields = fields_with("auto_review.models.full.model", "opus");
    let restored_fields = fields_with("auto_review.models.full.model", "sonnet");
    let (prw, seen) = Watching::new();
    let mut harness = settings_window(
        "fields-autopick-flow.json",
        Section::Claude,
        prw.with_accounts(common::watching::accounts_world())
            .holding_auto_pick()
            .field_answers(vec![
                Ok(fields_world()),
                Ok(updated_fields),
                Ok(restored_fields),
            ]),
    );

    harness
        .get_by_role_and_label(Role::Button, "Auto-pick")
        .click();
    harness.run_steps(3);
    assert_eq!(seen.lock().unwrap().auto_pick_calls, 1);

    let picking = harness.get_by_role_and_label(Role::Button, "Picking\u{2026}");
    assert!(
        picking.accesskit_node().is_disabled(),
        "Picking button is disabled while pending"
    );

    harness.get_by_label("Model per kind").click();
    harness.run_steps(3);
    assert!(
        has(&harness, "Full review of others' PRs"),
        "rest of Settings stays interactive while Auto-pick runs"
    );

    let tx = seen
        .lock()
        .unwrap()
        .held_auto_pick
        .pop()
        .expect("pending auto-pick sender");
    tx.send(Ok(prw_answers::settings::AutoPickResult {
        cli: "claude".into(),
        cli_name: "Claude Code".into(),
        updated: 3,
        summary: "Updated 3 model slots for Claude Code.".into(),
        snapshot: snapshot.clone(),
    }))
    .unwrap();
    harness.run_steps(5);

    harness.get_by_label("Updated 3 model slots for Claude Code.");
    assert_eq!(
        shown(&harness, "Full review of others' PRs, Model"),
        "Opus",
        "fields refresh in place after Auto-pick succeeds"
    );

    harness.get_by_role_and_label(Role::Button, "Undo").click();
    harness.run_steps(5);

    assert_eq!(seen.lock().unwrap().restored, vec![snapshot]);
    assert!(
        harness
            .query_by_label("Updated 3 model slots for Claude Code.")
            .is_none(),
        "inline summary clears after Undo"
    );
    assert!(
        harness
            .query_by_role_and_label(Role::Button, "Undo")
            .is_none(),
        "Undo button clears after restore"
    );
    assert_eq!(
        shown(&harness, "Full review of others' PRs, Model"),
        "Sonnet",
        "fields refresh to restored values after Undo"
    );
}

#[test]
fn auto_pick_error_shows_red_message_and_keeps_prior_values() {
    let (prw, seen) = Watching::new();
    let mut harness = settings_window(
        "fields-autopick-error.json",
        Section::Claude,
        prw.with_accounts(common::watching::accounts_world())
            .auto_pick_answers(vec![Err("Unknown model for full: ghost".into())]),
    );
    harness.get_by_label("Model per kind").click();
    harness.run_steps(3);
    assert_eq!(
        shown(&harness, "Full review of others' PRs, Model"),
        "Sonnet"
    );

    harness
        .get_by_role_and_label(Role::Button, "Auto-pick")
        .click();
    harness.run_steps(4);

    assert_eq!(seen.lock().unwrap().auto_pick_calls, 1);
    harness.get_by_label("Unknown model for full: ghost");
    assert!(harness
        .query_by_role_and_label(Role::Button, "Undo")
        .is_none());
    assert_eq!(
        shown(&harness, "Full review of others' PRs, Model"),
        "Sonnet",
        "prior value stays intact after Auto-pick error"
    );
}
