use crate::common;

use crate::common::Told;
use common::watching::{window, Seen, Watching};
use eframe::egui::{Key, Role};
use egui_kittest::{
    kittest::{NodeT, Queryable},
    Harness,
};
use prw_window::app::App;
use prw_window::pane::Pane;
use prw_window::prw::CardAction;
use prw_window::repostool::ReposAnswer;
use prw_window::settings::{ReposTab, Section};
use serde_json::{json, Value};
use std::sync::{Arc, Mutex};

pub(crate) const ADDRESS: &str = "/api/settings/repos";

pub(crate) fn repos_window_tab(name: &str, tab: ReposTab, prw: Watching) -> Harness<'static, App> {
    let mut harness = window(name, prw);
    harness.state_mut().close_pane(Pane::List);
    harness.state_mut().close_pane(Pane::Detail);
    harness.state_mut().state.settings.section = Section::ReposRules;
    harness.state_mut().state.settings.repos_tab = tab;
    harness.state_mut().focus_pane(Pane::Settings);
    harness.run_steps(8);
    harness
}

fn repos_window(name: &str, prw: Watching) -> Harness<'static, App> {
    repos_window_tab(name, ReposTab::Repos, prw)
}

pub(crate) fn posts(seen: &Arc<Mutex<Seen>>) -> Vec<Value> {
    seen.lock()
        .unwrap()
        .tool_posts
        .iter()
        .filter(|(path, _)| path == ADDRESS)
        .map(|(_, body)| body.clone())
        .collect()
}

pub(crate) fn has(harness: &Harness<'static, App>, name: &str) -> bool {
    harness.query_all_by_label(name).next().is_some()
}

pub(crate) fn world() -> Value {
    serde_json::from_str(common::watching::REPOS_WORLD).unwrap()
}

pub(crate) fn refused(words: &str, errors: &Value) -> Told {
    Told {
        ok: false,
        body: json!({"ok": false, "message": words, "errors": errors, "view": world()}),
    }
}

pub(crate) fn kept(extra: &Value) -> Told {
    let mut body = json!({"ok": true, "message": "Saved.", "errors": {}, "view": world()});
    if let Some(more) = extra.as_object() {
        for (key, value) in more {
            body[key] = value.clone();
        }
    }
    Told { ok: true, body }
}

pub(crate) fn press(harness: &mut Harness<'static, App>, name: &str) {
    press_nth(harness, name, 0);
}

pub(crate) fn press_nth(harness: &mut Harness<'static, App>, name: &str, at: usize) {
    harness
        .get_all_by_label(name)
        .nth(at)
        .unwrap_or_else(|| panic!("no {name}"))
        .scroll_to_me();
    harness.run_steps(3);
    harness.get_all_by_label(name).nth(at).unwrap().click();
    harness.run_steps(4);
}

pub(crate) fn type_in(harness: &mut Harness<'static, App>, role: Role, name: &str, text: &str) {
    harness.get_by_role_and_label(role, name).scroll_to_me();
    harness.run_steps(3);
    let field = harness.get_by_role_and_label(role, name);
    field.click();
    field.type_text(text);
    harness.run_steps(2);
}

#[test]
fn the_repos_are_listed_with_their_auto_review_switch_and_the_count_and_read_once() {
    let (prw, seen) = Watching::new();
    let harness = repos_window("repos-list.json", prw);
    assert_eq!(
        seen.lock()
            .unwrap()
            .tool_reads
            .iter()
            .filter(|p| *p == ADDRESS)
            .count(),
        1
    );
    assert!(has(&harness, "2 watched"));
    assert_eq!(
        harness
            .get_by_role_and_label(Role::CheckBox, "Auto review acme/api")
            .accesskit_node()
            .toggled(),
        Some(eframe::egui::accesskit::Toggled::True)
    );
    assert_eq!(
        harness
            .get_by_role_and_label(Role::CheckBox, "Auto review acme/web")
            .accesskit_node()
            .toggled(),
        Some(eframe::egui::accesskit::Toggled::False)
    );
}

#[test]
fn a_repos_auto_review_switch_is_pressed_at_once_with_the_value_it_gives() {
    let (prw, seen) = Watching::new();
    let mut harness = repos_window("repos-switch.json", prw);
    harness
        .get_by_role_and_label(Role::CheckBox, "Auto review acme/web")
        .click();
    harness.run_steps(4);
    assert_eq!(
        posts(&seen),
        [json!({"do": "repo.set", "repo": "acme/web", "key": "auto_review", "value": "true"})]
    );
}

#[test]
fn a_repos_details_are_closed_at_first_and_a_typed_detail_is_kept_when_you_leave_it() {
    let (prw, seen) = Watching::new();
    let mut harness = repos_window("repos-details.json", prw);
    assert!(!has(&harness, "Short name"));
    press(&mut harness, "Details");
    assert!(has(&harness, "Local folder"));
    type_in(&mut harness, Role::TextInput, "Short name of acme/api", "x");
    harness.key_press(Key::Enter);
    harness.run_steps(4);
    assert_eq!(
        posts(&seen),
        [json!({"do": "repo.set", "repo": "acme/api", "key": "name", "value": "apix"})]
    );
}

#[test]
fn a_refused_detail_says_its_rule_under_the_repo_and_keeps_what_was_typed() {
    let (prw, _) = Watching::new();
    let prw = prw.tool_post_answers(
        ADDRESS,
        vec![refused(
            "short name must be unique, letters/digits/dashes",
            &json!({"repos.acme/api": "short name must be unique, letters/digits/dashes"}),
        )],
    );
    let mut harness = repos_window("repos-refused.json", prw);
    press(&mut harness, "Details");
    type_in(&mut harness, Role::TextInput, "Short name of acme/api", "!");
    harness.key_press(Key::Enter);
    harness.run_steps(4);
    assert!(has(
        &harness,
        "short name must be unique, letters/digits/dashes"
    ));
    harness.get_by_role_and_label(Role::TextInput, "Short name of acme/api");
}

#[test]
fn stop_watching_asks_first_and_cancel_sends_nothing() {
    let (prw, seen) = Watching::new();
    let mut harness = repos_window("repos-stop.json", prw);
    press(&mut harness, "Details");
    press(&mut harness, "Stop watching api");
    assert!(has(
        &harness,
        "Stop watching acme/api? Its PRs leave PR Watch."
    ));
    press(&mut harness, "Cancel");
    assert_eq!(posts(&seen), Vec::<serde_json::Value>::new());
    press(&mut harness, "Stop watching api");
    press(&mut harness, "Stop watching for good");
    assert_eq!(
        posts(&seen),
        [json!({"do": "repo.stop", "repo": "acme/api"})]
    );
}

#[test]
fn add_repo_opens_the_dialog_and_a_typed_owner_name_is_added_and_the_list_read_again() {
    let (prw, seen) = Watching::new();
    let mut harness = repos_window("repos-add.json", prw);
    press(&mut harness, "Pick from GitHub…");
    assert!(
        harness.state().state.add_repo.is_some(),
        "the Add repo dialog is open"
    );
    harness.state_mut().state.add_repo = None;
    harness.run_steps(2);
    type_in(
        &mut harness,
        Role::TextInput,
        "Add a repo: owner/name",
        "acme/new",
    );
    press(&mut harness, "Add");
    assert_eq!(seen.lock().unwrap().added, ["acme/new"]);
    assert_eq!(
        seen.lock()
            .unwrap()
            .tool_reads
            .iter()
            .filter(|p| *p == ADDRESS)
            .count(),
        2,
        "the list is read again after the add"
    );
}

#[test]
fn a_typed_repo_that_is_refused_says_why_under_the_box() {
    let (prw, _) = Watching::new();
    let prw = prw.add_answers(vec![Err("acme/nope is not a repo you can read".into())]);
    let mut harness = repos_window("repos-add-refused.json", prw);
    type_in(
        &mut harness,
        Role::TextInput,
        "Add a repo: owner/name",
        "acme/nope",
    );
    press(&mut harness, "Add");
    assert!(has(&harness, "acme/nope is not a repo you can read"));
}

#[test]
fn the_rules_stand_in_their_groups_each_as_a_sentence_with_what_the_check_found() {
    let (prw, _) = Watching::new();
    let harness = repos_window_tab("rules-list.json", ReposTab::Rules, prw);
    for title in ["Repo + author", "Authors", "Each repo"] {
        assert!(has(&harness, title), "{title}");
    }
    assert!(has(&harness, "wins over everything below"));
    harness.get_by_role_and_label(Role::ComboBox, "How PRs of rule 1 are reviewed");
    assert!(has(&harness, "Everyone"));
    assert!(has(&harness, "the fallback"));
    assert!(has(&harness, "Repos tab"));
}

