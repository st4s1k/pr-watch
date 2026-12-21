use crate::common;

use common::fixed::{Fixed, REVIEWS_WORLD, TICKETS_WORLD, WORLD};
use common::window_with;
use eframe::egui;
use egui_kittest::{kittest::Queryable, Harness};
use prw_ui::theme;
use prw_ui::themes::Scheme;
use prw_window::app::App;
use prw_window::blockedline::BlockedLine;
use prw_window::myprs::MyPrs;
use prw_window::tickets::{Note, TicketGroup, TicketRow, Tickets};
use std::path::{Path, PathBuf};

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
    harness.get_by_label("API-8019 ↗");
    harness.get_by_label_contains("Jira: depends on");
}

#[test]
fn a_subtasks_blocker_shows_on_its_own_line() {
    let mut harness = blocked_window("blocked-subtask.json");
    assert!(harness.query_by_label("API-8012 ↗").is_some());
    harness
        .get_by_role_and_label(egui::Role::Button, "Parcel stickers export")
        .click();
    harness.run_steps(4);
    assert_eq!(
        harness.query_all_by_label("API-8012 ↗").count(),
        2,
        "the story's subtask names its blocker too"
    );
}

#[test]
fn several_blockers_list_each_one_on_hover() {
    let mut harness = blocked_window("blocked-hover.json");
    assert!(harness
        .query_by_label_contains("depends on API-8007 · To Do")
        .is_none());
    harness.get_by_label_contains("and 3 more").hover();
    harness.run_steps(8);
    harness.get_by_label_contains("depends on API-8007 · To Do");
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
            .get_by_role_and_label(egui::Role::Button, "Parcel stickers export")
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

#[test]
fn a_pr_cards_merge_after_line_links_its_ticket_and_lists_each_on_hover() {
    let mut data = serde_json::from_str::<MyPrs>(WORLD).expect("valid my-prs world");
    let key = data.band.cards[0].key.clone();
    data.band.cards[0].merge_after = Some(BlockedLine {
        lead: "Merge after ".into(),
        key: "PRJ-9".into(),
        url: "https://jira.example/browse/PRJ-9".into(),
        rest: " · Testing and 1 more".into(),
        text: "Merge after PRJ-9 · Testing and 1 more".into(),
        hover: "Merge after PRJ-9 · Testing\nMerge after PRJ-10 · status unknown".into(),
    });
    let layout = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("merge-after-line.json");
    let _ = std::fs::remove_file(&layout);
    let mut harness = prw_ui::kit_harness::builder(&prw_ui::theme::SPRING_NIGHT, common::setup)
        .with_size(egui::vec2(1400.0, 900.0))
        .build_eframe(move |_cc| {
            let mut app = App::new(
                layout,
                Box::new(Fixed::new(data, TICKETS_WORLD, REVIEWS_WORLD)),
            );
            if key.is_empty() {
                app.state.selected = None;
            } else {
                app.frame.open_tool(prw_window::tool::Tool::Detail);
                app.state.selected = Some(key.clone());
            }
            app
        });
    harness.run_steps(8);
    harness.get_by_label("PRJ-9 ↗");
    assert!(harness
        .query_by_label_contains("Merge after PRJ-10 · status unknown")
        .is_none());
    harness.get_by_label_contains("and 1 more").hover();
    harness.run_steps(8);
    harness.get_by_label_contains("Merge after PRJ-10 · status unknown");
}

#[test]
fn a_waits_on_stage_key_renders_as_a_link_with_arrow_and_opens_on_click() {
    let url = "https://jira.example/browse/TEAM-109";
    let tickets = Tickets {
        count: 1,
        groups: vec![TicketGroup {
            id: "active".into(),
            title: "Active".into(),
            open: true,
            rows: vec![TicketRow {
                key: "TEAM-110".into(),
                title: "Ship checkout fix".into(),
                status: "In Progress".into(),
                tone: "prog".into(),
                stage: Some(Note {
                    text: "Waits on TEAM-109".into(),
                    href: url.into(),
                    ..Note::default()
                }),
                ..TicketRow::default()
            }],
            ..TicketGroup::default()
        }],
        ..Tickets::default()
    };
    let (mut harness, _, _) = window_with("waits-on-link.json", vec![Ok(tickets)]);
    harness.get_by_label("Waits on ");
    harness
        .get_by_role_and_label(egui::Role::Link, "TEAM-109 ↗")
        .click();
    harness.step();
    let opened: Vec<String> = harness
        .output()
        .platform_output
        .commands
        .iter()
        .filter_map(|cmd| match cmd {
            egui::OutputCommand::OpenUrl(open) => Some(open.url.clone()),
            _ => None,
        })
        .collect();
    assert_eq!(opened, vec![url.to_string()]);
}

#[test]
fn a_hover_link_without_an_inline_key_still_renders_as_a_link_with_arrow() {
    let url = "https://jira.example/board";
    let tickets = Tickets {
        count: 1,
        groups: vec![TicketGroup {
            id: "active".into(),
            title: "Active".into(),
            open: true,
            rows: vec![TicketRow {
                key: "TEAM-111".into(),
                title: "Follow up on review".into(),
                status: "In Progress".into(),
                tone: "prog".into(),
                stage: Some(Note {
                    text: "Waits on review".into(),
                    href: url.into(),
                    ..Note::default()
                }),
                ..TicketRow::default()
            }],
            ..TicketGroup::default()
        }],
        ..Tickets::default()
    };
    let (mut harness, _, _) = window_with("waits-on-fallback-link.json", vec![Ok(tickets)]);
    harness
        .get_by_role_and_label(egui::Role::Link, "Waits on review ↗")
        .click();
    harness.step();
    let opened: Vec<String> = harness
        .output()
        .platform_output
        .commands
        .iter()
        .filter_map(|cmd| match cmd {
            egui::OutputCommand::OpenUrl(open) => Some(open.url.clone()),
            _ => None,
        })
        .collect();
    assert_eq!(opened, vec![url.to_string()]);
}
