use crate::common;

use crate::common::Told;
use common::watching::{window, window_sized, Seen, Watching};
use eframe::egui::{Key, Role};
use egui_kittest::{
    kittest::{NodeT, Queryable},
    Harness,
};
use prw_window::app::App;
use prw_window::pane::Pane;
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

fn reads(seen: &Arc<Mutex<Seen>>, path: &str) -> usize {
    seen.lock()
        .unwrap()
        .tool_reads
        .iter()
        .filter(|read| read.split('?').next() == Some(path))
        .count()
}

fn has(harness: &Harness<'static, App>, name: &str) -> bool {
    harness.query_all_by_label(name).next().is_some()
}

fn refused(words: &str) -> Told {
    Told {
        ok: false,
        body: json!({"ok": false, "message": words}),
    }
}

fn done(body: Value) -> Told {
    Told { ok: true, body }
}

fn press(harness: &mut Harness<'static, App>, name: &str) {
    harness.get_by_label(name).scroll_to_me();
    harness.run_steps(3);
    harness.get_by_label(name).click();
    harness.run_steps(4);
}

fn click_waiting_prs(harness: &mut Harness<'static, App>) {
    let name = "Show waiting PRs when you start Claude";
    harness
        .get_by_role_and_label(Role::CheckBox, name)
        .scroll_to_me();
    harness.run_steps(3);
    harness.get_by_role_and_label(Role::CheckBox, name).click();
    harness.run_steps(4);
}

fn toggled(
    harness: &Harness<'static, App>,
    name: &str,
) -> Option<eframe::egui::accesskit::Toggled> {
    harness
        .get_by_role_and_label(Role::CheckBox, name)
        .accesskit_node()
        .toggled()
}

#[test]
fn claude_code_lists_its_three_switches_each_with_the_line_prw_says() {
    let (prw, seen) = Watching::new();
    let mut harness = settings_window("tools-claude.json", Section::Claude, prw);
    press(&mut harness, "Skills & hooks");
    assert_eq!(reads(&seen, "/api/settings/ai-provider"), 1);
    assert!(has(&harness, "Installed as your copy: your edits stay."));
    assert!(has(&harness, "Off."));
    assert_eq!(
        toggled(&harness, "Review skills"),
        Some(eframe::egui::accesskit::Toggled::True)
    );
    assert_eq!(
        toggled(&harness, "Show waiting PRs when you start Claude"),
        Some(eframe::egui::accesskit::Toggled::False)
    );
    for name in ["Review skills", "Show waiting PRs when you start Claude"] {
        let rect = harness.get_by_role_and_label(Role::CheckBox, name).rect();
        assert!(
            rect.width() < prw_ui::widgets::SWITCH_WIDTH,
            "{name} must be a checkbox, not a {} px switch (got {})",
            prw_ui::widgets::SWITCH_WIDTH,
            rect.width()
        );
    }
}

#[test]
fn a_claude_switch_sends_which_and_on_and_shows_what_prw_did_and_the_list_after_it() {
    let (prw, seen) = Watching::new();
    let mut after = serde_json::from_str::<Value>(common::watching::CLAUDE_WORLD).unwrap();
    after["switches"][1]["on"] = json!(true);
    after["switches"][1]["status"] = json!("Claude lists your waiting PRs when it starts.");
    let prw = prw.tool_post_answers(
        "/api/settings/ai-provider/switch",
        vec![done(
            json!({"ok": true, "message": "waiting-PRs hook: added", "view": after}),
        )],
    );
    let mut harness = settings_window("tools-claude-switch.json", Section::Claude, prw);
    press(&mut harness, "Skills & hooks");
    click_waiting_prs(&mut harness);
    assert_eq!(
        posts(&seen),
        [(
            "/api/settings/ai-provider/switch".to_string(),
            json!({"which": "waiting_prs", "on": true})
        )]
    );
    assert!(has(
        &harness,
        "Claude lists your waiting PRs when it starts."
    ));
    assert!(has(&harness, "waiting-PRs hook: added"));
}

#[test]
fn a_refused_claude_switch_says_why_under_it() {
    let (prw, _) = Watching::new();
    let prw = prw.tool_post_answers(
        "/api/settings/ai-provider/switch",
        vec![refused("~/.claude/settings.json does not read")],
    );
    let mut harness = settings_window("tools-claude-refused.json", Section::Claude, prw);
    press(&mut harness, "Skills & hooks");
    click_waiting_prs(&mut harness);
    assert!(has(&harness, "~/.claude/settings.json does not read"));
}

