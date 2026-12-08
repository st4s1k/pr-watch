use crate::common;

use common::window_with;
use eframe::egui;
use egui_kittest::{kittest::Queryable, Harness};
use prw_ui::theme;
use prw_ui::themes::Scheme;
use prw_window::app::App;
use prw_window::tickets::Tickets;
use std::path::Path;

const BLOCKED_WORLD: &str = include_str!("worlds/my-tickets-blocked.json");

fn blocked_window(name: &str) -> Harness<'static, App> {
    let tickets = Tickets::parse(BLOCKED_WORLD).expect("valid blocked world");
    let (harness, _, _) = window_with(name, vec![Ok(tickets)]);
    harness
}

fn height_of(harness: &Harness<'static, App>, title: &str) -> f32 {
    harness
        .get_by_role_and_label(egui::Role::Button, title)
        .rect()
        .height()
}

#[test]
fn a_blocked_row_adds_one_line_with_the_blockers_key_as_a_link() {
    let harness = blocked_window("blocked-line.json");
    assert_eq!(
        height_of(&harness, "Update staging webhook secret"),
        theme::TICKET_ROW + theme::SUB_ROW,
        "the first line, then the blocker line"
    );
    harness.get_by_label("API-3340 ↗");
    harness.get_by_label_contains("Jira: depends on");
}

#[test]
fn a_subtasks_blocker_shows_on_its_own_line() {
    let mut harness = blocked_window("blocked-subtask.json");
    assert!(harness.query_by_label("API-3326 ↗").is_some());
    harness
        .get_by_role_and_label(egui::Role::Button, "Wallet statements export")
        .click();
    harness.run_steps(4);
    assert_eq!(
        harness.query_all_by_label("API-3326 ↗").count(),
        2,
        "the story's subtask names its blocker too"
    );
}

#[test]
fn several_blockers_list_each_one_on_hover() {
    let mut harness = blocked_window("blocked-hover.json");
    assert!(harness
        .query_by_label_contains("depends on API-3312 · To Do")
        .is_none());
    harness.get_by_label_contains("and 3 more").hover();
    harness.run_steps(8);
    harness.get_by_label_contains("depends on API-3312 · To Do");
}

#[test]
fn blocked_lines_pictures() {
    let Some(folder) = std::env::var_os("PRW_PICTURES") else {
        return;
    };
    let folder = Path::new(&folder);
    std::fs::create_dir_all(folder).unwrap();
    for (dark, suffix) in [(true, "dark"), (false, "light")] {
        let mut harness = blocked_window(&format!("blocked-picture-{suffix}.json"));
        theme::install(&harness.ctx, Scheme::default_for(dark).palette);
        harness
            .get_by_role_and_label(egui::Role::Button, "Wallet statements export")
            .click();
        harness.run_steps(4);
        harness.get_by_label_contains("and 3 more").hover();
        harness.run_steps(8);
        let image = harness.render().expect("draw the blocked lines");
        image
            .save(folder.join(format!("my-tickets-blocked-{suffix}.png")))
            .unwrap();
    }
}
