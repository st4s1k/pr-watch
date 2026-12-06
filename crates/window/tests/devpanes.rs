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

#[test]
fn dev_tray_menu_lists_runner_rows_and_controls() {
    use prw_window::traymenu::{Choice, Entry, TrayMenu};

    let shown = prw_dev::tray::menu::Shown::of(&board_fixture());
    let menu = TrayMenu {
        answer: None,
        lost: None,
        checking: false,
        login_on: Some(true),
    };
    let entries = menu.entries_with_dev(Some(&shown));
    assert!(
        entries.iter().any(|entry| matches!(
            entry,
            Entry::Item {
                choice: Choice::DevPauseAll,
                ..
            }
        )),
        "{entries:?}"
    );
    assert!(
        entries.iter().any(|entry| matches!(
            entry,
            Entry::Item {
                choice: Choice::DevStopNow,
                ..
            }
        )),
        "{entries:?}"
    );
    assert!(
        entries.iter().any(|entry| matches!(
            entry,
            Entry::Item {
                choice: Choice::DevStopAfter,
                ..
            }
        )),
        "{entries:?}"
    );
    assert_eq!(
        Choice::named(Choice::DevPauseAll.name()),
        Some(Choice::DevPauseAll)
    );
}

#[test]
fn set_board_keeps_live_off_so_tick_does_not_revive_watchdog() {
    use prw_window::devpanes::DevPanes;

    let mut panes = DevPanes::new();
    panes.set_board(Board::new(board_fixture()));
    assert!(!panes.is_live());

    let ctx = eframe::egui::Context::default();
    panes.tick(&ctx);
    assert!(!panes.is_live());
    assert!(!panes.has_revived());
}

#[test]
fn dev_restart_answered_quits_app_instead_of_hiding() {
    let mut harness = open_with_board("dev-restart-quit.json");
    prw_dev::restart::answered(
        harness.state_mut().state.dev_panes.board_mut().unwrap(),
        true,
    );
    harness.run_steps(2);
    assert!(!harness.state().is_hidden());

    harness
        .input_mut()
        .viewports
        .entry(eframe::egui::ViewportId::ROOT)
        .or_default()
        .events
        .push(eframe::egui::ViewportEvent::Close);
    harness.run_steps(2);
    assert!(!harness.state().is_hidden());
}

#[test]
fn dev_stop_now_from_tray_asks_before_running_even_without_dev_pane_open() {
    use prw_dev::Recorder;
    use prw_window::appmenu::AppMenu;
    use prw_window::tray::{Bar, Item, Listen, Tray};
    use prw_window::traymenu::{Choice, Entry};
    use prw_window::window::Window;
    use std::sync::{Arc, Mutex};

    struct NoopItem;
    impl Item for NoopItem {
        fn set_icon(&self, _rgba: Vec<u8>, _side: u32, _template: bool) {}
        fn set_title(&self, _title: &str) {}
        fn set_tooltip(&self, _tip: &str) {}
        fn set_menu(&self, _entries: &[Entry]) {}
        fn set_app_menu(&self, _menu: &AppMenu) {}
    }

    struct CaptureBar(Arc<Mutex<Option<std::sync::mpsc::Sender<Choice>>>>);
    impl Bar for CaptureBar {
        fn item(&self, _autosave_name: &str, listen: Listen) -> Option<Box<dyn Item>> {
            *self.0.lock().unwrap() = Some(listen.choices);
            Some(Box::new(NoopItem))
        }
    }

    let choices_tx = Arc::new(Mutex::new(None));
    let bar = CaptureBar(Arc::clone(&choices_tx));
    let recorder = Arc::new(Recorder::new());
    let board = Board::running(board_fixture(), Arc::clone(&recorder) as Arc<_>);
    let (prw, _) = Watching::new();
    let layout = common::watching::fresh("dev-stop-now-confirm.json");
    let mut harness = Harness::builder()
        .with_size(vec2(1400.0, 900.0))
        .with_context_setup(Window::setup)
        .with_accessibility_check(true)
        .build_eframe(move |_cc| {
            let mut app = App::new(layout, Box::new(prw)).with_tray(Tray::new(Box::new(bar)));
            app.state.dev_panes.set_board(board);
            app
        });
    harness.run_steps(4);

    let sender = choices_tx.lock().unwrap().clone().unwrap();
    sender.send(Choice::DevStopNow).unwrap();
    harness.run_steps(4);

    assert!(
        recorder.calls().is_empty(),
        "Stop now ran without confirmation: {:?}",
        recorder.calls()
    );
    harness.get_by_label("Stop now").click();
    harness.run_steps(4);

    for _ in 0..40 {
        if !recorder.calls().is_empty() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(25));
    }
    assert_eq!(recorder.calls(), vec!["stop-all now".to_string()]);
}

#[test]
fn dev_restart_quits_without_stopping_watcher() {
    use prw_window::around::Around;
    use prw_window::loginitem::{Login, LoginItem, LoginState};
    use prw_window::shell::Shell;
    use prw_window::systemerror::SystemError;
    use prw_window::window::Window;
    use std::sync::mpsc::{channel, Receiver};
    use std::sync::{Arc, Mutex};

    struct FakeAround(Arc<Mutex<Vec<&'static str>>>);
    impl Around for FakeAround {
        fn stop_everything(&self) -> Receiver<String> {
            self.0.lock().unwrap().push("stop");
            let (tx, rx) = channel();
            tx.send("stopped".into()).unwrap();
            rx
        }

        fn leaving(&self, _shown: bool) {
            self.0.lock().unwrap().push("leaving");
        }

        fn report(&self, _message: &str, _detail: &str) {
            self.0.lock().unwrap().push("report");
        }

        fn uninstalled(&self) {
            self.0.lock().unwrap().push("uninstalled");
        }

        fn trash_app(&self) -> Result<(), SystemError> {
            self.0.lock().unwrap().push("trash");
            Ok(())
        }
    }

    struct NoopLogin;
    impl LoginItem for NoopLogin {
        fn state(&self) -> LoginState {
            LoginState::Off
        }

        fn register(&self) -> Result<(), SystemError> {
            Ok(())
        }

        fn unregister(&self) -> Result<(), SystemError> {
            Ok(())
        }

        fn open_settings(&self) {}
    }

    let calls = Arc::new(Mutex::new(Vec::new()));
    let (_tx, swapped) = channel();
    let layout = common::watching::fresh("dev-restart-leaves-watcher.json");
    let shell = Shell::new(
        Box::new(FakeAround(Arc::clone(&calls))),
        Login::new(Box::new(NoopLogin), layout.with_extension("login")),
        swapped,
    );
    let (prw, _) = Watching::new();
    let mut harness = Harness::builder()
        .with_size(vec2(1400.0, 900.0))
        .with_context_setup(Window::setup)
        .build_eframe(move |_cc| {
            let mut app = App::new(layout, Box::new(prw)).with_shell(shell);
            app.state.dev_panes.set_board(Board::new(board_fixture()));
            app
        });
    harness.run_steps(2);
    prw_dev::restart::answered(
        harness.state_mut().state.dev_panes.board_mut().unwrap(),
        true,
    );
    harness.run_steps(2);
    eframe::App::on_exit(harness.state_mut());
    assert!(
        calls.lock().unwrap().is_empty(),
        "dev restart must leave watcher alone: {:?}",
        calls.lock().unwrap()
    );
}