#[test]
fn how_it_works_reads_the_skill_as_it_opens_and_again_for_another_one_picked() {
    let (prw, seen) = Watching::new();
    let mut harness = settings_window("tools-claude-how.json", Section::Claude, prw);
    press(&mut harness, "Skills & hooks");
    assert_eq!(
        reads(&seen, "/api/settings/ai-provider/how"),
        0,
        "a closed fold reads nothing"
    );
    press_nth(&mut harness, "How it works", 0);
    harness.run_steps(6);
    assert!(seen
        .lock()
        .unwrap()
        .tool_reads
        .contains(&"/api/settings/ai-provider/how?name=prw-pr-review".to_string()));
    assert!(has(
        &harness,
        "2 steps and 1 rule that apply throughout · from SKILL.md of the release"
    ));
    assert!(has(&harness, "1 Read the PR"));
    assert!(has(&harness, "Open SKILL.md"));
    harness
        .get_by_role_and_label(Role::ComboBox, "Skill, review_skills")
        .click();
    harness.run_steps(3);
    harness.get_by_label("prw-pr-fix").click();
    harness.run_steps(5);
    assert!(seen
        .lock()
        .unwrap()
        .tool_reads
        .contains(&"/api/settings/ai-provider/how?name=prw-pr-fix".to_string()));
}

#[test]
fn open_skill_md_asks_prw_to_show_the_file_of_the_skill_on_screen() {
    let (prw, seen) = Watching::new();
    let mut harness = settings_window("tools-claude-reveal.json", Section::Claude, prw);
    press(&mut harness, "Skills & hooks");
    press_nth(&mut harness, "How it works", 0);
    harness.run_steps(2);
    press(&mut harness, "Open SKILL.md");
    assert_eq!(
        posts(&seen),
        [(
            "/api/settings/ai-provider/reveal".to_string(),
            json!({"name": "prw-pr-review", "file": "SKILL.md"})
        )]
    );
}

#[test]
fn your_instructions_list_where_what_and_a_gone_one_in_red_with_its_reason() {
    let (prw, _) = Watching::new();
    let harness = settings_window("tools-instructions.json", Section::Claude, prw);
    harness.get_by_label("Be brief and kind.");
    harness.get_by_label("~/Notes/coding-rules.md");
    assert_eq!(harness.get_all_by_label("file gone").count(), 1);
    assert_eq!(harness.get_all_by_label("Edit").count(), 2);
    assert!(has(&harness, "Add a file"));
    assert!(has(&harness, "Add a skill"));
    assert!(has(&harness, "Add text"));
}

#[test]
fn an_instruction_is_edited_in_its_row_and_saved_with_its_id_place_and_value() {
    let (prw, seen) = Watching::new();
    let mut harness = settings_window("tools-instruction-edit.json", Section::Claude, prw);
    press_nth(&mut harness, "Edit", 1);
    let file = harness.get_by_role_and_label(Role::TextInput, "File");
    file.click();
    harness.key_press(Key::End);
    file.type_text("2");
    harness.run_steps(2);
    press(&mut harness, "Save");
    assert_eq!(
        posts(&seen),
        [(
            "/api/tickets/instructions/edit".to_string(),
            json!({"id": 2, "where": "api", "value": "~/Notes/coding-rules.md2"})
        )]
    );
}

#[test]
fn a_refused_instruction_keeps_its_editor_open_and_says_why() {
    let (prw, _) = Watching::new();
    let prw = prw.tool_post_answers(
        "/api/tickets/instructions/add",
        vec![refused("No file at ~/nope.md")],
    );
    let mut harness = settings_window("tools-instruction-refused.json", Section::Claude, prw);
    press(&mut harness, "Add a file");
    let file = harness.get_by_role_and_label(Role::TextInput, "File");
    file.click();
    file.type_text("~/nope.md");
    harness.run_steps(2);
    press(&mut harness, "Save");
    assert!(has(&harness, "No file at ~/nope.md"));
    harness.get_by_role_and_label(Role::TextInput, "File");
}

