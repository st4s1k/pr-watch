use crate::common;

use common::watching::{usage_world, window_on, Watching};
use eframe::egui::vec2;
use egui_kittest::{
    kittest::{NodeT, Queryable},
    Harness,
};
use prw_dev::Board;
use prw_window::app::App;
use prw_window::appmenu::AppMenu;
use prw_window::framelayout::FrameLayout;
use prw_window::menuaction::MenuAction;
use prw_window::pane::Pane;
use prw_window::tool::Tool;
use serde_json::json;
use std::path::Path;

const DEV_PANES: [Pane; 12] = [
    Pane::BuildUsage,
    Pane::Runners,
    Pane::BuildSettings,
    Pane::Jobs,
    Pane::Sources,
    Pane::BuildNotifications,
    Pane::BuildErrors,
    Pane::BuildSessions,
    Pane::Released,
    Pane::Lanes,
    Pane::Topics,
    Pane::Digs,
];

const DEV_TOOLS: [Tool; 12] = [
    Tool::BuildUsage,
    Tool::Runners,
    Tool::BuildSettings,
    Tool::Jobs,
    Tool::Sources,
    Tool::BuildNotifications,
    Tool::BuildErrors,
    Tool::BuildSessions,
    Tool::Released,
    Tool::Lanes,
    Tool::Topics,
    Tool::Digs,
];

fn board_fixture() -> serde_json::Value {
    json!({
        "now": "12:00",
        "usage": {
            "line": {
                "Ok": {
                    "plan": "Max",
                    "week": 34.5,
                    "week_used": 34.5,
                    "window": 18.0,
                    "window_resets": "14:00",
                    "calendar": 40.0,
                    "pace": "behind",
                    "reset_at": 1764000000
                }
            },
            "series": {
                "Ok": {
                    "now": 1763900000,
                    "reset": 1764000000,
                    "used": [[0.0, 0.0], [3.0, 34.5]],
                    "builds": [[0.0, 0.0], [3.0, 12.0]],
                    "prwatch": [[0.0, 0.0], [3.0, 3.0]]
                }
            },
            "gate": {
                "mode": "calendar",
                "points": 12.0,
                "gap": 0.0,
                "pause_start": 0.0,
                "corner": 0.0,
                "keep_day": 0.0,
                "follow_line": false,
                "spend": 0.0,
                "spend_until": "",
                "spend_at": 0,
                "spend_end": 0,
                "bad": {}
            },
            "held": null,
            "credit": { "Ok": null }
        },
        "settings": {
            "antigravity_on": false,
            "api_credit": false,
            "auto_update": true,
            "lanes": {},
            "jobs": {},
            "by_size": {},
            "orders": { "plan": [], "build": [] }
        },
        "holds": { "lanes": {}, "jobs": {}, "pause": null, "stop": null },
        "runners": {},
        "jobs": { "Ok": [] },
        "lanes": {},
        "queues": {},
        "doneMarks": {},
        "sessions": { "Ok": { "runner": [], "yours": [], "others": [], "cleanup": [], "bad": [], "ps": null } },
        "errors": { "Ok": { "none_yet": true, "rows": [], "bad": [], "counts": { "came_back": 0, "handled_today": 0, "in_progress": 0, "flow": 0 } } },
        "released": { "Ok": { "today": 0, "rows": [], "bad": [] } },
        "shares": { "Ok": null }
    })
}

fn open_with_board(name: &str) -> Harness<'static, App> {
    let (prw, _) = Watching::new();
    let mut harness = window_on(common::watching::fresh(name), prw, vec2(1400.0, 900.0));
    harness
        .state_mut()
        .state
        .dev_panes
        .set_board(Board::new(board_fixture()));
    harness.run_steps(4);
    harness
}

#[test]
fn dev_view_menu_lists_dev_group_and_every_pane_draws() {
    let mut frame = FrameLayout::default();
    let menu = AppMenu::build(&frame, false, true);
    let dev_actions: Vec<Pane> = menu
        .dev_panes
        .iter()
        .filter_map(|item| match item.action {
            MenuAction::Show(pane) => Some(pane),
            _ => None,
        })
        .collect();
    assert_eq!(dev_actions, DEV_PANES);
    for pane in DEV_PANES {
        assert!(
            !menu
                .view_panes
                .iter()
                .any(|item| item.action == MenuAction::Show(pane)),
            "{pane:?} should be only in the Dev group"
        );
    }
    frame.focus_pane(Pane::BuildUsage);
    let opened = AppMenu::build(&frame, false, true);
    let item = opened
        .dev_panes
        .iter()
        .find(|item| item.action == MenuAction::Show(Pane::BuildUsage))
        .unwrap();
    assert!(!item.enabled);

    let mut harness = open_with_board("dev-panes-all.json");
    for tool in DEV_TOOLS {
        harness.state_mut().frame.open_tool(tool);
        harness.run_steps(4);
        assert!(harness.state().on_screen(tool.pane()), "{tool:?} is shown");
        let title = tool.pane().title();
        let count = harness
            .query_all_by_label(title)
            .filter(|node| node.accesskit_node().toggled().is_none())
            .count();
        assert_eq!(count, 1, "{tool:?} shows {title} once");
    }
}

#[test]
fn build_usage_reads_gate_and_app_usage_does_not() {
    let mut harness = open_with_board("dev-build-usage.json");
    harness.state_mut().focus_pane(Pane::BuildUsage);
    harness.run_steps(6);
    harness.get_by_label("Builds may use");
    harness.get_by_role_and_label(eframe::egui::Role::Switch, "Follow the week's line");

    harness.state_mut().close_pane(Pane::BuildUsage);
    harness.state_mut().focus_pane(Pane::Usage);
    harness.run_steps(6);
    harness.get_by_label("Refresh Usage");
    assert!(
        harness.query_by_label("Builds may use").is_none(),
        "app Usage pane must not read state/gate.json"
    );
    let _ = usage_world();
}

#[test]
fn dev_edition_pictures() {
    let Some(folder) = std::env::var_os("PRW_PICTURES") else {
        return;
    };
    let dir = Path::new(&folder);
    std::fs::create_dir_all(dir).unwrap();
    for (suffix, dark) in [("dark", true), ("light", false)] {
        let mut harness = open_with_board(&format!("dev-pic-{suffix}.json"));
        let look = prw_window::appearance::Appearance {
            mode: if dark {
                prw_ui::themes::Mode::Dark
            } else {
                prw_ui::themes::Mode::Light
            },
            ..prw_window::appearance::Appearance::default()
        };
        harness.state_mut().keep_look(look.clone());
        prw_ui::theme::install(&harness.ctx, look.shown(None).palette);
        harness.state_mut().focus_pane(Pane::BuildUsage);
        harness.run_steps(6);
        let dev_img = harness.render().expect("render dev panes");
        dev_img
            .save(dir.join(format!("dev-panes-{suffix}.png")))
            .unwrap();
        dev_img
            .save(dir.join(format!("build-usage-{suffix}.png")))
            .unwrap();
        if dark {
            dev_img.save(dir.join("dev-panes.png")).unwrap();
            dev_img.save(dir.join("build-usage.png")).unwrap();
        }
        harness.state_mut().close_pane(Pane::BuildUsage);
        harness.state_mut().focus_pane(Pane::Usage);
        harness.run_steps(6);
        let usage_img = harness.render().expect("render app usage");
        usage_img
            .save(dir.join(format!("usage-{suffix}.png")))
            .unwrap();
        if dark {
            usage_img.save(dir.join("usage.png")).unwrap();
        }
    }
}