#[test]
fn a_rules_level_is_picked_and_pressed_with_its_whole_row() {
    let (prw, seen) = Watching::new();
    let mut harness = repos_window_tab("rules-level.json", ReposTab::Rules, prw);
    let name = "How PRs of rule 1 are reviewed";
    harness
        .get_by_role_and_label(Role::ComboBox, name)
        .scroll_to_me();
    harness.run_steps(3);
    harness.get_by_role_and_label(Role::ComboBox, name).click();
    harness.run_steps(3);
    harness
        .get_by_role_and_label(Role::Button, "Comments only")
        .click();
    harness.run_steps(4);
    assert_eq!(
        posts(&seen),
        [
            json!({"do": "rule.save", "n": 0, "repo": "", "who": "dora", "level": "comments",
            "auto_approve": "", "suggest_conflicts": "", "investigate_checks": ""})
        ]
    );
}

#[test]
fn a_rule_moves_up_or_down_beside_its_own_kind_and_is_removed() {
    let (prw, seen) = Watching::new();
    let mut harness = repos_window_tab("rules-move.json", ReposTab::Rules, prw);
    press(&mut harness, "Down");
    press(&mut harness, "Up");
    press(&mut harness, "Remove rule 3");
    assert_eq!(
        posts(&seen),
        [
            json!({"do": "rule.move", "n": 0, "dir": "down"}),
            json!({"do": "rule.move", "n": 1, "dir": "up"}),
            json!({"do": "rule.drop", "n": 2}),
        ]
    );
}

#[cfg(feature = "plus")]
#[test]
fn a_new_rule_is_kept_once_it_says_where_and_what_and_a_refusal_says_why_under_its_row() {
    let (prw, seen) = Watching::new();
    let prw = prw.tool_post_answers(
        ADDRESS,
        vec![refused("rule 1: set what it changes (review level, approval or conflicts)", &json!({"rules.0": "rule 1: set what it changes (review level, approval or conflicts)"})), kept(&json!({}))],
    );
    let mut harness = repos_window_tab("rules-new.json", ReposTab::Rules, prw);
    press(&mut harness, "+ Add rule");
    type_in(
        &mut harness,
        Role::TextInput,
        "Author of the new rule",
        "erin",
    );
    harness.key_press(Key::Enter);
    harness.run_steps(4);
    assert!(has(
        &harness,
        "rule 1: set what it changes (review level, approval or conflicts)"
    ));
    let name = "How the new rule's PRs are reviewed";
    harness
        .get_by_role_and_label(Role::ComboBox, name)
        .scroll_to_me();
    harness.run_steps(3);
    harness.get_by_role_and_label(Role::ComboBox, name).click();
    harness.run_steps(3);
    harness
        .get_by_role_and_label(Role::Button, "Not reviewed")
        .click();
    harness.run_steps(4);
    let sent = posts(&seen);
    assert_eq!(sent.len(), 2);
    assert_eq!(sent[0]["do"], "rule.save");
    assert!(sent[0].get("n").is_none(), "a new rule has no place yet");
    assert_eq!(
        (sent[1]["who"].as_str(), sent[1]["level"].as_str()),
        (Some("erin"), Some("none"))
    );
    assert!(
        harness
            .query_by_label("rule 1: set what it changes (review level, approval or conflicts)")
            .is_none(),
        "the row is kept and the draft is gone"
    );
}

#[test]
fn the_effective_settings_show_each_repo_and_author_with_a_legend() {
    let (prw, _) = Watching::new();
    let mut harness = repos_window_tab("effective.json", ReposTab::Rules, prw);
    press(&mut harness, "Effective settings");
    assert!(has(&harness, "anyone else"));
    assert!(has(&harness, "Full review"));
    assert!(has(&harness, "Not reviewed"));
    assert!(has(&harness, "Comments only"));
}

#[test]
fn groups_list_their_logins_and_an_edited_one_is_pressed_with_its_old_and_new_name() {
    let (prw, seen) = Watching::new();
    let mut harness = repos_window_tab("groups-edit.json", ReposTab::GroupsPresets, prw);
    assert!(has(&harness, "ann, bob"));
    press(&mut harness, "Edit");
    type_in(
        &mut harness,
        Role::TextInput,
        "Add a GitHub login to this group",
        "cy",
    );
    harness.key_press(Key::Enter);
    harness.run_steps(3);
    press(&mut harness, "Remove repo acme/api");
    harness
        .get_by_role_and_label(Role::ComboBox, "Add a repo to this group")
        .click();
    harness.run_steps(3);
    harness
        .get_by_role_and_label(Role::Button, "acme/web")
        .click();
    harness.run_steps(3);
    press(&mut harness, "Default group");
    press(&mut harness, "Save group");
    assert_eq!(
        posts(&seen),
        [json!({"do": "group.save", "was": "core", "name": "core",
                "logins": ["ann", "bob", "cy"], "repos": ["acme/web"], "default": false})]
    );
}

#[test]
fn settings_groups_picture() {
    let Some(folder) = std::env::var_os("PRW_PICTURES") else {
        return;
    };
    let (prw, _) = Watching::new();
    let mut harness = repos_window_tab("groups-picture.json", ReposTab::GroupsPresets, prw);
    press(&mut harness, "Edit");
    harness.get_by_label("Save group").scroll_to_me();
    harness.run_steps(8);
    std::fs::create_dir_all(&folder).unwrap();
    harness
        .render()
        .unwrap()
        .save(std::path::Path::new(&folder).join("settings-groups.png"))
        .unwrap();
}

#[test]
fn a_group_is_removed_after_the_question_and_a_refusal_names_the_rule_that_holds_it() {
    let (prw, seen) = Watching::new();
    let prw = prw.tool_post_answers(
        ADDRESS,
        vec![refused(
            "rule 2: no group named core",
            &json!({"rules.2": "rule 2: no group named core"}),
        )],
    );
    let mut harness = repos_window_tab("groups-drop.json", ReposTab::GroupsPresets, prw);
    press(&mut harness, "Remove");
    press(&mut harness, "Cancel");
    assert_eq!(posts(&seen), Vec::<serde_json::Value>::new());
    press(&mut harness, "Remove");
    assert!(has(&harness, "Remove for good"), "asks again");
    press(&mut harness, "Remove for good");
    assert_eq!(posts(&seen), [json!({"do": "group.drop", "name": "core"})]);
    assert!(has(&harness, "rule 2: no group named core"));
}

#[test]
fn a_new_group_is_named_given_logins_and_saved() {
    let (prw, seen) = Watching::new();
    let mut harness = repos_window_tab("groups-new.json", ReposTab::GroupsPresets, prw);
    press(&mut harness, "+ Add group");
    type_in(&mut harness, Role::TextInput, "Group name", "web");
    type_in(
        &mut harness,
        Role::TextInput,
        "Add a GitHub login to this group",
        "@eve",
    );
    harness.key_press(Key::Enter);
    harness.run_steps(3);
    press(&mut harness, "Save group");
    assert_eq!(
        posts(&seen),
        [
            json!({"do": "group.save", "was": "", "name": "web", "logins": ["eve"],
            "repos": [], "default": false})
        ]
    );
}

#[test]
fn a_team_preset_is_used_edited_duplicated_and_removed_with_a_question_first() {
    let (prw, seen) = Watching::new();
    let mut harness = repos_window_tab("presets.json", ReposTab::GroupsPresets, prw);
    assert!(has(&harness, "Core"));
    assert!(has(&harness, "2 repos: api, web"));
    press(&mut harness, "Use");
    press_nth(&mut harness, "Edit", 1);
    press(&mut harness, "Duplicate");
    press_nth(&mut harness, "Remove", 1);
    press(&mut harness, "Cancel");
    press_nth(&mut harness, "Remove", 1);
    press(&mut harness, "Remove for good");
    assert_eq!(
        posts(&seen),
        [
            json!({"do": "preset.use", "title": "Core"}),
            json!({"do": "preset.open", "how": "edit", "title": "Core"}),
            json!({"do": "preset.open", "how": "copy", "title": "Core"}),
            json!({"do": "preset.delete", "title": "Core"}),
        ]
    );
}

#[test]
fn a_preset_editor_opens_with_the_fields_prw_gave_and_save_sends_them_back_with_a_refusal_under_its_field(
) {
    let (prw, seen) = Watching::new();
    let editor = json!({"heading": "New preset", "was": "", "base": "", "carry": "", "title": "", "host": "github.com",
        "jira_team": "", "hours_from": "", "hours_to": "", "check_interval": "", "repos": ""});
    let prw = prw.tool_post_answers(
        ADDRESS,
        vec![
            kept(&json!({"editor": editor})),
            refused("a title", &json!({"title": "give it a title"})),
        ],
    );
    let mut harness = repos_window_tab("preset-editor.json", ReposTab::GroupsPresets, prw);
    press(&mut harness, "+ Add preset");
    assert!(has(&harness, "New preset"), "the editor's heading");
    type_in(&mut harness, Role::TextInput, "Jira team", "Core");
    press(&mut harness, "Save preset");
    let sent = posts(&seen);
    assert_eq!(
        sent[0],
        json!({"do": "preset.open", "how": "blank", "title": ""})
    );
    assert_eq!(sent[1]["do"], "preset.save");
    assert_eq!(sent[1]["editor"]["jira_team"], "Core");
    assert_eq!(sent[1]["editor"]["host"], "github.com");
    assert!(has(&harness, "give it a title"));
    press(&mut harness, "Cancel");
    assert!(harness.query_by_label("give it a title").is_none());
}