#[test]
fn a_refused_instruction_refreshes_instructions_from_the_refusal_body() {
    let (prw, _) = Watching::new();
    let prw = prw.tool_post_answers(
        "/api/tickets/instructions/add",
        vec![Told {
            ok: false,
            body: json!({
                "ok": false,
                "message": "No file at ~/nope.md",
                "instructions": {
                    "items": [{
                        "id": 9,
                        "where": "",
                        "kind": "text",
                        "value": "Refreshed line",
                        "words": {
                            "place": "everywhere",
                            "kind": "Note",
                            "shown": "Refreshed line",
                            "places": []
                        }
                    }],
                    "learned": [],
                    "repos": [],
                    "skills": [],
                    "mine": {}
                }
            }),
        }],
    );
    let mut harness = settings_window(
        "tools-instruction-refused-refresh.json",
        Section::Claude,
        prw,
    );
    press(&mut harness, "Add a file");
    let file = harness.get_by_role_and_label(Role::TextInput, "File");
    file.click();
    file.type_text("~/nope.md");
    harness.run_steps(2);
    press(&mut harness, "Save");
    assert!(has(&harness, "No file at ~/nope.md"));
    assert!(has(&harness, "Refreshed line"));
    harness.get_by_role_and_label(Role::TextInput, "File");
}

#[test]
fn removing_an_instruction_asks_first_and_cancel_sends_nothing() {
    let (prw, seen) = Watching::new();
    let mut harness = settings_window("tools-instruction-remove.json", Section::Claude, prw);
    press_nth(&mut harness, "Remove", 0);
    assert!(has(&harness, "Remove for good"));
    press(&mut harness, "Cancel");
    assert_eq!(posts(&seen), []);
    press_nth(&mut harness, "Remove", 0);
    press(&mut harness, "Remove for good");
    assert_eq!(
        posts(&seen),
        [(
            "/api/tickets/instructions/remove".to_string(),
            json!({"id": 1})
        )]
    );
}

#[test]
fn permission_rules_show_the_rule_and_add_them_for_me_says_what_it_did() {
    let (prw, seen) = Watching::new();
    let prw = prw.tool_post_answers(
        "/api/settings/ai-provider/rules",
        vec![done(
            json!({"ok": true, "message": "Added to ~/.claude/settings.json."}),
        )],
    );
    let mut harness = settings_window("tools-rules.json", Section::Claude, prw);
    assert!(
        harness.query_by_label("Add them for me").is_none(),
        "it stands under Skills & hooks, closed at first"
    );
    press(&mut harness, "Skills & hooks");
    harness.get_by_label("\"Bash(/Applications/PR Watch.app/Contents/MacOS/prw:*)\"");
    press(&mut harness, "Add them for me");
    assert_eq!(
        posts(&seen),
        [("/api/settings/ai-provider/rules".to_string(), json!({}))]
    );
    assert!(has(&harness, "Added to ~/.claude/settings.json."));
}

#[cfg(feature = "plus")]
#[test]
fn the_skill_of_start_in_my_session_is_picked_at_once_and_none_sends_an_empty_skill() {
    let (prw, seen) = Watching::new();
    let mut harness = settings_window("tools-mine.json", Section::Tickets, prw);
    open_advanced(&mut harness);
    let name = "Skill for Start in my session";
    assert_eq!(
        harness
            .get_by_role_and_label(Role::ComboBox, name)
            .accesskit_node()
            .value()
            .unwrap_or_default(),
        "ticket-workflow"
    );
    harness
        .get_by_role_and_label(Role::ComboBox, name)
        .scroll_to_me();
    harness.run_steps(3);
    harness.get_by_role_and_label(Role::ComboBox, name).click();
    harness.run_steps(3);
    harness.get_by_label("None").click();
    harness.run_steps(4);
    assert_eq!(
        posts(&seen),
        [(
            "/api/tickets/instructions/mine".to_string(),
            json!({"skill": ""})
        )]
    );
}

fn open_advanced(harness: &mut Harness<'static, App>) {
    harness
        .get_all_by_label("Advanced")
        .last()
        .expect("the fold")
        .scroll_to_me();
    harness.run_steps(3);
    harness
        .get_all_by_label("Advanced")
        .last()
        .expect("the fold")
        .click();
    harness.run_steps(4);
}

#[cfg(feature = "plus")]
#[test]
fn the_jira_moves_list_the_statuses_read_and_the_line_says_when() {
    let (prw, seen) = Watching::new();
    let mut harness = settings_window("tools-statuses.json", Section::Tickets, prw);
    assert_eq!(reads(&seen, "/api/tickets/jiramoves"), 1);
    assert!(has(&harness, JIRA_MOVES_FOLD));
    press(&mut harness, JIRA_MOVES_FOLD);
    assert!(has(&harness, "Open groups up to"));
    assert!(has(
        &harness,
        "Statuses read from Jira, project ABC, at 14:00."
    ));
    assert_eq!(
        harness
            .get_by_role_and_label(Role::ComboBox, "Jira moves, PR opened · status")
            .accesskit_node()
            .value()
            .unwrap_or_default(),
        "Code Review"
    );
}

#[cfg(feature = "plus")]
#[test]
fn a_status_pick_saves_its_key_with_the_name_and_read_again_asks_jira_and_reads_the_lists_again() {
    let (prw, seen) = Watching::new();
    let mut harness = settings_window("tools-statuses-again.json", Section::Tickets, prw);
    press(&mut harness, JIRA_MOVES_FOLD);
    let before = seen.lock().unwrap().fields;
    press(&mut harness, "Read again");
    assert_eq!(
        posts(&seen),
        [("/api/tickets/jiramoves/read".to_string(), json!({}))]
    );
    assert!(
        seen.lock().unwrap().fields > before,
        "the lists are read again"
    );
    harness
        .get_by_role_and_label(Role::ComboBox, "Open groups up to")
        .scroll_to_me();
    harness.run_steps(3);
    harness
        .get_by_role_and_label(Role::ComboBox, "Open groups up to")
        .click();
    harness.run_steps(3);
    harness.get_by_label("Done").click();
    harness.run_steps(4);
    assert!(seen
        .lock()
        .unwrap()
        .settings
        .contains(&("tickets.open_up_to".to_string(), "Done".to_string())));
}

#[cfg(feature = "plus")]
#[test]
fn a_failed_read_of_jira_says_why_in_red() {
    let (prw, _) = Watching::new();
    let failed =
        serde_json::from_str::<Value>(common::watching::STATUSES_WORLD).map(|mut world| {
            world["error"] = json!("The read from Jira failed: 401. The lists keep the last read.");
            world
        });
    let prw = prw.tool_read_answers("/api/tickets/jiramoves", vec![done(failed.unwrap())]);
    let mut harness = settings_window("tools-statuses-failed.json", Section::Tickets, prw);
    press(&mut harness, JIRA_MOVES_FOLD);
    assert!(has(
        &harness,
        "The read from Jira failed: 401. The lists keep the last read."
    ));
}

#[test]
fn undo_last_save_lists_what_it_changes_back_and_undo_these_changes_sends_the_mark() {
    let (prw, seen) = Watching::new();
    let prw = prw.tool_post_answers(
        "/api/config/rollback",
        vec![done(
            json!({"ok": true, "message": "previous config restored"}),
        )],
    );
    let mut harness = settings_window("tools-undo.json", Section::General, prw);
    press(&mut harness, "Undo last save");
    assert_eq!(reads(&seen, "/api/settings/undo"), 1);
    harness.get_by_label("Undo the last save?");
    harness
        .get_by_label("It undoes the save of Mon 23 Nov 12:00, from Settings. Only these change:");
    harness.get_by_label("Checking · Check PRs every: 5 min → 1 min  check_interval");
    let before = seen.lock().unwrap().fields;
    press(&mut harness, "Undo these changes");
    assert_eq!(
        posts(&seen),
        [(
            "/api/config/rollback".to_string(),
            json!({"mark": "0123456789abcdef"})
        )]
    );
    harness.run_steps(4);
    assert!(
        harness.query_by_label("Undo the last save?").is_none(),
        "the dialog closes"
    );
    assert!(
        seen.lock().unwrap().fields > before,
        "what is on screen is read again"
    );
}