fn opening_a_preset(name: &str, heading: &str, was: &str) -> Harness<'static, App> {
    let mut shown = world();
    shown["presets"]["items"] = json!([
        {"title": "First", "facts": "1 repo: api"},
        {"title": "Second", "facts": "1 repo: web"},
        {"title": "Third", "facts": "2 repos: api, web"},
    ]);
    let editor = json!({"heading": heading, "was": was, "title": was});
    let opened = kept(&json!({"editor": editor, "view": shown}));
    let (prw, _) = Watching::new();
    let prw = prw
        .tool_read_answers(
            ADDRESS,
            vec![Told {
                ok: true,
                body: shown,
            }],
        )
        .tool_post_answers(ADDRESS, vec![opened]);
    repos_window_tab(name, ReposTab::GroupsPresets, prw)
}

#[test]
fn an_edited_presets_editor_opens_in_its_place() {
    let mut harness = opening_a_preset("preset-place.json", "Edit Second", "Second");
    press_nth(&mut harness, "Edit", 2);
    let at = |name: &str| harness.get_by_label(name).rect();
    assert!(!has(&harness, "Second"), "the editor stands for its row");
    assert!(at("First").bottom() <= at("Edit Second").top());
    assert!(at("Save preset").bottom() <= at("Third").top());
}

#[test]
fn a_new_presets_editor_opens_under_the_list_and_over_its_links() {
    let mut harness = opening_a_preset("preset-new-place.json", "New preset", "");
    press(&mut harness, "+ Add preset");
    let at = |name: &str| harness.get_by_label(name).rect();
    assert!(at("Third").bottom() <= at("New preset").top());
    assert!(at("Save preset").bottom() <= at("+ Add preset").top());
}

fn three_references() -> Told {
    let mut view = world();
    let row = |name: &str, sha: &str| {
        json!({"name": name, "path": format!("/Users/me/Workspace/{name}"),
            "line": format!("fetched 26 min ago · main at {sha}"), "bad": false})
    };
    view["refs"]["rows"] = json!([
        row("acme-architecture", "9c0f2ac"),
        row("acme-platform", "93fdfc9"),
        {
            "name": "Architecture decisions",
            "path": "https://acme.atlassian.net/wiki/spaces/ENG/pages/123456",
            "line": "fetched 26 min ago · page version 12 of 2026-11-03",
            "bad": false
        },
        row("acme-ops", "3f91c2d"),
    ]);
    Told {
        ok: true,
        body: view,
    }
}

#[test]
fn a_reference_rows_cross_sends_refs_drop_for_that_folder_only() {
    let (prw, seen) = Watching::new();
    let prw = prw.tool_read_answers(ADDRESS, vec![three_references()]);
    let mut harness = repos_window("refs-drop.json", prw);
    press(&mut harness, "Reference repos");
    press(&mut harness, "Remove acme-platform");
    assert_eq!(
        posts(&seen),
        [json!({"do": "refs.drop", "folder": "/Users/me/Workspace/acme-platform"})]
    );
}

#[test]
fn a_refused_remove_of_a_reference_says_why() {
    let (prw, _) = Watching::new();
    let why = "Settings could not be saved";
    let prw = prw
        .tool_read_answers(ADDRESS, vec![three_references()])
        .tool_post_answers(ADDRESS, vec![refused(why, &json!({}))]);
    let mut harness = repos_window("refs-drop-refused.json", prw);
    press(&mut harness, "Reference repos");
    press(&mut harness, "Remove acme-platform");
    assert!(has(&harness, why));
}

#[test]
fn a_typed_folder_and_add_sends_refs_add_and_fetch_now_fetches() {
    let (prw, seen) = Watching::new();
    let mut harness = repos_window("refs-typed.json", prw);
    press(&mut harness, "Reference repos");
    assert!(has(&harness, "decisions"));
    assert!(has(&harness, "read at its latest main, fetched 14:02"));
    type_in(
        &mut harness,
        Role::TextInput,
        "Add a reference: folder or Confluence page",
        "~/work/contracts",
    );
    press_nth(&mut harness, "Add", 1);
    press(&mut harness, "Fetch now");
    assert_eq!(
        posts(&seen),
        [
            json!({"do": "refs.add", "folder": "~/work/contracts"}),
            json!({"do": "refs.fetch"})
        ]
    );
}

#[test]
fn a_cross_pressed_while_an_add_is_on_its_way_is_sent() {
    let (prw, seen) = Watching::new();
    let prw = prw
        .tool_read_answers(ADDRESS, vec![three_references()])
        .holding_tool_posts(ADDRESS);
    let mut harness = repos_window("refs-drop-during-add.json", prw);
    press(&mut harness, "Reference repos");
    type_in(
        &mut harness,
        Role::TextInput,
        "Add a reference: folder or Confluence page",
        "~/work/contracts",
    );
    press_nth(&mut harness, "Add", 1);
    press(&mut harness, "Remove acme-platform");
    assert_eq!(
        posts(&seen),
        [
            json!({"do": "refs.add", "folder": "~/work/contracts"}),
            json!({"do": "refs.drop", "folder": "/Users/me/Workspace/acme-platform"})
        ]
    );
}

const LEVEL_1: &str = "How PRs of rule 1 are reviewed";
const LEVEL_2: &str = "How PRs of rule 2 are reviewed";
const LEVEL_NEW: &str = "How the new rule's PRs are reviewed";
const AUTHOR_2: &str = "Author of rule 2: a login or a group; empty for anyone";

fn held_rules(name: &str) -> (Harness<'static, App>, Arc<Mutex<Seen>>) {
    let (prw, seen) = Watching::new();
    let prw = prw.holding_tool_posts(ADDRESS);
    (repos_window_tab(name, ReposTab::Rules, prw), seen)
}

fn pick_level(harness: &mut Harness<'static, App>, name: &str, level: &str) {
    for (role, label) in [(Role::ComboBox, name), (Role::Button, level)] {
        harness.get_by_role_and_label(role, label).scroll_to_me();
        harness.run_steps(3);
        harness.get_by_role_and_label(role, label).click();
        harness.run_steps(4);
    }
}

fn pick_level_with_the_focus_kept(harness: &mut Harness<'static, App>, name: &str, level: &str) {
    for (role, label) in [(Role::ComboBox, name), (Role::Button, level)] {
        harness.get_by_role_and_label(role, label).click_accesskit();
        harness.run_steps(4);
    }
}

fn is_greyed(harness: &Harness<'static, App>, role: Role, name: &str) -> bool {
    harness
        .get_by_role_and_label(role, name)
        .accesskit_node()
        .is_disabled()
}