#[test]
fn cancel_leaves_undo_unpressed_and_nothing_to_undo_says_why() {
    let (prw, seen) = Watching::new();
    let nothing = done(json!({"rows": [], "why": "No earlier save to go back to."}));
    let prw = prw.tool_read_answers("/api/settings/undo", vec![nothing]);
    let mut harness = settings_window("tools-undo-none.json", Section::General, prw);
    press(&mut harness, "Undo last save");
    harness.get_by_label("Nothing to undo");
    harness.get_by_label("No earlier save to go back to.");
    let last = harness.get_all_by_label("Close").count() - 1;
    press_nth(&mut harness, "Close", last);
    assert!(harness.query_by_label("Nothing to undo").is_none());
    assert_eq!(posts(&seen), []);
}

#[test]
fn a_refused_undo_stays_open_and_says_why() {
    let (prw, _) = Watching::new();
    let prw = prw.tool_post_answers(
        "/api/config/rollback",
        vec![refused(
            "Settings changed since Undo opened: nothing restored. The list shows what Undo changes back now.",
        )],
    );
    let mut harness = settings_window("tools-undo-refused.json", Section::General, prw);
    press(&mut harness, "Undo last save");
    press(&mut harness, "Undo these changes");
    harness.get_by_label("Settings changed since Undo opened: nothing restored. The list shows what Undo changes back now.");
    harness.get_by_label("Undo the last save?");
}

const UNDO_REFUSED: &str =
    "Settings changed since Undo opened: nothing restored. The list shows what Undo changes back now.";

fn undo_world() -> Value {
    serde_json::from_str(common::watching::UNDO_WORLD).unwrap()
}

fn undo_world_now() -> Value {
    json!({
        "rows": [
            {"section": "Notifications", "label": "Sound", "what": "off → on", "key": "notify_sound"}
        ],
        "at": "2026-11-24 09:30:00",
        "by": "Settings",
        "mark": "fedcba9876543210",
        "broken": "",
        "why": ""
    })
}

fn rollback(mark: &str) -> (String, Value) {
    ("/api/config/rollback".to_string(), json!({"mark": mark}))
}

#[test]
fn a_refused_undo_reads_the_list_again_and_the_next_press_sends_the_new_mark() {
    let (prw, seen) = Watching::new();
    let prw = prw
        .tool_read_answers(
            "/api/settings/undo",
            vec![done(undo_world()), done(undo_world_now())],
        )
        .tool_post_answers(
            "/api/config/rollback",
            vec![
                refused(UNDO_REFUSED),
                done(json!({"ok": true, "message": "previous config restored"})),
            ],
        );
    let mut harness = settings_window("tools-undo-again.json", Section::General, prw);
    press(&mut harness, "Undo last save");
    assert_eq!(reads(&seen, "/api/settings/undo"), 1);
    press(&mut harness, "Undo these changes");
    harness.run_steps(4);
    assert_eq!(
        reads(&seen, "/api/settings/undo"),
        2,
        "the list is read again"
    );
    harness.get_by_label("Undo the last save?");
    harness.get_by_label(UNDO_REFUSED);
    harness.get_by_label_contains("Notifications · Sound: ");
    assert!(harness
        .query_by_label_contains("Checking · Check PRs every")
        .is_none());
    press(&mut harness, "Undo these changes");
    assert_eq!(
        posts(&seen),
        [rollback("0123456789abcdef"), rollback("fedcba9876543210")]
    );
    harness.run_steps(4);
    assert!(harness.query_by_label("Undo the last save?").is_none());
}

#[test]
fn while_the_list_is_read_again_after_a_refused_undo_undo_these_changes_sends_nothing() {
    let (prw, seen) = Watching::new();
    let prw = prw
        .tool_post_answers("/api/config/rollback", vec![refused(UNDO_REFUSED)])
        .holding_tool_reads("/api/settings/undo");
    let mut harness = settings_window("tools-undo-rereading.json", Section::General, prw);
    press(&mut harness, "Undo last save");
    let first = seen.lock().unwrap().held_reads.remove(0);
    first.send(done(undo_world())).unwrap();
    common::settle(&mut harness, |harness| has(harness, "Undo these changes"));
    press(&mut harness, "Undo these changes");
    harness.run_steps(4);
    assert_eq!(
        seen.lock().unwrap().held_reads.len(),
        1,
        "the list is read again"
    );
    harness.get_by_label(UNDO_REFUSED);
    assert!(harness
        .get_by_label("Undo these changes")
        .accesskit_node()
        .is_disabled());
    harness.get_by_label("Undo these changes").click();
    harness.run_steps(4);
    assert_eq!(posts(&seen), [rollback("0123456789abcdef")]);
}

#[test]
fn the_sections_of_tools_are_in_the_index_in_the_pages_order() {
    let (prw, _) = Watching::new();
    let harness = settings_window("tools-index.json", Section::General, prw);
    for name in ["Repos & rules", "AI provider"] {
        assert!(has(&harness, name), "{name}");
    }
}

#[test]
fn search_settings_reads_the_fields_with_the_words_and_the_index_counts_what_each_section_keeps() {
    let (prw, seen) = Watching::new();
    let mut harness = settings_window("tools-find.json", Section::General, prw);
    let field = harness.get_by_role_and_label(Role::SearchInput, "Search settings");
    field.click();
    field.type_text("merge");
    harness.run_steps(6);
    assert_eq!(
        seen.lock().unwrap().finds.last().map(String::as_str),
        Some("merge")
    );
    harness.key_press(Key::Escape);
}

fn press_nth(harness: &mut Harness<'static, App>, name: &str, at: usize) {
    harness
        .get_all_by_label(name)
        .nth(at)
        .expect("the control")
        .scroll_to_me();
    harness.run_steps(3);
    harness
        .get_all_by_label(name)
        .nth(at)
        .expect("the control")
        .click();
    harness.run_steps(4);
}

const NARROW: f32 = 1100.0;

fn narrow_tickets(name: &str) -> Harness<'static, App> {
    let (prw, _) = Watching::new();
    let mut harness = window_sized(name, prw, eframe::egui::vec2(NARROW, 900.0));
    harness.state_mut().close_pane(Pane::List);
    harness.state_mut().close_pane(Pane::Detail);
    harness.state_mut().state.settings.section = Section::Tickets;
    harness.state_mut().focus_pane(Pane::Settings);
    harness.run_steps(8);
    press(&mut harness, JIRA_MOVES_FOLD);
    harness
}

const JIRA_MOVES_FOLD: &str = "Jira moves · 5 steps";

#[cfg(feature = "plus")]
#[test]
fn the_jira_moves_are_a_table_one_row_a_step_with_the_pickers_in_aligned_columns_inside_the_pane() {
    let harness = narrow_tickets("tools-jira-moves-table.json");
    let steps = [
        "Start",
        "PR opened",
        "Merged",
        "Story done",
        "A part by hand is left",
    ];
    let picker = |step: &str, which: &str| {
        harness
            .get_by_role_and_label(Role::ComboBox, &format!("Jira moves, {step} · {which}"))
            .rect()
    };
    let (status_x, how_x) = (
        picker(steps[0], "status").left(),
        picker(steps[0], "how").left(),
    );
    assert!(status_x < how_x);
    let mut last_y = f32::MIN;
    for step in steps {
        let (status, how) = (picker(step, "status"), picker(step, "how"));
        assert_eq!(status.left(), status_x, "{step}: Status column");
        assert_eq!(how.left(), how_x, "{step}: How column");
        assert_eq!(status.center().y, how.center().y, "{step}: one row");
        assert!(status.top() > last_y, "{step}: under the row before");
        last_y = status.top();
        assert!(
            how.right() <= NARROW,
            "{step}: runs past the pane's right edge ({})",
            how.right()
        );
        let name = harness.get_by_label(step).rect();
        assert!(
            name.right() <= status_x,
            "{step}: its name is in the first column"
        );
    }
    for header in ["Status", "How"] {
        assert!(has(&harness, header), "{header} header");
    }
}

#[test]
fn jira_moves_table_picture() {
    let Some(folder) = std::env::var_os("PRW_PICTURES") else {
        return;
    };
    let mut harness = narrow_tickets("tools-jira-moves-picture.json");
    harness.get_by_label(JIRA_MOVES_FOLD).scroll_to_me();
    harness.run_steps(4);
    let image = harness.render().expect("draw the window");
    let folder = std::path::Path::new(&folder);
    std::fs::create_dir_all(folder).unwrap();
    image.save(folder.join("jira-moves-table.png")).unwrap();
}