fn answer_first(harness: &mut Harness<'static, App>, seen: &Arc<Mutex<Seen>>, told: Told) {
    let view = |harness: &Harness<'static, App>| {
        let feed = &harness.state().state.settings.tools.repos.feed;
        Arc::clone(feed.answer.as_ref().unwrap())
    };
    let before = view(harness);
    let first = seen.lock().unwrap().held_tools.remove(0);
    first.send(told).unwrap();
    for _ in 0..400 {
        harness.run_steps(1);
        if !Arc::ptr_eq(&before, &view(harness)) {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    assert!(!Arc::ptr_eq(&before, &view(harness)), "the save answered");
    harness.run_steps(6);
}

fn rule_save(n: usize, who: &str, level: &str) -> Value {
    json!({"do": "rule.save", "n": n, "repo": "", "who": who, "level": level,
        "auto_approve": "", "suggest_conflicts": "", "investigate_checks": ""})
}

#[test]
fn a_group_is_greyed_while_its_save_is_on_its_way_and_enabled_once_it_answers() {
    let (mut harness, seen) = held_rules("rules-greyed.json");
    pick_level(&mut harness, LEVEL_1, "Comments only");
    assert!(is_greyed(&harness, Role::ComboBox, LEVEL_2));
    assert!(is_greyed(&harness, Role::TextInput, AUTHOR_2));
    assert!(is_greyed(&harness, Role::Button, "Remove rule 2"));
    let other_group = "How PRs of rule 4 are reviewed";
    assert!(!is_greyed(&harness, Role::ComboBox, other_group));
    harness
        .get_by_role_and_label(Role::ComboBox, LEVEL_2)
        .click();
    harness.run_steps(4);
    assert!(
        !has(&harness, "Not reviewed"),
        "a greyed pick opens no list"
    );
    let first = rule_save(0, "dora", "comments");
    assert_eq!(posts(&seen), std::slice::from_ref(&first));

    answer_first(&mut harness, &seen, kept(&json!({})));
    assert!(!is_greyed(&harness, Role::ComboBox, LEVEL_2));
    assert!(!is_greyed(&harness, Role::TextInput, AUTHOR_2));
    pick_level(&mut harness, LEVEL_2, "Full review");
    assert_eq!(posts(&seen), [first, rule_save(1, "carl", "full")]);
}

#[test]
fn a_new_rule_is_greyed_while_its_save_is_on_its_way() {
    let (mut harness, seen) = held_rules("rules-new-greyed.json");
    press(&mut harness, "+ Add rule");
    pick_level(&mut harness, LEVEL_NEW, "Comments only");
    assert_eq!(posts(&seen).len(), 1);
    assert!(is_greyed(&harness, Role::ComboBox, LEVEL_NEW));
    assert!(is_greyed(
        &harness,
        Role::TextInput,
        "Author of the new rule"
    ));
    assert!(!is_greyed(&harness, Role::ComboBox, LEVEL_1));
}

#[test]
fn an_author_typed_when_another_rules_save_greys_the_box_stays_and_is_sent_after_it() {
    let mut before = world();
    let conflicts = &mut before["rules"]["groups"][1]["rows"][1]["switches"][1]["choices"];
    conflicts[0]["on"] = json!(false);
    conflicts[2]["on"] = json!(true);
    let (prw, seen) = Watching::new();
    let shown_first = Told {
        ok: true,
        body: before,
    };
    let prw = prw
        .tool_read_answers(ADDRESS, vec![shown_first])
        .holding_tool_posts(ADDRESS);
    let mut harness = repos_window_tab("rules-typed-greyed.json", ReposTab::Rules, prw);
    type_in(&mut harness, Role::TextInput, AUTHOR_2, "a");
    let typed = harness
        .get_by_role_and_label(Role::TextInput, AUTHOR_2)
        .value();
    assert_eq!(typed.as_deref(), Some("carla"));
    pick_level_with_the_focus_kept(&mut harness, LEVEL_1, "Comments only");
    harness.run_steps(6);
    let first = rule_save(0, "dora", "comments");
    assert_eq!(posts(&seen), std::slice::from_ref(&first));
    let author = harness.get_by_role_and_label(Role::TextInput, AUTHOR_2);
    assert!(author.accesskit_node().is_disabled());
    assert_eq!(author.value().as_deref(), Some("carla"));

    answer_first(&mut harness, &seen, kept(&json!({})));
    assert_eq!(posts(&seen), [first, rule_save(1, "carla", "none")]);
}

#[test]
fn a_list_left_open_when_the_group_is_greyed_takes_no_pick() {
    let (mut harness, seen) = held_rules("rules-open-list.json");
    type_in(&mut harness, Role::TextInput, AUTHOR_2, "a");
    harness
        .get_by_role_and_label(Role::ComboBox, LEVEL_1)
        .click();
    harness.run_steps(4);
    assert_eq!(posts(&seen), [rule_save(1, "carla", "none")]);
    assert!(is_greyed(&harness, Role::Button, "Comments only"));
    answer_first(&mut harness, &seen, kept(&json!({})));
    assert!(!is_greyed(&harness, Role::Button, "Comments only"));
}

#[test]
fn greyed_group_pictures() {
    if std::env::var_os("PRW_PICTURES").is_none() {
        return;
    }
    for (palette, file) in [
        (&prw_ui::theme::SPRING_NIGHT, "rules-greyed-dark.png"),
        (&prw_ui::themes::LIGHT, "rules-greyed-light.png"),
    ] {
        let (mut harness, _) = held_rules(file);
        prw_ui::theme::install(&harness.ctx, palette);
        pick_level(&mut harness, LEVEL_1, "Comments only");
        picture(&mut harness, file);
    }
}

#[test]
fn a_confluence_page_row_shows_its_version_and_a_typed_address_sends_refs_add() {
    let (prw, seen) = Watching::new();
    let prw = prw.tool_read_answers(ADDRESS, vec![three_references()]);
    let mut harness = repos_window("refs-confluence.json", prw);
    press(&mut harness, "Reference repos");
    assert!(has(&harness, "Architecture decisions"));
    assert!(has(
        &harness,
        "fetched 26 min ago · page version 12 of 2026-11-03"
    ));
    let url = "https://acme.atlassian.net/wiki/spaces/ENG/pages/999000";
    type_in(
        &mut harness,
        Role::TextInput,
        "Add a reference: folder or Confluence page",
        url,
    );
    press_nth(&mut harness, "Add", 1);
    assert_eq!(posts(&seen), [json!({"do": "refs.add", "folder": url})]);
}

fn picture(harness: &mut Harness<'static, App>, file: &str) {
    let Some(folder) = std::env::var_os("PRW_PICTURES") else {
        return;
    };
    harness.run_steps(6);
    let image = harness.render().expect("draw the window");
    std::fs::create_dir_all(&folder).unwrap();
    image
        .save(std::path::Path::new(&folder).join(file))
        .unwrap();
}

#[test]
fn reference_pictures() {
    if std::env::var_os("PRW_PICTURES").is_none() {
        return;
    }
    let (prw, _) = Watching::new();
    let seen = |name: &str, folder: &str| prw_window::addrepo::SeenRepo {
        repo: name.into(),
        folder: folder.into(),
        private: name == "acme/billing",
        watched: false,
    };
    let prw = prw
        .tool_read_answers(ADDRESS, vec![three_references()])
        .seeing(vec![
            seen("acme/billing", "/Users/me/Workspace/billing"),
            seen("acme/ledger", ""),
            seen("acme/ops", "/Users/me/Workspace/acme-ops"),
            seen("acme/web", "/Users/me/Workspace/web"),
        ]);
    let mut harness = repos_window("refs-picture.json", prw);
    press(&mut harness, "Reference repos");
    picture(&mut harness, "built-rows.png");
    press_nth(&mut harness, "Pick from GitHub…", 1);
    picture(&mut harness, "built-dialog.png");
}

#[test]
fn a_rule_row_is_read_with_the_names_of_its_controls() {
    let answer: ReposAnswer = serde_json::from_str(common::watching::REPOS_WORLD).unwrap();
    let names = prw_window::repostool::RuleNames::of(&answer.rules.groups[1].rows[0]);
    assert_eq!(names.key, "rule 0");
    assert_eq!(names.repo, "Repo of rule 1");
    assert_eq!(names.who_key, "rule 0 who");
    assert_eq!(
        names.who,
        "Author of rule 1: a login or a group; empty for anyone"
    );
    assert_eq!(names.pick, "Pick the author of rule 1");
    assert_eq!(names.level, "How PRs of rule 1 are reviewed");
    assert_eq!(names.remove, "Remove rule 1");
    assert_eq!(names.up, "Move rule 1 up");
    assert_eq!(names.down, "Move rule 1 down");
    let pairs = [
        ["· approval", "approval of rule 1"],
        ["· conflicts", "conflicts of rule 1"],
        ["· checks", "checks of rule 1"],
    ];
    assert_eq!(names.switches, pairs);
}

#[test]
fn a_rules_error_line_and_labels_use_the_same_1_based_shown_number_across_zones() {
    let mut body = world();
    let author_row = body["rules"]["groups"][1]["rows"][0].clone();
    let mut repo_row = body["rules"]["groups"][2]["rows"][0].clone();
    repo_row["n"] = json!(1);
    repo_row["error"] = json!("rule 2: set what it changes (review level, approval or conflicts)");
    body["rules"]["groups"][0]["rows"] = json!([]);
    body["rules"]["groups"][1]["rows"] = json!([author_row]);
    body["rules"]["groups"][2]["rows"] = json!([repo_row]);
    let (prw, seen) = Watching::new();
    let prw = prw.tool_read_answers(ADDRESS, vec![Told { ok: true, body }]);
    let mut harness = repos_window_tab("rules-two-zones.json", ReposTab::Rules, prw);
    assert!(has(
        &harness,
        "rule 2: set what it changes (review level, approval or conflicts)"
    ));
    harness.get_by_role_and_label(Role::ComboBox, "Repo of rule 2");
    harness.get_by_role_and_label(Role::ComboBox, "How PRs of rule 2 are reviewed");
    press(&mut harness, "Remove rule 2");
    assert_eq!(posts(&seen), [json!({"do": "rule.drop", "n": 1})]);
}

#[test]
fn a_repo_row_is_read_with_its_key_and_the_name_of_its_switch() {
    let answer: ReposAnswer = serde_json::from_str(common::watching::REPOS_WORLD).unwrap();
    let names = prw_window::repostool::RepoNames::of(&answer.repos[0].repo);
    assert_eq!(names.key, "repo acme/api");
    assert_eq!(names.switch, "Auto review acme/api");
}

fn api_off() -> Told {
    let mut body = world();
    body["repos"][0]["on"] = json!(false);
    Told { ok: true, body }
}

fn watching_with_sidebar_off() -> (Watching, Arc<Mutex<Seen>>) {
    let (prw, seen) = Watching::new();
    let prw = prw.tool_read_answers(ADDRESS, vec![Watching::tool_world(ADDRESS), api_off()]);
    (prw, seen)
}

fn sidebar_sets_api_off(harness: &mut Harness<'static, App>) {
    harness
        .state_mut()
        .send_card_action(CardAction::RepoAutoReview {
            repo: "acme/api".into(),
            on: false,
        });
    harness.run_steps(6);
}

fn api_switch(harness: &Harness<'static, App>) -> Option<eframe::egui::accesskit::Toggled> {
    harness
        .get_by_role_and_label(Role::CheckBox, "Auto review acme/api")
        .accesskit_node()
        .toggled()
}

#[test]
fn the_sidebar_switch_shows_in_the_repos_pane_and_a_field_sends_only_itself() {
    let (prw, seen) = watching_with_sidebar_off();
    let mut harness = repos_window("repos-sidebar.json", prw);
    assert_eq!(
        api_switch(&harness),
        Some(eframe::egui::accesskit::Toggled::True)
    );
    sidebar_sets_api_off(&mut harness);
    assert_eq!(
        api_switch(&harness),
        Some(eframe::egui::accesskit::Toggled::False)
    );
    press(&mut harness, "Details");
    type_in(
        &mut harness,
        Role::TextInput,
        "Local folder of acme/api",
        "x",
    );
    harness.key_press(Key::Enter);
    harness.run_steps(4);
    assert_eq!(
        posts(&seen),
        [json!({"do": "repo.set", "repo": "acme/api", "key": "folder", "value": "~/work/apix"})]
    );
}

#[test]
fn a_half_typed_detail_stays_when_the_sidebar_changes_the_repo() {
    let (prw, _) = watching_with_sidebar_off();
    let mut harness = repos_window("repos-half.json", prw);
    press(&mut harness, "Details");
    type_in(&mut harness, Role::TextInput, "Host of acme/api", "ghe");
    sidebar_sets_api_off(&mut harness);
    let field = harness.get_by_role_and_label(Role::TextInput, "Host of acme/api");
    assert_eq!(field.accesskit_node().value().as_deref(), Some("ghe"));
}

#[cfg(feature = "plus")]
#[test]
fn a_repos_press_reads_my_prs_again() {
    let (prw, seen) = Watching::new();
    let mut harness = repos_window("repos-reads-prs.json", prw);
    let before = seen.lock().unwrap().my_prs_reads;
    harness
        .get_by_role_and_label(Role::CheckBox, "Auto review acme/web")
        .click();
    harness.run_steps(6);
    assert_eq!(seen.lock().unwrap().my_prs_reads, before + 1);
}

fn shown(harness: &Harness<'static, App>, name: &str) -> Option<String> {
    harness
        .get_by_role_and_label(Role::ComboBox, name)
        .accesskit_node()
        .value()
}

#[test]
fn a_rules_set_level_reads_as_its_choice() {
    let (prw, _) = Watching::new();
    let harness = repos_window_tab("rules-list.json", ReposTab::Rules, prw);
    assert_eq!(
        shown(&harness, "How PRs of rule 1 are reviewed").as_deref(),
        Some("Full review")
    );
}

#[test]
fn a_rules_unset_switch_reads_as_its_default() {
    let (prw, _) = Watching::new();
    let harness = repos_window_tab("rules-list.json", ReposTab::Rules, prw);
    assert_eq!(
        shown(&harness, "approval of rule 1").as_deref(),
        Some("default (manual)")
    );
}

#[test]
fn a_rules_set_switch_reads_as_its_choice() {
    let mut body = world();
    let choices = &mut body["rules"]["groups"][1]["rows"][0]["switches"][0]["choices"];
    choices[0]["on"] = json!(false);
    choices[1]["on"] = json!(true);
    let (prw, _) = Watching::new();
    let prw = prw.tool_read_answers(ADDRESS, vec![Told { ok: true, body }]);
    let harness = repos_window_tab("rules-auto.json", ReposTab::Rules, prw);
    assert_eq!(
        shown(&harness, "approval of rule 1").as_deref(),
        Some("auto")
    );
}

#[test]
fn repo_switch_is_disabled_when_auto_review_is_off() {
    let mut body = world();
    body["review_off"] = json!(true);
    let (prw, _) = Watching::new();
    let prw = prw.tool_read_answers(ADDRESS, vec![Told { ok: true, body }]);
    let harness = repos_window("repos-review-off.json", prw);
    let switch = harness.get_by_role_and_label(Role::CheckBox, "Auto review acme/api");
    assert!(
        switch.accesskit_node().is_disabled(),
        "repo switch must be disabled when automatic review is off for all repos"
    );
}

#[test]
fn repos_sub_strip_splits_tabs_and_drops_repeated_auto_review_labels() {
    let (prw, _) = Watching::new();
    let mut harness = repos_window("repos-sub-strip.json", prw);
    assert_eq!(
        harness.query_all_by_label("Auto review").count(),
        1,
        "only the column header says Auto review, not every repo row"
    );
    assert!(has(&harness, "Reference repos"));
    assert!(!has(&harness, "+ Add rule"));
    assert!(!has(&harness, "+ Add group"));

    press(&mut harness, "Rules");
    assert!(has(&harness, "+ Add rule"));
    assert!(has(&harness, "Effective settings"));
    assert!(!has(&harness, "2 watched"));

    press(&mut harness, "Groups & presets");
    assert!(has(&harness, "+ Add group"));
    assert!(has(&harness, "+ Add preset"));
    assert!(!has(&harness, "+ Add rule"));
}

#[test]
fn a_typed_detail_is_saved_when_you_switch_to_the_rules_tab() {
    let (prw, seen) = Watching::new();
    let mut harness = repos_window("repos-details-tab.json", prw);
    press(&mut harness, "Details");
    type_in(&mut harness, Role::TextInput, "Short name of acme/api", "x");
    let drafts = &harness.state().state.settings.tools.repos.drafts;
    assert_eq!(
        drafts.get("repo acme/api name").map(String::as_str),
        Some("apix")
    );
    press(&mut harness, "Rules");
    assert_eq!(
        posts(&seen),
        [json!({"do": "repo.set", "repo": "acme/api", "key": "name", "value": "apix"})]
    );
}

#[test]
fn pressing_escape_discards_a_typed_detail_and_switching_sends_nothing() {
    let (prw, seen) = Watching::new();
    let mut harness = repos_window("repos-details-esc.json", prw);
    press(&mut harness, "Details");
    type_in(&mut harness, Role::TextInput, "Short name of acme/api", "x");
    harness.key_press(eframe::egui::Key::Escape);
    harness.run_steps(6);
    assert!(harness.state().on_screen(Pane::Settings));
    assert_eq!(
        harness
            .get_by_role_and_label(Role::TextInput, "Short name of acme/api")
            .accesskit_node()
            .value()
            .as_deref(),
        Some("api")
    );
    assert_eq!(posts(&seen), Vec::<serde_json::Value>::new());
}

#[test]
fn a_repos_press_without_view_keeps_the_existing_answer() {
    struct NoViewPrw;

    impl prw_window::prw::Prw for NoViewPrw {
        fn repos_tool(&self) -> std::sync::mpsc::Receiver<Result<ReposAnswer, String>> {
            let (send, receive) = std::sync::mpsc::sync_channel(1);
            let _ = send.send(Ok(ReposAnswer {
                stamp: "keep".into(),
                repos: vec![prw_window::repostool::RepoRow {
                    repo: "acme/api".into(),
                    ..Default::default()
                }],
                ..Default::default()
            }));
            receive
        }

        fn repos_tool_press(
            &self,
            _press: prw_window::repostool::ReposPress,
        ) -> std::sync::mpsc::Receiver<Result<prw_window::repostool::ReposPressOutcome, String>>
        {
            let (send, receive) = std::sync::mpsc::sync_channel(1);
            let _ = send.send(Ok(prw_window::repostool::ReposPressOutcome {
                ok: false,
                status: 400,
                message: "boom".into(),
                view: None,
                ..Default::default()
            }));
            receive
        }
    }

    let prw = NoViewPrw;
    let mut state = prw_window::repostool::ReposState::default();
    state.ensure(&prw);
    state.poll(&prw);
    assert_eq!(state.feed.answer.as_ref().unwrap().stamp, "keep");
    state.send("refs", prw_window::repostool::ReposAct::RefsFetch, &prw);
    state.poll(&prw);
    let kept = state.feed.answer.as_ref().expect("answer must stay");
    assert_eq!(kept.stamp, "keep");
    assert_eq!(kept.repos.len(), 1);
}

#[test]
fn removing_a_group_keeps_the_new_group_being_typed() {
    let (prw, seen) = Watching::new();
    let mut harness = repos_window_tab("groups-drop-keeps.json", ReposTab::GroupsPresets, prw);
    press(&mut harness, "+ Add group");
    type_in(&mut harness, Role::TextInput, "Group name", "web");
    press(&mut harness, "Remove");
    press(&mut harness, "Remove for good");
    assert_eq!(posts(&seen), [json!({"do": "group.drop", "name": "core"})]);
    assert!(
        has(&harness, "Save group"),
        "the new group's editor stays open"
    );
}

struct OkPrw;

impl prw_window::prw::Prw for OkPrw {
    fn repos_tool_press(
        &self,
        _press: prw_window::repostool::ReposPress,
    ) -> std::sync::mpsc::Receiver<Result<prw_window::repostool::ReposPressOutcome, String>> {
        let (send, receive) = std::sync::mpsc::sync_channel(1);
        let _ = send.send(Ok(prw_window::repostool::ReposPressOutcome {
            ok: true,
            status: 200,
            ..Default::default()
        }));
        receive
    }
}

fn state_with_drafts(names: &[&str]) -> prw_window::repostool::ReposState {
    let mut state = prw_window::repostool::ReposState::default();
    for name in names {
        state
            .drafts
            .insert((*name).to_string(), "dana-example".into());
    }
    state
}

#[test]
fn saving_rule_1_keeps_the_typed_texts_of_rule_10_and_up() {
    let mut state =
        state_with_drafts(&["rule 1", "rule 1 who", "rule 10 who", "rule 11", "rule 2"]);
    state.send(
        "rule 1",
        prw_window::repostool::ReposAct::RuleDrop { n: 1 },
        &OkPrw,
    );
    state.poll(&OkPrw);
    let kept: Vec<&str> = state.drafts.keys().map(String::as_str).collect();
    assert_eq!(kept, ["rule 10 who", "rule 11", "rule 2"]);
}

fn reference_sent(state: &mut prw_window::repostool::ReposState, what: &str, folder: &str) {
    let ask = prw_window::tools::ToolAsk::reference(what, folder);
    let prw_window::tools::ToolAsk::Repos { key, act } = ask else {
        panic!("a reference is a press of the repos tool");
    };
    state.send(&key, act, &OkPrw);
    state.poll(&OkPrw);
}

#[test]
fn removing_a_reference_keeps_the_one_being_typed() {
    let mut state = state_with_drafts(&["refs"]);
    reference_sent(&mut state, "refs.drop", "/Users/me/Workspace/acme-platform");
    assert!(state.drafts.contains_key("refs"));
}

#[test]
fn an_added_reference_clears_the_box() {
    let mut state = state_with_drafts(&["refs"]);
    reference_sent(&mut state, "refs.add", "~/work/contracts");
    assert!(!state.drafts.contains_key("refs"));
}

fn drafts_of(texts: &[(&str, &str)]) -> std::collections::BTreeMap<String, String> {
    texts
        .iter()
        .map(|(name, text)| ((*name).to_string(), (*text).to_string()))
        .collect()
}

fn state_typed(texts: &[(&str, &str)]) -> prw_window::repostool::ReposState {
    let mut state = prw_window::repostool::ReposState::default();
    state.drafts = drafts_of(texts);
    state
}

fn save_who(n: usize, who: &str) -> prw_window::repostool::ReposAct {
    prw_window::repostool::RuleDraft {
        who: who.into(),
        level: "full".into(),
        ..Default::default()
    }
    .act(Some(n))
}

fn set_web(key: &str, value: &str) -> prw_window::repostool::ReposAct {
    prw_window::repostool::ReposAct::RepoSet {
        repo: "acme/web".into(),
        key: key.into(),
        value: value.into(),
    }
}

fn stop_web() -> prw_window::repostool::ReposAct {
    prw_window::repostool::ReposAct::RepoStop {
        repo: "acme/web".into(),
    }
}

#[test]
fn saving_the_author_of_one_rule_keeps_the_author_typed_in_another() {
    let mut state = state_typed(&[
        ("rule 1 who", "dana-example"),
        ("rule 3 who", "erin-example"),
    ]);
    state.send("rule group core", save_who(1, "dana-example"), &OkPrw);
    state.poll(&OkPrw);
    assert_eq!(state.drafts, drafts_of(&[("rule 3 who", "erin-example")]));
}

#[test]
fn a_level_saved_with_the_old_author_keeps_the_author_typed_in_that_rule() {
    let mut state = state_typed(&[("rule 1 who", "erin-example")]);
    state.send("rule group core", save_who(1, "dana-example"), &OkPrw);
    state.poll(&OkPrw);
    assert_eq!(state.drafts, drafts_of(&[("rule 1 who", "erin-example")]));
}

#[test]
fn saving_one_field_of_a_repo_keeps_the_text_typed_in_another() {
    let mut state = state_typed(&[
        ("repo acme/web folder", "/src/web"),
        ("repo acme/web name", "web"),
    ]);
    state.send("repo acme/web", set_web("name", "web"), &OkPrw);
    state.poll(&OkPrw);
    assert_eq!(
        state.drafts,
        drafts_of(&[("repo acme/web folder", "/src/web")])
    );
}

#[test]
fn a_repo_field_typed_over_since_its_save_keeps_the_newer_text() {
    let mut state = state_typed(&[("repo acme/web name", "abcd")]);
    state.send("repo acme/web", set_web("name", "abc"), &OkPrw);
    state.poll(&OkPrw);
    assert_eq!(state.drafts, drafts_of(&[("repo acme/web name", "abcd")]));
}

#[test]
fn removing_a_rule_clears_every_rule_text_and_stopping_a_repo_clears_only_its_own() {
    let mut state = state_typed(&[
        ("repo acme/api name", "api"),
        ("repo acme/web folder", "/src/web"),
        ("repo acme/web name", "web"),
        ("rule 1 who", "dana-example"),
        ("rule 3 who", "erin-example"),
    ]);
    let drop = prw_window::repostool::ReposAct::RuleDrop { n: 1 };
    state.send("rule group core", drop, &OkPrw);
    state.poll(&OkPrw);
    assert_eq!(
        state.drafts,
        drafts_of(&[
            ("repo acme/api name", "api"),
            ("repo acme/web folder", "/src/web"),
            ("repo acme/web name", "web"),
        ])
    );
    state.send("repo acme/web", stop_web(), &OkPrw);
    state.poll(&OkPrw);
    assert_eq!(state.drafts, drafts_of(&[("repo acme/api name", "api")]));
}

type HeldAnswer =
    std::sync::mpsc::SyncSender<Result<prw_window::repostool::ReposPressOutcome, String>>;

#[derive(Default)]
pub(crate) struct HeldPrw {
    presses: Mutex<Vec<prw_window::repostool::ReposPress>>,
    answers: Mutex<Vec<HeldAnswer>>,
    rereads: Mutex<Vec<HeldReread>>,
}

impl HeldPrw {
    pub(crate) fn acts(&self) -> Vec<prw_window::repostool::ReposAct> {
        let presses = self.presses.lock().unwrap();
        presses.iter().map(|press| press.act.clone()).collect()
    }

    fn last_stamp(&self) -> Option<String> {
        let presses = self.presses.lock().unwrap();
        presses.last().and_then(|press| press.stamp.clone())
    }

    fn answer(&self, ok: bool, words: &str) {
        let view = ReposAnswer {
            stamp: format!("after {words}"),
            ..Default::default()
        };
        self.answer_with(ok, words, view);
    }

    fn answer_with(&self, ok: bool, words: &str, view: ReposAnswer) {
        self.settle(prw_window::repostool::ReposPressOutcome {
            ok,
            message: words.into(),
            view: Some(view),
            ..Default::default()
        });
    }

    pub(crate) fn settle(&self, outcome: prw_window::repostool::ReposPressOutcome) {
        let sender = self.answers.lock().unwrap().remove(0);
        sender.send(Ok(outcome)).unwrap();
    }

    fn reread_lands(&self, view: ReposAnswer) {
        let sender = self.rereads.lock().unwrap().remove(0);
        sender.send(Ok(view)).unwrap();
    }
}

type HeldReread = std::sync::mpsc::SyncSender<Result<ReposAnswer, String>>;

impl prw_window::prw::Prw for HeldPrw {
    fn repos_tool(&self) -> std::sync::mpsc::Receiver<Result<ReposAnswer, String>> {
        let (send, receive) = std::sync::mpsc::sync_channel(1);
        self.rereads.lock().unwrap().push(send);
        receive
    }

    fn repos_tool_press(
        &self,
        press: prw_window::repostool::ReposPress,
    ) -> std::sync::mpsc::Receiver<Result<prw_window::repostool::ReposPressOutcome, String>> {
        let (send, receive) = std::sync::mpsc::sync_channel(1);
        self.presses.lock().unwrap().push(press);
        self.answers.lock().unwrap().push(send);
        receive
    }
}

#[test]
fn a_repo_field_left_while_a_save_is_on_its_way_is_saved_after_it() {
    let prw = HeldPrw::default();
    let mut state = state_typed(&[
        ("repo acme/web folder", "/src/web"),
        ("repo acme/web name", "web"),
    ]);
    let (name, folder) = (set_web("name", "web"), set_web("folder", "/src/web"));
    state.send("repo acme/web", name.clone(), &prw);
    state.send("repo acme/web", folder.clone(), &prw);
    assert_eq!(prw.acts(), std::slice::from_ref(&name));
    state.poll(&prw);
    assert_eq!(prw.acts(), std::slice::from_ref(&name));
    prw.answer(true, "the name");
    state.poll(&prw);
    assert_eq!(prw.acts(), [name, folder]);
    assert_eq!(prw.last_stamp().as_deref(), Some("after the name"));
    prw.answer(true, "the folder");
    state.poll(&prw);
    assert_eq!(state.drafts, drafts_of(&[]));
}

#[test]
fn a_refused_save_keeps_every_text_and_the_field_left_meanwhile_still_goes_out() {
    let prw = HeldPrw::default();
    let typed = [
        ("repo acme/web folder", "/src/web"),
        ("repo acme/web name", "web"),
    ];
    let mut state = state_typed(&typed);
    let (name, folder) = (set_web("name", "web"), set_web("folder", "/src/web"));
    state.send("repo acme/web", name.clone(), &prw);
    state.send("repo acme/web", folder.clone(), &prw);
    prw.answer(false, "now");
    state.poll(&prw);
    assert_eq!(state.drafts, drafts_of(&typed));
    assert_eq!(prw.acts(), [name, folder]);
}

#[test]
fn the_newest_text_of_a_waiting_field_is_the_one_that_goes_out() {
    let prw = HeldPrw::default();
    let mut state = state_typed(&[("repo acme/web folder", "/src/new")]);
    state.send("repo acme/web", set_web("name", "web"), &prw);
    state.send("repo acme/web", set_web("folder", "/src/old"), &prw);
    state.send("repo acme/web", set_web("folder", "/src/new"), &prw);
    prw.answer(true, "now");
    state.poll(&prw);
    prw.answer(true, "later");
    state.poll(&prw);
    let sent = [set_web("name", "web"), set_web("folder", "/src/new")];
    assert_eq!(prw.acts(), sent);
}

#[test]
fn a_waiting_text_taken_back_before_it_went_out_is_not_saved() {
    let prw = HeldPrw::default();
    let mut state = state_typed(&[("repo acme/web folder", "/src/web")]);
    state.send("repo acme/web", set_web("name", "web"), &prw);
    state.send("repo acme/web", set_web("folder", "/src/web"), &prw);
    state.drafts.remove("repo acme/web folder");
    prw.answer(true, "now");
    state.poll(&prw);
    assert_eq!(prw.acts(), [set_web("name", "web")]);
}

#[test]
fn stopping_a_repo_drops_what_still_waited_to_be_saved_for_it() {
    let prw = HeldPrw::default();
    let mut state = state_typed(&[]);
    state.send("repo acme/web", stop_web(), &prw);
    state.send("repo acme/web", set_web("auto_review", "false"), &prw);
    prw.answer(true, "now");
    state.poll(&prw);
    assert_eq!(prw.acts(), [stop_web()]);
}

fn shown_rules(whos: &[&str]) -> ReposAnswer {
    let rows = whos
        .iter()
        .enumerate()
        .map(|(n, who)| prw_window::repostool::RuleRow {
            n,
            who: (*who).into(),
            level: "full".into(),
            ..Default::default()
        })
        .collect();
    let mut answer = ReposAnswer::default();
    answer.rules.groups = vec![prw_window::repostool::RuleGroup {
        rows,
        ..Default::default()
    }];
    answer
}

const TYPED_AUTHORS: [(&str, &str); 2] = [
    ("rule 1 who", "erin-example"),
    ("rule 3 who", "dana-example"),
];

fn drafts_after_rule_press(
    key: &str,
    act: prw_window::repostool::ReposAct,
    after: ReposAnswer,
) -> std::collections::BTreeMap<String, String> {
    let prw = HeldPrw::default();
    let mut state = state_typed(&TYPED_AUTHORS);
    state.feed.answer = Some(Arc::new(shown_rules(&["ann", "bob", "cy", "dee"])));
    state.send(key, act, &prw);
    prw.answer_with(true, "", after);
    state.poll(&prw);
    state.drafts
}

#[test]
fn a_rule_save_that_moves_another_rule_clears_every_typed_author() {
    let after = shown_rules(&["dana-example", "ann", "bob", "cy"]);
    let left = drafts_after_rule_press("rule group core", save_who(3, "dana-example"), after);
    assert_eq!(left, drafts_of(&[]));
}

#[test]
fn a_rule_save_that_moves_no_other_rule_keeps_the_author_typed_in_another() {
    let after = shown_rules(&["ann", "bob", "cy", "dana-example"]);
    let left = drafts_after_rule_press("rule group core", save_who(3, "dana-example"), after);
    assert_eq!(left, drafts_of(&[("rule 1 who", "erin-example")]));
}

#[test]
fn a_rule_save_that_empties_the_last_rule_keeps_the_author_typed_in_another() {
    let after = shown_rules(&["ann", "bob", "cy"]);
    let left = drafts_after_rule_press("rule group core", save_who(3, "dana-example"), after);
    assert_eq!(left, drafts_of(&[("rule 1 who", "erin-example")]));
}

#[test]
fn a_new_rule_that_moves_the_others_clears_every_typed_author() {
    let act = prw_window::repostool::RuleDraft {
        who: "fay-example".into(),
        ..Default::default()
    }
    .act(None);
    let after = shown_rules(&["fay-example", "ann", "bob", "cy", "dee"]);
    assert_eq!(
        drafts_after_rule_press("rule new", act.clone(), after),
        drafts_of(&[])
    );
    let last = shown_rules(&["ann", "bob", "cy", "dee", "fay-example"]);
    assert_eq!(
        drafts_after_rule_press("rule new", act, last),
        drafts_of(&TYPED_AUTHORS)
    );
}

#[test]
fn a_moved_rule_is_seen_also_when_a_reread_showed_it_before_the_save_answered() {
    let prw = HeldPrw::default();
    let mut state = state_typed(&TYPED_AUTHORS);
    let after = shown_rules(&["dana-example", "ann", "bob", "cy"]);
    state.feed.answer = Some(Arc::new(shown_rules(&["ann", "bob", "cy", "dee"])));
    state.send("rule group core", save_who(3, "dana-example"), &prw);
    state.feed.answer = Some(Arc::new(after.clone()));
    prw.answer_with(true, "", after);
    state.poll(&prw);
    assert_eq!(state.drafts, drafts_of(&[]));
}

#[test]
fn a_switch_the_save_took_off_a_rule_not_reviewed_is_not_a_move() {
    let with_switch = |level: &str, on: &str| {
        let mut answer = shown_rules(&["ann", "bob", "cy", "dana-example"]);
        let row = &mut answer.rules.groups[0].rows[0];
        row.level = level.into();
        row.hidden = level == "none";
        row.switches = vec![prw_window::repostool::RuleSwitch {
            key: "suggest_conflicts".into(),
            choices: vec![prw_window::repostool::Choice {
                v: on.into(),
                on: true,
                ..Default::default()
            }],
            ..Default::default()
        }];
        answer
    };
    let left = |level: &str| {
        let prw = HeldPrw::default();
        let mut state = state_typed(&TYPED_AUTHORS);
        state.feed.answer = Some(Arc::new(with_switch(level, "on")));
        state.send("rule group core", save_who(3, "dana-example"), &prw);
        prw.answer_with(true, "", with_switch(level, ""));
        state.poll(&prw);
        state.drafts
    };
    assert_eq!(left("none"), drafts_of(&[("rule 1 who", "erin-example")]));
    assert_eq!(left("full"), drafts_of(&[]));
}

fn typed_over_four_rules() -> prw_window::repostool::ReposState {
    let mut state = state_typed(&TYPED_AUTHORS);
    state.feed.answer = Some(Arc::new(shown_rules(&["ann", "bob", "cy", "dee"])));
    state
}

fn drafts_after_reread(after: ReposAnswer) -> std::collections::BTreeMap<String, String> {
    let prw = HeldPrw::default();
    let mut state = typed_over_four_rules();
    state
        .drafts
        .insert("repo acme/web name".into(), "web".into());
    state.reread(&prw);
    prw.reread_lands(after);
    state.poll(&prw);
    state.drafts
}

#[test]
fn a_preset_that_puts_another_rule_in_a_place_clears_every_typed_author() {
    let used = prw_window::repostool::ReposAct::PresetUse {
        title: "Acme".into(),
    };
    let after = shown_rules(&["ann", "fay-example", "cy", "dee"]);
    assert_eq!(
        drafts_after_rule_press("preset use", used.clone(), after),
        drafts_of(&[])
    );
    let same = shown_rules(&["ann", "bob", "cy", "dee"]);
    assert_eq!(
        drafts_after_rule_press("preset use", used, same),
        drafts_of(&TYPED_AUTHORS)
    );
}

#[test]
fn a_reread_that_puts_another_rule_in_a_place_clears_every_typed_author_and_no_repo_text() {
    let after = shown_rules(&["ann", "fay-example", "cy", "dee"]);
    assert_eq!(
        drafts_after_reread(after),
        drafts_of(&[("repo acme/web name", "web")])
    );
}

#[test]
fn a_reread_that_keeps_every_rule_in_its_place_keeps_the_typed_texts() {
    let mut typed = drafts_of(&TYPED_AUTHORS);
    typed.insert("repo acme/web name".into(), "web".into());
    let same = shown_rules(&["ann", "bob", "cy", "dee"]);
    assert_eq!(drafts_after_reread(same), typed);
    let one_more = shown_rules(&["ann", "bob", "cy", "dee", "fay-example"]);
    assert_eq!(drafts_after_reread(one_more), typed);
}

#[test]
fn a_refused_press_that_shows_another_rule_in_a_place_clears_every_typed_author() {
    for replaced in [
        ["ann", "fay-example", "cy", "dee"],
        ["ann", "bob", "cy", "fay-example"],
    ] {
        let prw = HeldPrw::default();
        let mut state = typed_over_four_rules();
        state.send("rule group core", save_who(3, "dana-example"), &prw);
        prw.answer_with(false, "changed outside", shown_rules(&replaced));
        state.poll(&prw);
        assert_eq!(state.drafts, drafts_of(&[]), "{replaced:?}");
    }
}

#[test]
fn a_refused_press_that_shows_the_same_rules_keeps_the_typed_authors() {
    let prw = HeldPrw::default();
    let mut state = typed_over_four_rules();
    state.send("rule group core", save_who(3, "dana-example"), &prw);
    let same = shown_rules(&["ann", "bob", "cy", "dee"]);
    prw.answer_with(false, "no such author", same);
    state.poll(&prw);
    assert_eq!(state.drafts, drafts_of(&TYPED_AUTHORS));
}

#[test]
fn a_reread_during_a_save_knows_the_saved_rule_from_another_one_in_its_place() {
    let left = |last: &str| {
        let prw = HeldPrw::default();
        let mut state = typed_over_four_rules();
        state.send("rule group core", save_who(3, "@dana-example"), &prw);
        state.reread(&prw);
        prw.reread_lands(shown_rules(&["ann", "bob", "cy", last]));
        state.poll(&prw);
        state.drafts
    };
    assert_eq!(left("dana-example"), drafts_of(&TYPED_AUTHORS));
    assert_eq!(left("fay-example"), drafts_of(&[]));
}

const NO_FOLDER: &str = "no such folder";

fn folder_refused_while(waiting: &[(&str, &str)]) -> (HeldPrw, prw_window::repostool::ReposState) {
    let prw = HeldPrw::default();
    let mut state = state_typed(&[("repo acme/web folder", "/src/web")]);
    state.send("repo acme/web", set_web("folder", "/src/web"), &prw);
    for (key, value) in waiting {
        let draft = format!("repo acme/web {key}");
        state.drafts.insert(draft, (*value).into());
        state.send("repo acme/web", set_web(key, value), &prw);
    }
    prw.answer(false, NO_FOLDER);
    state.poll(&prw);
    (prw, state)
}

fn refusal_shown(state: &prw_window::repostool::ReposState) -> Option<&str> {
    let said = state.presses.said("repo acme/web")?;
    (!said.ok).then_some(said.words.as_str())
}

#[test]
fn a_refused_field_says_why_again_once_the_fields_that_waited_are_saved() {
    let (prw, mut state) = folder_refused_while(&[("host", "git.example"), ("name", "web")]);
    for _ in 0..2 {
        prw.answer(true, "Saved");
        state.poll(&prw);
    }
    assert_eq!(prw.acts().len(), 3);
    assert_eq!(refusal_shown(&state), Some(NO_FOLDER));
    assert_eq!(
        state.drafts,
        drafts_of(&[("repo acme/web folder", "/src/web")])
    );
}

#[test]
fn a_refused_text_taken_back_or_saved_since_says_nothing_any_more() {
    let (prw, mut state) = folder_refused_while(&[("name", "web")]);
    state.drafts.remove("repo acme/web folder");
    prw.answer(true, "Saved");
    state.poll(&prw);
    assert_eq!(refusal_shown(&state), None);

    let (prw, mut state) = folder_refused_while(&[("folder", "/src/other")]);
    let typing = "/src/other/one".to_string();
    state.drafts.insert("repo acme/web folder".into(), typing);
    prw.answer(true, "Saved");
    state.poll(&prw);
    assert_eq!(refusal_shown(&state), None);
}

#[test]
fn a_field_that_waited_and_is_refused_too_shows_its_own_words() {
    let (prw, mut state) = folder_refused_while(&[("name", "web")]);
    prw.answer(false, "no such name");
    state.poll(&prw);
    assert_eq!(refusal_shown(&state), Some("no such name"));
}

#[test]
fn a_refusal_is_gone_once_you_save_a_field_of_that_repo_yourself() {
    let (prw, mut state) = folder_refused_while(&[]);
    assert_eq!(refusal_shown(&state), Some(NO_FOLDER));
    state.send("repo acme/web", set_web("name", "web"), &prw);
    prw.answer(true, "Saved");
    state.poll(&prw);
    assert_eq!(refusal_shown(&state), None);
}

#[test]
fn removing_another_group_keeps_an_open_editor_and_the_saved_group_closes_its_own() {
    let editor = |was: &str| prw_window::repostool::GroupEditor {
        was: was.into(),
        ..Default::default()
    };
    let mut state = prw_window::repostool::ReposState::default();
    state.group.open(editor("core"));
    state.dropping = Some("legacy".into());
    let drop = prw_window::repostool::ReposAct::GroupDrop {
        name: "legacy".into(),
    };
    state.send("group legacy", drop, &OkPrw);
    state.poll(&OkPrw);
    assert!(state.group.is_open());
    assert_eq!(state.dropping, None);
    state.dropping = Some("other".into());
    let save = state.group.now().unwrap().act();
    state.send("group core", save, &OkPrw);
    state.poll(&OkPrw);
    assert!(!state.group.is_open());
    assert_eq!(state.dropping.as_deref(), Some("other"));
}

#[test]
fn repos_tab_auto_review_head_centres_over_switches_at_1280_and_520() {
    for width in [1280.0_f32, 520.0_f32] {
        let (prw, _) = Watching::new();
        let layout = std::path::PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
            .join(format!("repos-head-align-{width}.json"));
        let _ = std::fs::remove_file(&layout);
        let mut h =
            prw_ui::kit_harness::builder(&prw_ui::theme::SPRING_NIGHT, crate::common::setup)
                .with_size(eframe::egui::vec2(width, 800.0))
                .build_eframe(move |_cc| App::new(layout, Box::new(prw)));
        h.run_steps(3);
        h.state_mut().close_pane(Pane::List);
        h.state_mut().close_pane(Pane::Detail);
        h.state_mut().state.settings.repos_tab = ReposTab::Repos;
        h.state_mut().focus_pane(Pane::Settings);
        h.state_mut().state.open_setting(Section::ReposRules);
        h.run_steps(8);

        let head = h.get_by_label("Auto review").rect();
        let switch = h
            .get_by_role_and_label(Role::CheckBox, "Auto review acme/api")
            .rect();
        assert!(
            switch.width() < prw_ui::widgets::SWITCH_WIDTH,
            "width {width}: Auto review must be a checkbox, not a {} px switch (got {})",
            prw_ui::widgets::SWITCH_WIDTH,
            switch.width()
        );
        let diff = (head.center().x - switch.center().x).abs();
        assert!(
            diff <= 1.0,
            "width {width}: Auto review head centre {} vs switch centre {} (diff {diff})",
            head.center().x,
            switch.center().x
        );
    }
}

#[test]
fn repos_and_rules_tabs_hide_repeated_headings_while_search_keeps_them() {
    let (prw, _) = Watching::new();
    let mut h = repos_window("repos-no-heading.json", prw);
    assert_eq!(
        h.query_all_by_role_and_label(Role::Label, "Repos").count(),
        0,
        "Repos tab hides the Repos heading label"
    );
    assert!(has(
        &h,
        "Watched repos and their automatic review switches."
    ));
    assert!(h.query_by_label("More about Repos").is_some());
    assert!(!has(&h, "(i)"));

    h.state_mut().state.settings.repos_tab = ReposTab::Rules;
    h.run_steps(4);
    assert_eq!(
        h.query_all_by_role_and_label(Role::Label, "Rules").count(),
        0,
        "Rules tab hides the Rules heading label"
    );
    assert!(h.query_by_label("More about Rules").is_some());

    h.state_mut().state.settings.repos_tab = ReposTab::Repos;
    h.state_mut().state.settings.find = "repos".into();
    h.run_steps(4);
    assert!(
        h.query_all_by_role_and_label(Role::Label, "Repos").count() >= 1,
        "search hit list shows the Repos heading label"
    );
}

#[test]
fn a_repo_save_note_shows_under_the_repo_while_plain_saved_stays_quiet() {
    let (prw, _) = Watching::new();
    let note =
        "Saved. GitHub is not signed in on ghe.example.com: paste a token in Settings › Accounts";
    let prw = prw.tool_post_answers(
        ADDRESS,
        vec![kept(&json!({})), kept(&json!({"message": note}))],
    );
    let mut h = repos_window("repos-host-note.json", prw);

    let switch = h.get_by_role_and_label(Role::CheckBox, "Auto review acme/api");
    switch.click();
    h.run_steps(6);
    assert!(!has(&h, "Saved."), "plain Saved. stays hidden");

    let switch = h.get_by_role_and_label(Role::CheckBox, "Auto review acme/api");
    switch.click();
    h.run_steps(6);
    assert!(has(&h, note), "sign-in note shows under the repo");
}