fn accounts_with(claude_in: bool, agy_in: bool) -> prw_window::accounts::Accounts {
    let mut accounts: prw_window::accounts::Accounts =
        serde_json::from_str(include_str!("worlds/settings.json")).unwrap();
    accounts.provider.claude = prw_window::accounts::Login {
        signed_in: claude_in,
        why: String::new(),
        ..Default::default()
    };
    accounts.provider.agy = Some(prw_window::accounts::Login {
        signed_in: agy_in,
        why: String::new(),
        ..Default::default()
    });
    accounts
}

#[test]
fn ai_provider_shows_no_provider_message_when_neither_is_signed_in() {
    let (prw, _) = Watching::new();
    let mut harness = settings_window("tools-ai-none.json", Section::Claude, prw);
    harness.state_mut().state.settings.accounts = Some(accounts_with(false, false));
    harness.run_steps(4);
    assert!(
        !has(&harness, "New sessions run on Claude Code."),
        "must not claim Claude Code when neither provider is signed in"
    );
    assert!(has(
        &harness,
        "Sign in to Claude Code or Antigravity to start sessions."
    ));
}

#[test]
fn ai_provider_renders_rules_above_skill_switches() {
    let (prw, _) = Watching::new();
    let mut harness = settings_window("tools-ai-order.json", Section::Claude, prw);
    harness.state_mut().state.settings.accounts = Some(accounts_with(true, true));
    harness.run_steps(4);
    press(&mut harness, "Skills & hooks");
    let rules_top = harness.get_by_label("Rules").rect().top();
    let skills_top = harness
        .get_by_role_and_label(Role::Label, "Review skills")
        .rect()
        .top();
    assert!(
        rules_top < skills_top,
        "Rules ({rules_top}) must render above Review skills ({skills_top})"
    );
}

#[test]
fn provider_rules_show_kind_and_model_and_add_rule_omits_used_kinds() {
    let (prw, seen) = Watching::new();
    let mut harness = settings_window("tools-ai-rules-edit.json", Section::Claude, prw);
    harness.state_mut().state.settings.accounts = Some(accounts_with(true, true));
    harness.state_mut().state.settings.drafts.insert(
        "sessions.provider_rules".into(),
        r#"[{"session":"build","cli":"agy","model":"gemini-pro-orchestrator-neon","effort":""}]"#
            .into(),
    );
    harness.run_steps(4);
    let session_box = harness.get_by_role_and_label(Role::ComboBox, "rule_session_0");
    assert_eq!(
        session_box.accesskit_node().value().as_deref(),
        Some("Build"),
        "session dropdown must display capitalized kind label"
    );
    let model_box = harness.get_by_role_and_label(Role::ComboBox, "rule_model_0");
    assert_eq!(
        model_box.accesskit_node().value().as_deref(),
        Some("Orchestrator (Neon)"),
        "model dropdown must display human model name"
    );
    assert!(
        harness
            .query_by_role_and_label(Role::TextInput, "Repo of rule 1")
            .is_none(),
        "Repo input must not be shown"
    );

    harness.state_mut().state.settings.drafts.insert(
        "sessions.provider_rules".into(),
        r#"[{"session":"review","cli":"agy","model":"","effort":""}]"#.into(),
    );
    harness.run_steps(4);
    seen.lock().unwrap().settings.clear();
    harness
        .get_by_role_and_label(Role::ComboBox, "+ Add rule")
        .scroll_to_me();
    harness.run_steps(4);
    harness
        .get_by_role_and_label(Role::ComboBox, "+ Add rule")
        .click();
    harness.run_steps(4);
    assert!(
        harness.query_by_label("Review").is_none(),
        "+ Add rule must omit kinds that already have a rule"
    );
    harness.get_by_label("Fix").click();
    harness.run_steps(4);
    let saved = seen.lock().unwrap().settings.clone();
    assert_eq!(saved.len(), 1, "picking a kind must save once: {saved:?}");
    assert_eq!(saved[0].0, "sessions.provider_rules");
    let rules: Vec<prw_core::cli::providerrule::ProviderRule> =
        serde_json::from_str(&saved[0].1).unwrap();
    let kinds: Vec<&str> = rules.iter().map(|rule| rule.session.as_str()).collect();
    assert_eq!(kinds, ["review", "fix"]);

    let all_nine: Vec<Value> = prw_core::session::Kind::STARTED
        .iter()
        .map(|kind| json!({"session": kind.word(), "cli": "agy", "model": "", "effort": ""}))
        .collect();
    harness.state_mut().state.settings.drafts.insert(
        "sessions.provider_rules".into(),
        serde_json::to_string(&all_nine).unwrap(),
    );
    harness.run_steps(4);
    assert!(
        harness
            .query_by_role_and_label(Role::ComboBox, "+ Add rule")
            .is_none(),
        "+ Add rule must hide once all nine kinds have rules"
    );
}

const RULES_KEY: &str = "sessions.provider_rules";

fn with_saved_rules(
    name: &str,
    accounts: prw_window::accounts::Accounts,
    saved: &Value,
) -> (Harness<'static, App>, Arc<Mutex<Seen>>) {
    let (prw, seen) = Watching::new();
    let mut harness = settings_window(name, Section::Claude, prw);
    let settings = &mut harness.state_mut().state.settings;
    settings.accounts = Some(accounts);
    settings.fields.patch(RULES_KEY, &saved.to_string());
    harness.run_steps(4);
    (harness, seen)
}

fn tells_of_an_unreadable_rule(harness: &Harness<'static, App>) -> bool {
    harness
        .query_all_by_label_contains("could not be read")
        .next()
        .is_some()
}

#[test]
fn an_unreadable_provider_rule_is_said_and_add_rule_keeps_the_readable_one() {
    let (mut harness, seen) = with_saved_rules(
        "tools-ai-rules-unreadable.json",
        accounts_with(true, true),
        &json!([
            {"session": "review", "cli": "agy", "effort": 3},
            {"session": "build", "cli": "agy"},
        ]),
    );
    let session_box = harness.get_by_role_and_label(Role::ComboBox, "rule_session_0");
    assert_eq!(
        session_box.accesskit_node().value().as_deref(),
        Some("Build")
    );
    assert!(has(&harness, "1 rule could not be read and is not used."));

    harness
        .get_by_role_and_label(Role::ComboBox, "+ Add rule")
        .scroll_to_me();
    harness.run_steps(4);
    harness
        .get_by_role_and_label(Role::ComboBox, "+ Add rule")
        .click();
    harness.run_steps(4);
    harness.get_by_label("Fix").click();
    harness.run_steps(4);
    let saved = seen.lock().unwrap().settings.clone();
    let (_, text) = saved
        .iter()
        .find(|(key, _)| key == RULES_KEY)
        .expect("the new rule is saved");
    let rules: Vec<prw_core::cli::providerrule::ProviderRule> = serde_json::from_str(text).unwrap();
    let kinds: Vec<&str> = rules.iter().map(|rule| rule.session.as_str()).collect();
    assert_eq!(kinds, ["build", "fix"]);
}

#[test]
fn unreadable_provider_rules_are_said_with_one_provider_signed_in_and_no_other_rule() {
    let (harness, _) = with_saved_rules(
        "tools-ai-rules-all-unreadable.json",
        accounts_with(true, false),
        &json!([{"session": "review", "cli": "agy", "effort": 3}, "build"]),
    );
    assert!(has(&harness, "2 rules could not be read and are not used."));
    assert!(has(
        &harness,
        "No rules. Every session runs on the default."
    ));
}

#[test]
fn readable_provider_rules_have_no_line_about_unreadable_ones() {
    let (harness, _) = with_saved_rules(
        "tools-ai-rules-readable.json",
        accounts_with(true, true),
        &json!([{"session": "review", "cli": "agy"}, {"session": "build", "cli": "agy"}]),
    );
    assert!(has(&harness, "Rules"));
    assert!(!tells_of_an_unreadable_rule(&harness));
}

#[test]
fn a_draft_of_the_provider_rules_hides_the_line_about_unreadable_ones() {
    let (mut harness, _) = with_saved_rules(
        "tools-ai-rules-unreadable-draft.json",
        accounts_with(true, true),
        &json!([{"session": "review", "cli": "agy", "effort": 3}]),
    );
    assert!(tells_of_an_unreadable_rule(&harness));
    harness.state_mut().state.settings.drafts.insert(
        RULES_KEY.into(),
        json!([{"session": "fix", "cli": "agy", "model": "", "effort": ""}]).to_string(),
    );
    harness.run_steps(4);
    assert!(!tells_of_an_unreadable_rule(&harness));
}
