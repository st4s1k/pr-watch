use crate::common;

use common::watching::{usage_world, window_on, Watching};
use eframe::egui::{accesskit::Role, vec2, ViewportEvent, ViewportId};
use egui_kittest::{
    kittest::{NodeT, Queryable},
    Harness,
};
use prw_dev::session::masters::Masters;
use prw_dev::Board;
use prw_window::app::App;
use prw_window::appmenu::AppMenu;
use prw_window::framelayout::FrameLayout;
use prw_window::menuaction::MenuAction;
use prw_window::pane::Pane;
use prw_window::tool::Tool;
use serde_json::json;
use std::path::Path;

const DEV_PANES: [Pane; 6] = [
    Pane::BuildUsage,
    Pane::BuildActivity,
    Pane::BuildAlerts,
    Pane::Lanes,
    Pane::Topics,
    Pane::BuildSettings,
];

const DEV_TOOLS: [Tool; 5] = [
    Tool::BuildUsage,
    Tool::BuildActivity,
    Tool::BuildAlerts,
    Tool::Topics,
    Tool::BuildSettings,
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
            "on": { "on": [false, false, true, false, false, false] },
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
    harness.get_by_role_and_label(eframe::egui::Role::Switch, "Follow pace to reset");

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
    use image::{imageops, Rgba, RgbaImage};
    use prw_window::icon::AppIcon;

    let Some(folder) = std::env::var_os("PRW_PICTURES") else {
        return;
    };
    let dir = Path::new(&folder);
    std::fs::create_dir_all(dir).unwrap();

    let mut icon_sheet = RgbaImage::from_pixel(640, 560, Rgba([0x2B, 0x2B, 0x30, 255]));
    let big = RgbaImage::from_raw(
        512,
        512,
        AppIcon::render_rgba(AppIcon::DEV_SVG, 512).unwrap(),
    )
    .unwrap();
    let dock =
        RgbaImage::from_raw(64, 64, AppIcon::render_rgba(AppIcon::DEV_SVG, 64).unwrap()).unwrap();
    imageops::overlay(&mut icon_sheet, &big, 24, 24);
    imageops::overlay(&mut icon_sheet, &dock, 552, 248);
    icon_sheet.save(dir.join("dev-icon-after.png")).unwrap();

    let set_theme = |harness: &mut Harness<'static, App>, dark: bool| {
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
    };

    for (suffix, dark) in [("dark", true), ("light", false)] {
        let mut harness = open_with_board(&format!("dev-pic-{suffix}.json"));
        set_theme(&mut harness, dark);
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

        let mut h1 = open_with_board(&format!("after-state1-{suffix}.json"));
        set_theme(&mut h1, dark);
        h1.state_mut().focus_pane(Pane::BuildActivity);
        h1.run_steps(6);
        let s1 = h1.render().expect("render state 1");
        s1.save(dir.join(format!("window-on-after-{suffix}.png")))
            .unwrap();
        s1.save(dir.join(format!("chrome-state1-after-{suffix}.png")))
            .unwrap();
        let stripe_open = imageops::crop_imm(&s1, 0, 34, 150, 170).to_image();

        h1.state_mut().frame.left_labels = false;
        h1.state_mut().frame.right_labels = false;
        h1.run_steps(4);
        let s2_base = h1.render().expect("render uikit stripe");
        let stripe_folded = imageops::crop_imm(&s2_base, 0, 34, 42, 170).to_image();
        let mut ui_kit_icon = RgbaImage::from_pixel(210, 170, Rgba([0x2B, 0x2B, 0x30, 255]));
        imageops::overlay(&mut ui_kit_icon, &stripe_folded, 0, 0);
        imageops::overlay(&mut ui_kit_icon, &stripe_open, 56, 0);
        ui_kit_icon
            .save(dir.join(format!("uikit-icon-after-{suffix}.png")))
            .unwrap();

        h1.get_all_by_role_and_label(eframe::egui::Role::Button, "Show labels")
            .min_by(|a, b| a.rect().left().total_cmp(&b.rect().left()))
            .unwrap()
            .hover();
        h1.run_steps(6);
        h1.render()
            .expect("render state 2")
            .save(dir.join(format!("chrome-state2-after-{suffix}.png")))
            .unwrap();

        let mut h_off = open_with_board(&format!("after-off-{suffix}.json"));
        set_theme(&mut h_off, dark);
        h_off.state_mut().frame.set_dev_tools(false);
        h_off.run_steps(6);
        h_off
            .render()
            .expect("render switch off")
            .save(dir.join(format!("window-off-after-{suffix}.png")))
            .unwrap();

        let mut h3 = open_with_board(&format!("after-state3-{suffix}.json"));
        set_theme(&mut h3, dark);
        h3.state_mut()
            .set_view(prw_window::mainview::MainView::UiKit);
        h3.run_steps(6);
        h3.render()
            .expect("render state 3")
            .save(dir.join(format!("chrome-state3-after-{suffix}.png")))
            .unwrap();

        let (prw4_a, _) = Watching::new();
        let prw4_a = prw4_a.update_answers(vec![Ok(common::watching::update_world())]);
        let mut h4_a = window_on(
            common::watching::fresh(&format!("after-bar1400-{suffix}.json")),
            prw4_a,
            vec2(1400.0, 900.0),
        );
        h4_a.state_mut()
            .state
            .dev_panes
            .set_board(Board::new(board_fixture()));
        set_theme(&mut h4_a, dark);
        h4_a.run_steps(6);
        let img4_a = h4_a.render().expect("render bar 1400");
        let bar_a = imageops::crop_imm(&img4_a, 0, 0, 1400, 34).to_image();

        let (prw4_b, _) = Watching::new();
        let prw4_b = prw4_b.update_answers(vec![Ok(common::watching::update_world())]);
        let mut h4_b = window_on(
            common::watching::fresh(&format!("after-bar1000-{suffix}.json")),
            prw4_b,
            vec2(1000.0, 900.0),
        );
        h4_b.state_mut()
            .state
            .dev_panes
            .set_board(Board::new(board_fixture()));
        set_theme(&mut h4_b, dark);
        h4_b.run_steps(6);
        let img4_b = h4_b.render().expect("render bar 1000");
        let bar_b = imageops::crop_imm(&img4_b, 0, 0, 1000, 34).to_image();

        h4_a.state_mut().frame.set_dev_tools(false);
        h4_a.run_steps(6);
        let img4_c = h4_a.render().expect("render bar off");
        let bar_c = imageops::crop_imm(&img4_c, 0, 0, 1400, 34).to_image();

        let mut comp = RgbaImage::from_pixel(1400, 142, Rgba([0x2B, 0x2B, 0x30, 255]));
        imageops::overlay(&mut comp, &bar_a, 0, 0);
        imageops::overlay(&mut comp, &bar_b, 0, 54);
        imageops::overlay(&mut comp, &bar_c, 0, 108);
        comp.save(dir.join(format!("chrome-state4-after-{suffix}.png")))
            .unwrap();
    }
}

#[test]
fn dev_tray_menu_lists_runner_rows_and_controls() {
    use prw_window::traymenu::{Choice, Entry, TrayMenu};

    let shown = prw_dev::tray::menu::Shown::of(&prw_dev::snapshot::Snapshot::of(&board_fixture()));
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
    panes.tick(&ctx, true);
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
    use std::sync::{Arc, Mutex};

    struct NoopItem;
    impl Item for NoopItem {
        fn set_icon(&self, _rgba: Vec<u8>, _side: u32, _template: bool) {}
        fn set_title(&self, _title: &str) {}
        fn set_tooltip(&self, _tip: &str) {}
        fn set_menu(&self, _entries: &[Entry]) {}
        fn set_app_menu(&self, _menu: &AppMenu) {}
    }

    struct CaptureBar(Arc<Mutex<Option<std::sync::mpsc::SyncSender<Choice>>>>);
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
    let mut harness =
        prw_ui::kit_harness::builder(&prw_ui::theme::SPRING_NIGHT, crate::common::setup)
            .with_size(vec2(1400.0, 900.0))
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
    use std::sync::mpsc::{channel, Receiver};
    use std::sync::{Arc, Mutex};

    struct FakeAround(Arc<Mutex<Vec<&'static str>>>);
    impl Around for FakeAround {
        fn stop_everything(&self, _reason: &str) -> Receiver<String> {
            self.0.lock().unwrap().push("stop");
            let (tx, rx) = channel();
            tx.send("stopped".into()).unwrap();
            rx
        }

        fn leaving(&self, _shown: bool, _reason: &str) -> Receiver<String> {
            self.0.lock().unwrap().push("leaving");
            channel().1
        }

        fn leaving_to(
            &self,
            _bundle: &std::path::Path,
            _shown: bool,
            _reason: &str,
        ) -> Receiver<String> {
            self.0.lock().unwrap().push("leaving_to");
            channel().1
        }

        fn report(&self, _message: &str, _detail: &str) {
            self.0.lock().unwrap().push("report");
        }

        fn uninstalled(&self) {
            self.0.lock().unwrap().push("uninstalled");
        }

        fn app_after_uninstall(&self) -> prw_answers::uninstall::AppFate {
            prw_answers::uninstall::AppFate::Goes
        }

        fn trash_app(&self) -> Result<(), SystemError> {
            self.0.lock().unwrap().push("trash");
            Ok(())
        }

        fn wait_exit(&self, done: Option<Receiver<String>>, reason: &str) {
            let rx = done.unwrap_or_else(|| self.stop_everything(reason));
            let _ = rx.recv();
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
        Login::new(
            Box::new(NoopLogin),
            Box::new(crate::common::FileAsked(layout.with_extension("login"))),
        ),
        swapped,
    );
    let (prw, _) = Watching::new();
    let mut harness =
        prw_ui::kit_harness::builder(&prw_ui::theme::SPRING_NIGHT, crate::common::setup)
            .with_size(vec2(1400.0, 900.0))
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

#[test]
fn dev_tools_default_to_right_top_after_standard_tools_and_omit_lanes() {
    use prw_window::slot::Slot;

    for tool in DEV_TOOLS {
        assert_eq!(tool.default_slot(), Slot::RightTop, "{tool:?}");
    }
    assert_eq!(Tool::ALL.len(), 15);
    assert!(Tool::ALL.iter().all(|t| t.pane() != Pane::Lanes));

    let frame = FrameLayout::default();
    let expected_right_top: Vec<Tool> = [Tool::Repos, Tool::Detail, Tool::ReviewQueue, Tool::Chat]
        .into_iter()
        .chain(DEV_TOOLS)
        .collect();
    assert_eq!(frame.right_top.tools, expected_right_top);
    assert_eq!(frame.right_bottom.tools, Vec::new());
}

#[test]
fn dev_main_views_include_lanes_and_ui_kit_only_when_dev_tools_on() {
    use prw_window::mainview::MainView;

    assert_eq!(
        MainView::shown(true, true),
        &[
            MainView::Reviews,
            MainView::MyPrs,
            MainView::MyTickets,
            MainView::Lanes,
            MainView::UiKit,
        ]
    );
    assert_eq!(
        MainView::shown(false, true),
        &[
            MainView::Reviews,
            MainView::MyPrs,
            MainView::Lanes,
            MainView::UiKit,
        ]
    );
    assert_eq!(
        MainView::shown(true, false),
        &[MainView::Reviews, MainView::MyPrs, MainView::MyTickets]
    );
    assert_eq!(
        MainView::shown(false, false),
        &[MainView::Reviews, MainView::MyPrs]
    );
}

#[test]
fn dev_layout_migration_moves_right_bottom_dev_tools_after_app_tools_and_drops_lanes() {
    use prw_window::slot::Slot;

    let file = common::watching::fresh("dev-migrate.json");
    let old = json!({
        "view": "MyPrs",
        "left_top": {"tools": [], "open": null},
        "right_top": {"tools": ["Repos", "Detail", "ReviewQueue", "Chat"], "open": "Detail"},
        "left_bottom": {"tools": ["Sessions", "Logs", "Activity", "Errors", "Recent"], "open": null},
        "right_bottom": {
            "tools": [
                "BuildUsage", "Runners", "BuildSettings", "Jobs", "Sources",
                "BuildNotifications", "BuildErrors", "BuildSessions", "Released",
                "Lanes", "Topics", "Digs"
            ],
            "open": "Runners"
        }
    });
    std::fs::write(&file, old.to_string()).unwrap();

    let (prw, _) = Watching::new();
    let app = App::new(file, Box::new(prw));
    let expected: Vec<Tool> = [Tool::Repos, Tool::Detail, Tool::ReviewQueue, Tool::Chat]
        .into_iter()
        .chain(DEV_TOOLS)
        .collect();
    assert_eq!(app.frame.right_top.tools, expected);
    assert_eq!(app.frame.right_bottom.tools, Vec::new());
    assert!(Slot::ALL.into_iter().all(|s| app
        .frame
        .slot(s)
        .tools
        .iter()
        .all(|t| t.pane() != Pane::Lanes)));
    assert_eq!(app.frame.version, FrameLayout::VERSION);
    assert!(app.frame.dev_tools);
    assert!(app.frame.left_labels);
    assert!(app.frame.right_labels);
}

#[test]
fn dev_layout_v2_migrates_to_v3_with_app_tools_before_dev_tools() {
    let file = common::watching::fresh("dev-migrate-v2-v3.json");
    let v2 = json!({
        "version": 2,
        "view": "MyPrs",
        "left_top": {"tools": [], "open": null},
        "right_top": {
            "tools": [
                "BuildUsage", "Runners", "BuildSettings", "Jobs", "Sources",
                "BuildNotifications", "BuildErrors", "BuildSessions", "Released",
                "Topics",
                "Repos", "Detail", "ReviewQueue", "Chat"
            ],
            "open": "Detail"
        },
        "left_bottom": {"tools": ["Sessions", "Logs", "Activity", "Errors", "Recent"], "open": null},
        "right_bottom": {"tools": [], "open": null}
    });
    std::fs::write(&file, v2.to_string()).unwrap();

    let (prw, _) = Watching::new();
    let app = App::new(file, Box::new(prw));
    let expected: Vec<Tool> = [Tool::Repos, Tool::Detail, Tool::ReviewQueue, Tool::Chat]
        .into_iter()
        .chain(DEV_TOOLS)
        .collect();
    assert_eq!(app.frame.right_top.tools, expected);
    assert_eq!(app.frame.version, FrameLayout::VERSION);
}

#[test]
fn dev_layout_v2_keeps_user_moved_dev_tool_on_reload() {
    use prw_window::slot::Slot;

    let file = common::watching::fresh("dev-v2-moved.json");
    let mut frame = FrameLayout::default();
    frame.move_tool(Tool::BuildActivity, Slot::LeftTop, 0);
    frame.move_tool(Tool::BuildUsage, Slot::RightBottom, 0);
    std::fs::write(&file, serde_json::to_string(&frame).unwrap()).unwrap();

    let (prw1, _) = Watching::new();
    let app1 = App::new(file.clone(), Box::new(prw1));
    assert_eq!(app1.frame.slot_of(Tool::BuildActivity), Some(Slot::LeftTop));
    assert_eq!(
        app1.frame.slot_of(Tool::BuildUsage),
        Some(Slot::RightBottom)
    );

    let (prw2, _) = Watching::new();
    let app2 = App::new(file, Box::new(prw2));
    assert_eq!(app2.frame.slot_of(Tool::BuildActivity), Some(Slot::LeftTop));
    assert_eq!(
        app2.frame.slot_of(Tool::BuildUsage),
        Some(Slot::RightBottom)
    );
}

#[test]
fn dev_layout_v3_migrates_to_v4_with_aliases_dedup_canonical_order_and_open() {
    use prw_window::slot::Slot;

    let cases = [
        ("Jobs", Tool::BuildActivity),
        ("BuildErrors", Tool::BuildAlerts),
        ("Digs", Tool::Topics),
        ("Sources", Tool::BuildSettings),
    ];
    for (old_open, want_open) in cases {
        let file = common::watching::fresh(&format!("dev-migrate-v3-v4-{old_open}.json"));
        let v3 = json!({
            "version": 3,
            "view": "MyPrs",
            "left_top": {"tools": [], "open": null},
            "right_top": {
                "tools": [
                    "Repos", "Detail", "ReviewQueue", "Chat",
                    "BuildUsage", "Runners", "BuildSettings", "Jobs", "Sources",
                    "BuildNotifications", "BuildErrors", "BuildSessions", "Released",
                    "Topics", "Digs"
                ],
                "open": old_open
            },
            "left_bottom": {"tools": ["Sessions", "Logs", "Activity", "Errors", "Recent"], "open": null},
            "right_bottom": {"tools": [], "open": null}
        });
        std::fs::write(&file, v3.to_string()).unwrap();

        let (prw, _) = Watching::new();
        let app = App::new(file, Box::new(prw));
        let expected: Vec<Tool> = [Tool::Repos, Tool::Detail, Tool::ReviewQueue, Tool::Chat]
            .into_iter()
            .chain(DEV_TOOLS)
            .collect();
        assert_eq!(app.frame.right_top.tools, expected);
        assert_eq!(app.frame.right_top.open, Some(want_open));
        assert_eq!(app.frame.version, FrameLayout::VERSION);
    }

    let moved_file = common::watching::fresh("dev-migrate-v3-v4-moved.json");
    let moved_v3 = json!({
        "version": 3,
        "view": "MyPrs",
        "left_top": {"tools": ["Sources"], "open": "Sources"},
        "right_top": {
            "tools": [
                "Repos", "Detail", "ReviewQueue", "Chat",
                "BuildUsage", "Runners", "Jobs",
                "BuildNotifications", "BuildErrors", "BuildSessions", "Released",
                "Topics", "Digs"
            ],
            "open": "BuildNotifications"
        },
        "left_bottom": {"tools": ["Sessions", "Logs", "Activity", "Errors", "Recent"], "open": null},
        "right_bottom": {"tools": [], "open": null}
    });
    std::fs::write(&moved_file, moved_v3.to_string()).unwrap();

    let (prw, _) = Watching::new();
    let app = App::new(moved_file, Box::new(prw));
    assert_eq!(app.frame.slot_of(Tool::BuildSettings), Some(Slot::LeftTop));
    assert_eq!(app.frame.left_top.open, Some(Tool::BuildSettings));
    assert_eq!(app.frame.right_top.open, Some(Tool::BuildAlerts));
    assert_eq!(
        app.frame.right_top.tools,
        vec![
            Tool::Repos,
            Tool::Detail,
            Tool::ReviewQueue,
            Tool::Chat,
            Tool::BuildUsage,
            Tool::BuildActivity,
            Tool::BuildAlerts,
            Tool::Topics,
        ]
    );
}

#[test]
fn dev_tools_switch_persists_and_clamps_saved_dev_views_when_off() {
    use prw_window::mainview::MainView;

    for saved_view in ["Lanes", "UiKit"] {
        let file = common::watching::fresh(&format!("dev-switch-{saved_view}.json"));
        let raw = json!({
            "version": FrameLayout::VERSION,
            "view": saved_view,
            "dev_tools": false,
            "left_top": {"tools": [], "open": null},
            "right_top": {"tools": ["Repos", "Detail", "ReviewQueue", "Chat"], "open": "Detail"},
            "left_bottom": {"tools": ["Sessions", "Logs", "Activity", "Errors", "Recent"], "open": null},
            "right_bottom": {"tools": [], "open": null}
        });
        std::fs::write(&file, raw.to_string()).unwrap();
        let (prw, _) = Watching::new();
        let app = App::new(file, Box::new(prw));
        assert!(!app.frame.dev_tools);
        assert_eq!(app.frame.view, MainView::MyPrs);
    }

    let legacy_file = common::watching::fresh("dev-switch-legacy.json");
    let legacy = json!({
        "view": "MyPrs",
        "left_top": {"tools": [], "open": null},
        "right_top": {"tools": ["Repos", "Detail", "ReviewQueue", "Chat"], "open": "Detail"},
        "left_bottom": {"tools": ["Sessions", "Logs", "Activity", "Errors", "Recent"], "open": null},
        "right_bottom": {"tools": [], "open": null}
    });
    std::fs::write(&legacy_file, legacy.to_string()).unwrap();
    let (prw, _) = Watching::new();
    let app = App::new(legacy_file, Box::new(prw));
    assert!(app.frame.dev_tools);
}

#[test]
fn dev_chrome_shows_lanes_uikit_separators_strip_and_switch_toggles_them() {
    use eframe::egui::epaint::Shape;
    use eframe::egui::{accesskit::Toggled, Role};

    let mut harness = open_with_board("dev-chrome-all.json");

    let lanes_btn = harness
        .query_all_by_label("Lanes")
        .find(|n| n.accesskit_node().toggled().is_some())
        .expect("Lanes button in left stripe");
    let uikit_btn = harness
        .query_all_by_label("UI kit")
        .find(|n| n.accesskit_node().toggled().is_some())
        .expect("UI kit button in left stripe");
    let my_prs_btn = harness
        .query_all_by_label("My PRs")
        .find(|n| n.accesskit_node().toggled().is_some())
        .expect("My PRs button in left stripe");
    assert!(my_prs_btn.rect().bottom() <= lanes_btn.rect().top());
    assert!(lanes_btn.rect().bottom() <= uikit_btn.rect().top());

    let chat_btn = harness
        .query_all_by_label("Chat")
        .find(|n| n.accesskit_node().toggled().is_some())
        .expect("Chat button in right stripe");
    let dev_chat_btn = harness
        .query_all_by_label("Dev chat")
        .find(|n| n.accesskit_node().toggled().is_some())
        .expect("Dev chat button in right stripe");
    assert!(chat_btn.rect().bottom() <= dev_chat_btn.rect().top());

    let has_line_between = |top: f32, bottom: f32, left: f32, right: f32| {
        harness
            .output()
            .shapes
            .iter()
            .any(|clipped| match &clipped.shape {
                Shape::LineSegment { points, .. } => {
                    (points[0].y - points[1].y).abs() < 1.0
                        && points[0].y >= top
                        && points[0].y <= bottom
                        && points[0].x >= left
                        && points[1].x <= right
                }
                _ => false,
            })
    };
    assert!(
        has_line_between(
            my_prs_btn.rect().bottom() - 1.0,
            lanes_btn.rect().top() + 1.0,
            0.0,
            lanes_btn.rect().right() + 20.0
        ),
        "left stripe separator between My PRs and Lanes"
    );
    assert!(
        has_line_between(
            chat_btn.rect().bottom() - 1.0,
            dev_chat_btn.rect().top() + 1.0,
            dev_chat_btn.rect().left() - 20.0,
            1400.0
        ),
        "right stripe separator between Chat and Dev chat"
    );

    let sw = harness.get_by_role_and_label(Role::CheckBox, "Dev tools");
    assert_eq!(sw.accesskit_node().toggled(), Some(Toggled::True));
    assert!(harness.query_by_label_contains("Done").is_some());
    assert!(harness.query_by_label("Load").is_some());

    lanes_btn.click();
    harness.run_steps(4);
    assert_eq!(harness.state().frame.middle_pane(), Pane::Lanes);
    assert!(harness.state().on_screen(Pane::Lanes));

    harness
        .query_all_by_label("UI kit")
        .find(|n| n.accesskit_node().toggled().is_some())
        .unwrap()
        .click();
    harness.run_steps(4);
    assert_eq!(harness.state().frame.middle_pane(), Pane::UiKit);
    assert!(harness
        .query_by_role_and_label(Role::Button, "Plain button")
        .is_some());

    harness
        .query_all_by_label("Build activity")
        .find(|n| n.accesskit_node().toggled().is_some())
        .unwrap()
        .click();
    harness.run_steps(4);
    let activity_rect = harness
        .state()
        .pane_rect(Pane::BuildActivity)
        .expect("Build activity opened");
    assert!(
        activity_rect.center().x > 700.0,
        "Build activity opens in right panel"
    );
    harness.get_by_label("Pause all");
    assert!(
        harness
            .query_all_by_label("Load")
            .all(|n| !activity_rect.contains(n.rect().center())),
        "Load is not inside Build activity pane"
    );

    harness
        .get_by_role_and_label(Role::CheckBox, "Dev tools")
        .click();
    harness.run_steps(4);
    let sw_off = harness.get_by_role_and_label(Role::CheckBox, "Dev tools");
    assert_eq!(sw_off.accesskit_node().toggled(), Some(Toggled::False));
    assert!(harness.query_by_label("Lanes").is_none());
    assert!(harness.query_by_label("UI kit").is_none());
    assert!(harness.query_by_label("Build usage").is_none());
    assert!(harness.query_by_label_contains("Done").is_none());
    assert!(harness.query_by_label("Load").is_some());
    assert!(harness.query_by_label_contains("Status").is_some());
    assert_eq!(harness.state().frame.middle_pane(), Pane::List);
}

#[test]
fn dev_drag_while_dev_tools_off_reorders_visible_tabs_without_interleaving_dev_tools() {
    use eframe::egui::{epaint::Shape, pos2};
    use prw_window::slot::Slot;

    let mut frame = FrameLayout::default();
    frame.set_dev_tools(false);

    frame.move_tool(Tool::Repos, Slot::RightTop, 1);
    let expected_1: Vec<Tool> = [Tool::Detail, Tool::Repos, Tool::ReviewQueue, Tool::Chat]
        .into_iter()
        .chain(DEV_TOOLS)
        .collect();
    assert_eq!(frame.right_top.tools, expected_1);

    frame.move_tool(Tool::Chat, Slot::RightTop, 0);
    let expected_2: Vec<Tool> = [Tool::Chat, Tool::Detail, Tool::Repos, Tool::ReviewQueue]
        .into_iter()
        .chain(DEV_TOOLS)
        .collect();
    assert_eq!(frame.right_top.tools, expected_2);

    frame.move_tool(Tool::Sessions, Slot::RightTop, 4);
    let expected_3: Vec<Tool> = [
        Tool::Chat,
        Tool::Detail,
        Tool::Repos,
        Tool::ReviewQueue,
        Tool::Sessions,
    ]
    .into_iter()
    .chain(DEV_TOOLS)
    .collect();
    assert_eq!(frame.right_top.tools, expected_3);

    let mut harness = open_with_board("dev-drag-off.json");
    harness.state_mut().frame.set_dev_tools(false);
    harness.run_steps(4);

    let repos_rect = harness
        .query_all_by_label("Repos")
        .find(|n| n.accesskit_node().toggled().is_some())
        .expect("Repos button in right stripe")
        .rect();
    let detail_rect = harness
        .query_all_by_label("Detail")
        .find(|n| n.accesskit_node().toggled().is_some())
        .expect("Detail button in right stripe")
        .rect();

    let from = repos_rect.center();
    let to = pos2(detail_rect.center().x, detail_rect.bottom() + 2.0);
    harness.hover_at(from);
    harness.step();
    harness.drag_at(from);
    harness.step();
    harness.hover_at(from + (to - from) * 0.5);
    harness.step();
    harness.hover_at(to);
    harness.step();
    harness.drop_at(to);
    harness.run_steps(4);

    assert_eq!(harness.state().frame.right_top.tools, expected_1);

    harness.state_mut().frame.set_dev_tools(true);
    harness.run_steps(4);
    let last_app_rect = harness
        .query_all_by_label("Chat")
        .find(|n| n.accesskit_node().toggled().is_some())
        .expect("Chat button in right stripe")
        .rect();
    let dev_chat_rect = harness
        .query_all_by_label("Dev chat")
        .find(|n| n.accesskit_node().toggled().is_some())
        .expect("Dev chat button in right stripe")
        .rect();
    let sep_count = harness
        .output()
        .shapes
        .iter()
        .filter(|clipped| match &clipped.shape {
            Shape::LineSegment { points, .. } => {
                (points[0].y - points[1].y).abs() < 1.0
                    && points[0].y >= last_app_rect.top()
                    && points[0].y <= dev_chat_rect.bottom()
                    && points[0].x >= last_app_rect.left() - 20.0
                    && points[1].x <= 1400.0
            }
            _ => false,
        })
        .count();
    assert_eq!(sep_count, 1);
}

#[test]
fn dev_cmd_2_switches_middle_view_to_ui_kit_instead_of_standalone_window() {
    use eframe::egui::Role;
    use prw_window::keys::Act;
    use prw_window::mainview::MainView;

    let mut harness = open_with_board("dev-cmd-2-uikit.json");
    let views = MainView::shown(harness.state().state.jira_signed_in, true);
    let lanes_tab =
        u8::try_from(views.iter().position(|v| *v == MainView::Lanes).unwrap() + 1).unwrap();
    let uikit_tab =
        u8::try_from(views.iter().position(|v| *v == MainView::UiKit).unwrap() + 1).unwrap();
    harness.state_mut().act(Act::Tab(uikit_tab));
    harness.run_steps(4);
    assert_eq!(harness.state().frame.middle_pane(), Pane::UiKit);
    assert_eq!(harness.state().frame.view, MainView::UiKit);
    assert_eq!(harness.state().frame.windows, Vec::new());
    assert!(harness
        .query_by_role_and_label(Role::Button, "Plain button")
        .is_some());

    harness.state_mut().act(Act::Tab(lanes_tab));
    harness.run_steps(4);
    assert_eq!(harness.state().frame.middle_pane(), Pane::Lanes);
    assert_eq!(harness.state().frame.windows, Vec::new());

    harness
        .state_mut()
        .menu_action(MenuAction::Show(Pane::UiKit));
    harness.run_steps(4);
    assert_ne!(harness.state().frame.windows, Vec::new());
}

#[test]
fn dev_focus_and_menu_keep_dev_panes_closed_while_dev_tools_is_off() {
    use prw_window::mainview::MainView;
    use prw_window::slot::Slot;

    let mut frame = FrameLayout::default();
    frame.set_dev_tools(false);
    assert_eq!(AppMenu::build(&frame, false, true).dev_panes, Vec::new());

    frame.focus_pane(Pane::Lanes);
    assert_eq!(frame.view, MainView::MyPrs);
    assert_eq!(frame.middle_pane(), Pane::List);

    frame.focus_pane(Pane::BuildActivity);
    assert_eq!(frame.right_top.open, None);
    assert_eq!(frame.open_in(Slot::RightTop), None);
    assert!(!frame.on_screen(Pane::BuildActivity));

    frame.set_view(MainView::Lanes);
    frame.open_tool(Tool::BuildUsage);
    frame.toggle_tool(Tool::BuildActivity);
    assert_eq!(frame.view, MainView::MyPrs);
    assert_eq!(frame.right_top.open, None);

    let mut harness = open_with_board("dev-menu-off.json");
    harness.state_mut().frame.set_dev_tools(false);
    harness.run_steps(4);
    harness
        .state_mut()
        .menu_action(MenuAction::Show(Pane::Lanes));
    harness
        .state_mut()
        .menu_action(MenuAction::Show(Pane::BuildActivity));
    harness.run_steps(4);
    assert_eq!(harness.state().frame.middle_pane(), Pane::List);
    assert!(!harness.state().on_screen(Pane::Detail));
    assert!(!harness.state().on_screen(Pane::Lanes));
    assert!(!harness.state().on_screen(Pane::BuildActivity));
}

fn board_with_antigravity_claude() -> serde_json::Value {
    use prw_dev::reader::settings::Settings;
    use prw_dev::reader::sources::{Pool, Step, Way};
    let mut fixture = board_fixture();
    let order = vec![
        Step::Agy(Pool::Claude, Way::Subscription),
        Step::Subscription,
    ];
    let mut settings = Settings {
        on: Masters::two(false, true),
        ..Settings::default()
    };
    settings.orders.plan.clone_from(&order);
    settings.orders.build = order;
    fixture["settings"] = serde_json::to_value(&settings).unwrap();
    fixture
}

fn panel_with_cli_source(label: &str) -> prw_window::panel::PanelAnswer {
    let mut panel =
        serde_json::from_str::<prw_window::panel::PanelAnswer>(include_str!("worlds/panel.json"))
            .unwrap();
    panel.cli_source = if label.is_empty() {
        prw_window::panel::PanelCliSource::default()
    } else {
        prw_window::panel::PanelCliSource {
            label: label.into(),
            hover: vec!["Review: Claude Code, default model".into()],
        }
    };
    panel
}

#[test]
fn dev_status_bar_builds_source_shows_when_dev_tools_on_and_hides_when_off() {
    let mut harness = open_with_board("dev-status-bar-builds.json");
    harness
        .state_mut()
        .state
        .dev_panes
        .set_board(Board::new(board_with_antigravity_claude()));
    harness.state_mut().state.panel.answer = Some(panel_with_cli_source("Claude Code"));
    harness.state_mut().frame.set_dev_tools(true);
    harness.run_steps(4);

    let app_label = harness.get_by_label("Claude Code");
    let builds_label = harness.get_by_label("Builds: Antigravity Claude");
    assert!(builds_label.rect().right() <= app_label.rect().left());

    harness.state_mut().frame.set_dev_tools(false);
    harness.run_steps(4);
    assert!(harness.query_by_label("Claude Code").is_some());
    assert!(harness.query_by_label_contains("Builds:").is_none());
}

#[test]
fn dev_status_bar_builds_pictures() {
    let Some(folder) = std::env::var_os("PRW_PICTURES") else {
        return;
    };
    let phase = std::env::var("PRW_PICTURES_PHASE").unwrap_or_else(|_| "after".into());
    let dir = std::path::PathBuf::from(folder);
    std::fs::create_dir_all(&dir).unwrap();

    let shot = |name: &str, dark: bool, dev_on: bool| {
        let mut harness = open_with_board(&format!("{name}.json"));
        harness
            .state_mut()
            .state
            .dev_panes
            .set_board(Board::new(board_with_antigravity_claude()));
        harness.state_mut().state.panel.answer =
            Some(panel_with_cli_source(if phase == "before" {
                ""
            } else {
                "Claude Code"
            }));
        harness.state_mut().frame.set_dev_tools(dev_on);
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
        harness.run_steps(4);
        let full = harness.render().expect("render dev status bar");
        let strip = full.height().min(96);
        image::imageops::crop_imm(&full, 0, full.height() - strip, full.width(), strip)
            .to_image()
            .save(dir.join(format!("{name}.png")))
            .unwrap();
    };

    for (tone, dark) in [("dark", true), ("light", false)] {
        shot(&format!("status-bar-dev-on-{phase}-{tone}"), dark, true);
        shot(&format!("status-bar-dev-off-{phase}-{tone}"), dark, false);
    }
}

fn error_row(id: &str, severity: &str, status: &str) -> serde_json::Value {
    json!({
        "id": id,
        "when": "12:00",
        "severity": severity,
        "source": "prw",
        "message": format!("error {id}"),
        "link": "",
        "lane": "bugs",
        "outcome": null,
        "status": status
    })
}

fn stopped_runner() -> serde_json::Value {
    json!({
        "Ok": {
            "running": false,
            "state": "Stopped",
            "paused": null,
            "stopped": {
                "item": "item",
                "why": "stopped",
                "said": "stopped",
                "time": "12:00"
            },
            "bugs_wait": 0,
            "building": null,
            "ship": null
        }
    })
}

fn running_runner() -> serde_json::Value {
    json!({
        "Ok": {
            "running": true,
            "state": "Running",
            "paused": null,
            "stopped": null,
            "bugs_wait": 0,
            "building": null,
            "ship": null
        }
    })
}

fn parked_row(title: &str) -> serde_json::Value {
    json!({
        "title": title,
        "day": "2026-12-07",
        "why": "needs answer"
    })
}

fn runner_session_row(label: &str) -> serde_json::Value {
    json!({
        "label": label,
        "pid": "100",
        "minutes": 5,
        "lane": "bugs",
        "cost": { "Ok": "NoReply" },
        "runs_on": {
            "Ok": {
                "on": "Antigravity",
                "model": "gemini",
                "effort": "medium",
                "out_till": null
            }
        }
    })
}

fn job_row(key: &str, running: bool, last_tone: &str) -> serde_json::Value {
    json!({
        "key": key,
        "name": key,
        "state": if running { "Running" } else { "Idle" },
        "running": running,
        "last": "5m ago",
        "last_tone": last_tone,
        "next": "10m",
        "tip": ""
    })
}

pub(crate) fn errors_read() -> serde_json::Value {
    json!({
        "Ok": {
            "none_yet": false,
            "rows": [
                error_row("e1", "error", "Queued"),
                error_row("e2", "warning", "Building"),
                error_row("e3", "info", "Looked"),
                error_row("e4", "error", "Done"),
                error_row("e5", "critical", "Watching")
            ],
            "bad": [],
            "counts": { "came_back": 0, "handled_today": 1, "in_progress": 3, "done": 1, "flow": 0 }
        }
    })
}

fn seeded_badge_board() -> Board {
    let mut read = board_fixture();
    read["errors"] = errors_read();
    read["runners"] = json!({
        "queue": stopped_runner(),
        "bugs": stopped_runner(),
        "tools": running_runner()
    });
    read["parked"] = json!({
        "queue": { "rows": [parked_row("p1"), parked_row("p2")], "bad": [] },
        "bugs": { "rows": [parked_row("p3"), parked_row("p4")], "bad": [] }
    });
    read["sessions"] = json!({
        "runner": [
            runner_session_row("build-1"),
            runner_session_row("build-2"),
            runner_session_row("dig")
        ],
        "other": [],
        "away": [],
        "cleanup": [],
        "bad": [],
        "ps": null
    });
    read["jobs"] = json!([
        job_row("groom", false, "Bad"),
        job_row("dig", true, "Plain"),
        job_row("docsweep", true, "Good")
    ]);
    let mut board = Board::new(read);
    board.topics = Some(vec![
        prw_dev::topics::Topic {
            stem: "t1".into(),
            name: "Topic 1".into(),
            line: "Line 1".into(),
            state: "waiting".into(),
            picture: None,
        },
        prw_dev::topics::Topic {
            stem: "t2".into(),
            name: "Topic 2".into(),
            line: "Line 2".into(),
            state: "waiting, VIP".into(),
            picture: None,
        },
        prw_dev::topics::Topic {
            stem: "t3".into(),
            name: "Topic 3".into(),
            line: "Line 3".into(),
            state: "open".into(),
            picture: None,
        },
    ]);
    board.digs = Some(vec![
        prw_dev::loops::digs::Dig {
            topic: "t1".into(),
            brief: "Find".into(),
            queued: "2026-12-07".into(),
            tries: 0,
            state: prw_dev::loops::digs::Dig::RUNNING.into(),
        },
        prw_dev::loops::digs::Dig {
            topic: "t2".into(),
            brief: "Find".into(),
            queued: "2026-12-07".into(),
            tries: 0,
            state: prw_dev::loops::digs::Dig::QUEUED.into(),
        },
    ]);
    board.fail("Build failed once", 1);
    board.fail("Ship failed once", 2);
    board
}

#[test]
fn stripe_badges_pictures() {
    let Some(folder) = std::env::var_os("PRW_PICTURES") else {
        return;
    };
    let dir = Path::new(&folder);
    std::fs::create_dir_all(dir).unwrap();
    for (suffix, dark) in [("dark", true), ("light", false)] {
        let (prw, _) = Watching::new();
        let mut harness = window_on(
            common::watching::fresh(&format!("stripe-badges-{suffix}.json")),
            prw,
            vec2(1400.0, 900.0),
        );
        harness
            .state_mut()
            .state
            .dev_panes
            .set_board(seeded_badge_board());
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
        harness.run_steps(6);
        harness
            .render()
            .expect("render stripe badges")
            .save(dir.join(format!("stripe-badges-after-{suffix}.png")))
            .unwrap();
    }
}

fn app_with_board(name: &str, board: Board) -> App {
    let (prw, _) = Watching::new();
    let mut app = App::new(common::watching::fresh(name), Box::new(prw));
    app.state.dev_panes.set_board(board);
    app
}

#[test]
fn build_alerts_badge_prefers_open_errors_red_then_unread_notifications_amber() {
    use prw_ui::theme::Tone;
    use prw_window::iconrails::IconRails;

    let app = app_with_board("badge-alerts-errors.json", seeded_badge_board());
    let (label, badge) = IconRails::tool_label_and_badge_of(&app, Tool::BuildAlerts);
    assert_eq!(label, "Build alerts: 3 open errors");
    assert_eq!(badge, Some(("3".into(), Tone::Red)));

    let mut warn_read = board_fixture();
    warn_read["errors"] = json!({
        "Ok": {
            "none_yet": false,
            "rows": [
                error_row("e1", "warning", "Queued"),
                error_row("e2", "info", "Looked")
            ],
            "bad": [],
            "counts": { "came_back": 0, "handled_today": 0, "in_progress": 2, "done": 0, "flow": 0 }
        }
    });
    let warn_app = app_with_board("badge-alerts-warn.json", Board::new(warn_read));
    let (label, badge) = IconRails::tool_label_and_badge_of(&warn_app, Tool::BuildAlerts);
    assert_eq!(label, "Build alerts: 2 open errors");
    assert_eq!(badge, Some(("2".into(), Tone::Red)));

    let mut notes_board = Board::new(board_fixture());
    notes_board.fail("Build failed once", 1);
    notes_board.fail("Ship failed once", 2);
    let notes_app = app_with_board("badge-alerts-notes.json", notes_board);
    let (label, badge) = IconRails::tool_label_and_badge_of(&notes_app, Tool::BuildAlerts);
    assert_eq!(label, "Build alerts: 2 unread notifications");
    assert_eq!(badge, Some(("2".into(), Tone::Amber)));

    let mut seen_board = Board::new(board_fixture());
    seen_board.fail("Build failed once", 1);
    seen_board
        .seen
        .mark(["failed:1:Build failed once".to_string()]);
    let seen_app = app_with_board("badge-alerts-seen.json", seen_board);
    let (label, badge) = IconRails::tool_label_and_badge_of(&seen_app, Tool::BuildAlerts);
    assert_eq!(label, "Build alerts");
    assert_eq!(badge, None);
}

#[test]
fn build_activity_badge_prefers_faults_over_running_sessions_and_jobs() {
    use prw_ui::theme::Tone;
    use prw_window::iconrails::IconRails;

    let app = app_with_board("badge-activity.json", seeded_badge_board());
    let (label, badge) = IconRails::tool_label_and_badge_of(&app, Tool::BuildActivity);
    assert_eq!(label, "Build activity: 3 faults");
    assert_eq!(badge, Some(("3".into(), Tone::Red)));

    let mut bad_read = board_fixture();
    bad_read["sessions"] = json!({
        "runner": [runner_session_row("build-1")],
        "other": [],
        "away": [],
        "cleanup": [{ "name": "rogue", "folder": "", "state": "", "pid": "1", "sid": "", "minutes": 1, "byHand": false }],
        "bad": ["unreadable"],
        "ps": null
    });
    let bad_app = app_with_board("badge-activity-bad-session.json", Board::new(bad_read));
    let (label, badge) = IconRails::tool_label_and_badge_of(&bad_app, Tool::BuildActivity);
    assert_eq!(label, "Build activity: 2 faults");
    assert_eq!(badge, Some(("2".into(), Tone::Red)));

    let mut run_sess_read = board_fixture();
    run_sess_read["sessions"] = json!({
        "runner": [
            runner_session_row("build-1"),
            runner_session_row("build-2"),
            runner_session_row("dig")
        ],
        "other": [],
        "away": [],
        "cleanup": [],
        "bad": [],
        "ps": null
    });
    let run_sess_app = app_with_board("badge-activity-sessions.json", Board::new(run_sess_read));
    let (label, badge) = IconRails::tool_label_and_badge_of(&run_sess_app, Tool::BuildActivity);
    assert_eq!(label, "Build activity: 3 runner sessions");
    assert_eq!(badge, Some(("3".into(), Tone::Muted)));

    let mut run_job_read = board_fixture();
    run_job_read["jobs"] = json!([
        job_row("groom", true, "Plain"),
        job_row("dig", true, "Good")
    ]);
    let run_job_app = app_with_board("badge-activity-jobs.json", Board::new(run_job_read));
    let (label, badge) = IconRails::tool_label_and_badge_of(&run_job_app, Tool::BuildActivity);
    assert_eq!(label, "Build activity: 2 running jobs");
    assert_eq!(badge, Some(("2".into(), Tone::Muted)));
}

#[test]
fn lanes_view_badge_counts_parked_items() {
    use prw_ui::theme::Tone;
    use prw_window::iconrails::IconRails;
    use prw_window::mainview::MainView;

    let app = app_with_board("badge-lanes.json", seeded_badge_board());
    let (label, badge) = IconRails::view_label_and_badge_of(&app, MainView::Lanes);
    assert_eq!(label, "Lanes: 4 parked");
    assert_eq!(badge, Some(("4".into(), Tone::Red)));
}

#[test]
fn topics_badge_prefers_waiting_topics_over_running_digs() {
    use prw_ui::theme::Tone;
    use prw_window::iconrails::IconRails;

    let app = app_with_board("badge-topics.json", seeded_badge_board());
    let (label, badge) = IconRails::tool_label_and_badge_of(&app, Tool::Topics);
    assert_eq!(label, "Topics: 2 waiting");
    assert_eq!(badge, Some(("2".into(), Tone::Amber)));

    let mut digs_only = seeded_badge_board();
    digs_only.topics = Some(vec![]);
    let digs_app = app_with_board("badge-topics-digs.json", digs_only);
    let (label, badge) = IconRails::tool_label_and_badge_of(&digs_app, Tool::Topics);
    assert_eq!(label, "Topics: 1 dig running");
    assert_eq!(badge, Some(("1".into(), Tone::Muted)));
}

#[test]
fn unbadged_dev_tabs_never_show_a_badge() {
    use prw_window::iconrails::IconRails;
    use prw_window::mainview::MainView;

    let app = app_with_board("badge-none.json", seeded_badge_board());
    for tool in [Tool::BuildUsage, Tool::BuildSettings] {
        let (label, badge) = IconRails::tool_label_and_badge_of(&app, tool);
        assert_eq!(label, tool.pane().title(), "{tool:?}");
        assert_eq!(badge, None, "{tool:?}");
    }
    let (label, badge) = IconRails::view_label_and_badge_of(&app, MainView::UiKit);
    assert_eq!(label, "UI kit");
    assert_eq!(badge, None);
}

#[test]
fn zero_counts_and_failed_reads_show_no_badge() {
    use prw_window::iconrails::IconRails;
    use prw_window::mainview::MainView;

    let empty = app_with_board("badge-zero.json", Board::new(board_fixture()));
    for tool in DEV_TOOLS {
        let (label, badge) = IconRails::tool_label_and_badge_of(&empty, tool);
        assert_eq!(label, tool.pane().title(), "{tool:?}");
        assert_eq!(badge, None, "{tool:?}");
    }
    let (label, badge) = IconRails::view_label_and_badge_of(&empty, MainView::Lanes);
    assert_eq!(label, "Lanes");
    assert_eq!(badge, None);

    let failed_read = json!({
        "errors": { "Err": "cannot read errors" },
        "runners": { "queue": { "Err": "cannot read runner" } },
        "jobs": { "Err": "cannot read jobs" },
        "sessions": null
    });
    let failed = app_with_board("badge-err.json", Board::new(failed_read));
    for tool in DEV_TOOLS {
        let (label, badge) = IconRails::tool_label_and_badge_of(&failed, tool);
        assert_eq!(label, tool.pane().title(), "{tool:?}");
        assert_eq!(badge, None, "{tool:?}");
    }
    let (label, badge) = IconRails::view_label_and_badge_of(&failed, MainView::Lanes);
    assert_eq!(label, "Lanes");
    assert_eq!(badge, None);
}

#[test]
fn open_stripe_renders_dev_badge_labels_and_counts() {
    use eframe::egui::epaint::Shape;

    let (prw, _) = Watching::new();
    let mut harness = window_on(
        common::watching::fresh("badge-open-stripe.json"),
        prw,
        vec2(1400.0, 900.0),
    );
    harness.state_mut().frame.right_labels = true;
    harness
        .state_mut()
        .state
        .dev_panes
        .set_board(seeded_badge_board());
    harness.run_steps(4);

    let texts: Vec<String> = harness
        .output()
        .shapes
        .iter()
        .filter_map(|clipped| match &clipped.shape {
            Shape::Text(text) => Some(text.galley.text().to_owned()),
            _ => None,
        })
        .collect();
    for expected in [
        "Build alerts",
        "Build activity",
        "Lanes",
        "Topics",
        "Build usage",
        "Build settings",
    ] {
        assert!(
            texts.iter().any(|t| t == expected),
            "missing rendered stripe label {expected:?}"
        );
    }
    for tooltip in [
        "Build alerts: 3 open errors",
        "Build activity: 3 faults",
        "Lanes: 4 parked",
        "Topics: 2 waiting",
    ] {
        harness.get_by_label(tooltip);
    }
}

fn populated_board_value() -> serde_json::Value {
    let mut v = board_fixture();
    v["runners"] = json!({
        "queue": {
            "Ok": {
                "running": true,
                "state": "Building",
                "paused": null,
                "stopped": null,
                "bugs_wait": 0,
                "building": {
                    "item": "Add dark mode toggle",
                    "since": "11:45",
                    "step": "build",
                    "elapsed": "15m",
                    "session": null
                },
                "ship": null
            }
        },
        "bugs": {
            "Ok": {
                "running": true,
                "state": "Waiting",
                "paused": null,
                "stopped": null,
                "bugs_wait": 0,
                "building": null,
                "ship": null
            }
        },
        "testfix": {
            "Ok": {
                "running": false,
                "state": "Paused",
                "paused": {
                    "by": "You",
                    "since": "10:00",
                    "waiting_for": [],
                    "why": "testing"
                },
                "stopped": null,
                "bugs_wait": 0,
                "building": null,
                "ship": null
            }
        },
        "tools": {
            "Ok": {
                "running": true,
                "state": "Waiting",
                "paused": null,
                "stopped": null,
                "bugs_wait": 0,
                "building": null,
                "ship": null
            }
        },
        "refactor": {
            "Ok": {
                "running": false,
                "state": "Stopped",
                "paused": null,
                "stopped": null,
                "bugs_wait": 0,
                "building": null,
                "ship": null
            }
        }
    });
    v["jobs"] = json!([
        {
            "key": "groom",
            "name": "Groom",
            "state": "idle",
            "running": false,
            "last": "11:30",
            "last_tone": "Plain",
            "next": "12:30",
            "tip": "Groom queue items",
            "why": null,
            "paused": false
        },
        {
            "key": "doctor",
            "name": "Doctors",
            "state": "ok",
            "running": false,
            "last": "11:50",
            "last_tone": "Good",
            "next": "12:05",
            "tip": "None in 12 h",
            "why": null,
            "paused": false
        },
        {
            "key": "tests",
            "name": "Full suite",
            "state": "failed",
            "running": false,
            "last": "11:10",
            "last_tone": "Bad",
            "next": "13:00",
            "tip": "1 test failed",
            "why": null,
            "paused": false
        }
    ]);
    v["queues"] = json!({
        "queue": {
            "rows": [
                {
                    "id": "app-dark-toggle",
                    "title": "Add dark mode toggle",
                    "size": "M",
                    "kind": "feature",
                    "n": 1,
                    "after": [],
                    "window_pct": 0.4,
                    "minutes": 12.0,
                    "priority": "high"
                },
                {
                    "id": "app-badge-align",
                    "title": "Align status bar badge",
                    "size": "S",
                    "kind": "polish",
                    "n": 2,
                    "after": [],
                    "window_pct": 0.2,
                    "minutes": 5.0
                }
            ],
            "bad": []
        },
        "bugs": {
            "rows": [
                {
                    "id": "bug-reconnect",
                    "title": "Reconnect after sleep",
                    "size": "S",
                    "kind": "bug",
                    "n": 1,
                    "after": []
                }
            ],
            "bad": []
        }
    });
    v["parked"] = json!({
        "tools": {
            "rows": [
                {
                    "id": "p-1",
                    "day": "12-06 20:10",
                    "title": "Check lint drift",
                    "why": "Needs decision"
                }
            ]
        }
    });
    v["sessions"] = json!({
        "Ok": {
            "runner": [
                {
                    "label": "app-build",
                    "pid": "1042",
                    "minutes": 14,
                    "lane": "queue",
                    "cost": { "Units": 0.42 },
                    "runs_on": {
                        "on": "Claude",
                        "model": "sonnet",
                        "effort": "medium",
                        "out_till": null,
                        "step": "subscription"
                    },
                    "step": "build",
                    "step_words": "running tests",
                    "step_at": null,
                    "live": ""
                }
            ],
            "yours": [
                {
                    "name": "API-123",
                    "state": "busy",
                    "minutes": 6,
                    "pid": "2048",
                    "sid": "sid-123",
                    "kind": "ticket",
                    "live": ""
                }
            ],
            "others": [
                {
                    "name": "helper-session",
                    "dir": "/Users/dev/other",
                    "minutes": 25,
                    "pid": "3090"
                }
            ],
            "cleanup": [],
            "bad": [],
            "ps": null
        }
    });
    v["errors"] = json!({
        "Ok": {
            "none_yet": false,
            "rows": [
                {
                    "id": "err-01",
                    "severity": "warning",
                    "source": "doctor",
                    "message": "Watchdog restarted queue runner",
                    "link": "",
                    "failing_since": "11:00",
                    "taken": "11:05",
                    "untaken": null,
                    "status": "Queued",
                    "outcome": null
                }
            ],
            "bad": [],
            "counts": {
                "came_back": 1,
                "handled_today": 2,
                "in_progress": 1,
                "flow": 0
            }
        }
    });
    v["releases"] = json!({
        "today": 1,
        "rows": [
            {
                "made": "PrWatch",
                "tag": "v1.408.0",
                "at": 1764000000,
                "when": "10:15",
                "titles": ["Stripe labels and developer edition layout"],
                "sha": "cb8b958"
            }
        ],
        "bad": []
    });
    v["settings"] = json!({
        "on": { "on": [true, true, true, false, true, true] },
        "auto_update": true,
        "lanes": {},
        "jobs": {},
        "by_size": {},
        "orders": {
            "plan": [{ "Agy": ["Claude", "Subscription"] }, "Subscription"],
            "build": [{ "Agy": ["Claude", "Subscription"] }, "Subscription"]
        }
    });
    v
}

pub(crate) fn populated_board(name: &str) -> Board {
    let mut board = Board::new(populated_board_value());
    board.tools = Some(common::watching::fresh(name));
    board.folded.clear();
    board.fail("Queue runner build failed", 1764000000);
    board.topics = Some(vec![
        prw_dev::topics::Topic {
            stem: "dev-edition".into(),
            name: "Developer edition".into(),
            line: "Unify dev pane widgets with prw-ui".into(),
            state: "asking, high".into(),
            picture: None,
        },
        prw_dev::topics::Topic {
            stem: "watch-followups".into(),
            name: "Watch followups".into(),
            line: "Keep pane contrast across all 14 themes".into(),
            state: "open".into(),
            picture: None,
        },
    ]);
    board.digs = Some(vec![
        prw_dev::loops::digs::Dig {
            topic: "dev-edition".into(),
            brief: "Audit devboard widgets".into(),
            queued: "2026-12-07T08:00:00".into(),
            tries: 0,
            state: prw_dev::loops::digs::Dig::RUNNING.into(),
        },
        prw_dev::loops::digs::Dig {
            topic: "watch-followups".into(),
            brief: "Check light theme contrast".into(),
            queued: "2026-12-07T08:15:00".into(),
            tries: 1,
            state: prw_dev::loops::digs::Dig::QUEUED.into(),
        },
    ]);
    board
}

fn open_populated_board(name: &str) -> Harness<'static, App> {
    let (prw, _) = Watching::new();
    let mut harness = window_on(common::watching::fresh(name), prw, vec2(1400.0, 900.0));
    harness
        .state_mut()
        .state
        .dev_panes
        .set_board(populated_board(&format!("{name}-tools")));
    harness.run_steps(4);
    harness
}

fn collect_pane_text_colours(
    shapes: &[eframe::egui::epaint::ClippedShape],
    body: eframe::egui::Rect,
) -> Vec<eframe::egui::Color32> {
    fn walk(
        shape: &eframe::egui::epaint::Shape,
        clip: eframe::egui::Rect,
        body: eframe::egui::Rect,
        out: &mut Vec<eframe::egui::Color32>,
    ) {
        match shape {
            eframe::egui::epaint::Shape::Vec(items) => {
                for item in items {
                    walk(item, clip, body, out);
                }
            }
            eframe::egui::epaint::Shape::Text(text) => {
                let rect = text.visual_bounding_rect();
                if body.contains(rect.center())
                    && clip.contains(rect.center())
                    && !text.galley.text().trim().is_empty()
                {
                    for sec in &text.galley.job.sections {
                        let colour = if let Some(over) = text.override_text_color {
                            over
                        } else if sec.format.color != eframe::egui::Color32::PLACEHOLDER {
                            sec.format.color
                        } else {
                            text.fallback_color
                        };
                        if colour != eframe::egui::Color32::TRANSPARENT {
                            out.push(colour);
                        }
                    }
                }
            }
            _ => {}
        }
    }
    let mut out = Vec::new();
    for clipped in shapes {
        walk(&clipped.shape, clipped.clip_rect, body, &mut out);
    }
    out
}

fn palette_ink_colours(p: &prw_ui::theme::Palette) -> [eframe::egui::Color32; 14] {
    [
        p.text,
        p.muted,
        p.faint,
        p.dim,
        p.blue,
        p.amber,
        p.green,
        p.red,
        p.violet,
        p.builds,
        p.prwatch,
        p.sessions,
        p.main_ink,
        prw_ui::theme::off_ink(p),
    ]
}

#[test]
fn every_dev_pane_follows_light_and_dark_app_themes() {
    let dark_scheme = prw_ui::themes::Scheme::default_for(true);
    let light_scheme = prw_ui::themes::Scheme::default_for(false);

    for pane in DEV_PANES {
        let mut dark_harness = open_populated_board(&format!("dev-theme-dark-{pane:?}.json"));
        let dark_look = prw_window::appearance::Appearance {
            mode: prw_ui::themes::Mode::Dark,
            ..prw_window::appearance::Appearance::default()
        };
        dark_harness.state_mut().keep_look(dark_look);
        prw_ui::theme::install(&dark_harness.ctx, dark_scheme.palette);
        dark_harness.state_mut().focus_pane(pane);
        dark_harness.run_steps(6);
        let dark_rect = dark_harness
            .state()
            .pane_rect(pane)
            .unwrap_or_else(|| panic!("no dark pane rect for {pane:?}"));
        let dark_body = dark_rect.with_min_y(dark_rect.top() + prw_ui::theme::HEAD_ROW);
        let dark_text = collect_pane_text_colours(&dark_harness.output().shapes, dark_body);
        assert!(
            !dark_text.is_empty(),
            "{pane:?} must render text in dark theme"
        );
        assert_eq!(
            dark_harness.ctx.global_style().visuals.panel_fill,
            dark_scheme.palette.bg
        );
        let dark_inks = palette_ink_colours(dark_scheme.palette);
        assert!(
            dark_text.iter().all(|c| dark_inks.contains(c)),
            "{pane:?} dark theme painted non-theme text colours: {dark_text:?}"
        );

        let mut light_harness = open_populated_board(&format!("dev-theme-light-{pane:?}.json"));
        let light_look = prw_window::appearance::Appearance {
            mode: prw_ui::themes::Mode::Light,
            ..prw_window::appearance::Appearance::default()
        };
        light_harness.state_mut().keep_look(light_look);
        prw_ui::theme::install(&light_harness.ctx, light_scheme.palette);
        light_harness.state_mut().focus_pane(pane);
        light_harness.run_steps(6);
        let light_rect = light_harness
            .state()
            .pane_rect(pane)
            .unwrap_or_else(|| panic!("no light pane rect for {pane:?}"));
        let light_body = light_rect.with_min_y(light_rect.top() + prw_ui::theme::HEAD_ROW);
        let light_text = collect_pane_text_colours(&light_harness.output().shapes, light_body);
        assert!(
            !light_text.is_empty(),
            "{pane:?} must render text in light theme"
        );
        assert_eq!(
            light_harness.ctx.global_style().visuals.panel_fill,
            light_scheme.palette.bg
        );
        let light_inks = palette_ink_colours(light_scheme.palette);
        assert!(
            light_text.iter().all(|c| light_inks.contains(c)),
            "{pane:?} light theme painted non-theme text colours: {light_text:?}"
        );
        assert_ne!(
            dark_text, light_text,
            "{pane:?} text colours must change between dark and light themes"
        );
    }
}

const WIDGET_PANE_SLUGS: [(Pane, &str); 6] = [
    (Pane::BuildUsage, "build-usage"),
    (Pane::BuildActivity, "build-activity"),
    (Pane::BuildAlerts, "build-alerts"),
    (Pane::Lanes, "lanes"),
    (Pane::Topics, "topics"),
    (Pane::BuildSettings, "build-settings"),
];

#[test]
fn dev_edition_widget_pictures() {
    let Some(folder) = std::env::var_os("PRW_WIDGET_PICTURES") else {
        return;
    };
    let suffix = std::env::var("PRW_WIDGET_SUFFIX").unwrap_or_else(|_| "after".into());
    let dir = Path::new(&folder);
    std::fs::create_dir_all(dir).unwrap();

    for (pane, slug) in WIDGET_PANE_SLUGS {
        let mut harness = open_populated_board(&format!("widget-pic-{slug}-{suffix}.json"));
        let scheme = prw_ui::themes::Scheme::default_for(true);
        let look = prw_window::appearance::Appearance {
            mode: prw_ui::themes::Mode::Dark,
            ..prw_window::appearance::Appearance::default()
        };
        harness.state_mut().keep_look(look);
        prw_ui::theme::install(&harness.ctx, scheme.palette);
        harness.state_mut().focus_pane(pane);
        harness.run_steps(6);
        let img = harness
            .render()
            .unwrap_or_else(|e| panic!("render {slug}: {e}"));
        img.save(dir.join(format!("{slug}-{suffix}.png"))).unwrap();
    }
}

#[test]
fn digs_session_and_log_open_inside_digs_pane() {
    let mut read = populated_board_value();
    read["sessions"] = json!({
        "runner": [
            {
                "label": "dig",
                "pid": "1234",
                "minutes": 4,
                "lane": "dig",
                "cost": { "Err": "" },
                "runs_on": { "Err": "" },
                "step": "dig",
                "step_words": "auditing",
                "step_at": null,
                "live": ""
            }
        ],
        "yours": [],
        "others": [],
        "cleanup": [],
        "bad": [],
        "ps": null
    });
    read["log"] = json!({"Ok": ["12:00 dig started"]});
    let mut board = Board::new(read);
    board.tools = Some(common::watching::fresh("dev-digs-controls-tools"));
    board.folded.clear();
    board.digs = Some(vec![prw_dev::loops::digs::Dig {
        topic: "deep-ux-sweep".into(),
        brief: String::new(),
        queued: String::new(),
        tries: 0,
        state: prw_dev::loops::digs::Dig::RUNNING.into(),
    }]);

    let mut harness = open_with_board("dev-digs-controls.json");
    harness.state_mut().state.dev_panes.set_board(board);
    harness.state_mut().focus_pane(Pane::Topics);
    harness.run_steps(6);

    let topics_rect = harness.state().pane_rect(Pane::Topics).unwrap();
    harness
        .query_all_by_label("Session")
        .find(|n| topics_rect.contains(n.rect().center()))
        .expect("Session button inside Topics pane")
        .click();
    harness.run_steps(6);
    let close_rect = harness
        .query_all_by_label("Close")
        .find(|n| topics_rect.contains(n.rect().center()))
        .expect("Digs Session button must open the session view inside Topics")
        .rect();
    assert!(topics_rect.contains(close_rect.center()));
    if let Some(folder) = std::env::var_os("PRW_PICTURES") {
        let dir = Path::new(&folder);
        std::fs::create_dir_all(dir).unwrap();
        harness
            .render()
            .unwrap()
            .save(dir.join("digs-session.png"))
            .unwrap();
    }

    harness
        .query_all_by_label("Log")
        .find(|n| topics_rect.contains(n.rect().center()))
        .expect("Log button inside Topics pane")
        .click();
    harness.run_steps(6);
    assert!(
        harness
            .query_all_by_label("12:00 dig started")
            .any(|n| topics_rect.contains(n.rect().center())),
        "Digs Log button must open the log fold inside Topics"
    );
    if let Some(folder) = std::env::var_os("PRW_PICTURES") {
        let dir = Path::new(&folder);
        harness
            .render()
            .unwrap()
            .save(dir.join("digs-log.png"))
            .unwrap();
    }
}

#[test]
fn runners_session_opens_inside_runners_pane() {
    let mut read = populated_board_value();
    read["runners"]["queue"] = json!({
        "Ok": {
            "running": true,
            "state": "Building",
            "paused": null,
            "stopped": null,
            "bugs_wait": 0,
            "building": {
                "item": "Add dark mode toggle",
                "minutes": 15,
                "seconds": 900,
                "ran": 900,
                "stage": "Build",
                "label": "app-build",
                "pid": "1042",
                "cost": { "Err": "" }
            },
            "ship": null
        }
    });
    read["sessions"] = json!({
        "runner": [
            {
                "label": "app-build",
                "pid": "1042",
                "minutes": 14,
                "lane": "",
                "cost": { "Err": "" },
                "runs_on": { "Err": "" },
                "step": "build",
                "step_words": "running tests",
                "step_at": null,
                "live": ""
            }
        ],
        "yours": [],
        "others": [],
        "cleanup": [],
        "bad": [],
        "ps": null
    });
    let mut harness = open_with_board("dev-runners-session.json");
    harness
        .state_mut()
        .state
        .dev_panes
        .set_board(Board::new(read));
    harness.state_mut().focus_pane(Pane::BuildActivity);
    harness.run_steps(6);

    let activity_rect = harness.state().pane_rect(Pane::BuildActivity).unwrap();
    let session_btn = harness
        .query_all_by_label("Session")
        .find(|n| activity_rect.contains(n.rect().center()) && !n.accesskit_node().is_disabled())
        .expect("enabled Session button inside Build activity pane");
    session_btn.click();
    harness.run_steps(6);
    let close_rect = harness
        .query_all_by_label("Close")
        .find(|n| activity_rect.contains(n.rect().center()))
        .expect("Runners Session view must draw inside Build activity pane")
        .rect();
    assert!(
        activity_rect.contains(close_rect.center()),
        "Runners Session view ({close_rect:?}) must draw inside Build activity pane ({activity_rect:?})"
    );
}

#[test]
fn build_activity_tabs_switch_between_runners_jobs_sessions_and_released() {
    let mut harness = open_populated_board("dev-activity-tabs.json");
    harness.state_mut().focus_pane(Pane::BuildActivity);
    harness.run_steps(6);

    let rect = harness.state().pane_rect(Pane::BuildActivity).unwrap();
    assert!(
        harness
            .query_all_by_label("Pause all")
            .any(|n| rect.contains(n.rect().center())),
        "Runners tab should render Pause all"
    );

    harness
        .query_all_by_label("Jobs")
        .find(|n| rect.contains(n.rect().center()))
        .expect("Jobs tab")
        .click();
    harness.run_steps(6);
    assert!(
        harness
            .query_all_by_label("Groom")
            .any(|n| rect.contains(n.rect().center())),
        "Jobs tab should render Groom"
    );
    assert!(
        harness
            .query_all_by_label("groom model")
            .all(|n| !rect.contains(n.rect().center())),
        "Jobs tab must not draw the job settings"
    );

    harness
        .query_all_by_label("Sessions")
        .find(|n| rect.contains(n.rect().center()))
        .expect("Sessions tab")
        .click();
    harness.run_steps(6);
    assert!(
        harness
            .query_all_by_label("Clean up")
            .any(|n| rect.contains(n.rect().center())),
        "Sessions tab should render Clean up"
    );

    harness
        .query_all_by_label("Released")
        .find(|n| rect.contains(n.rect().center()))
        .expect("Released tab")
        .click();
    harness.run_steps(6);
    assert!(
        harness
            .query_all_by_label("v1.408.0")
            .any(|n| rect.contains(n.rect().center())),
        "Released tab should render release tag"
    );
}

#[test]
fn build_alerts_shows_errors_and_notifications_sections_and_empty_state() {
    let mut read = populated_board_value();
    read["errors"] = json!({
        "Ok": {
            "none_yet": false,
            "rows": [error_row("err-01", "warning", "Queued")],
            "bad": [],
            "counts": {
                "came_back": 0,
                "handled_today": 2,
                "in_progress": 1,
                "done": 0,
                "flow": 0
            }
        }
    });
    let mut harness = open_with_board("dev-alerts-pane.json");
    harness
        .state_mut()
        .state
        .dev_panes
        .set_board(Board::new(read));
    harness.state_mut().focus_pane(Pane::BuildAlerts);
    harness.run_steps(6);

    let rect = harness.state().pane_rect(Pane::BuildAlerts).unwrap();
    for label in [
        "Errors",
        "Read again",
        "Clear done",
        "error err-01",
        "Notifications",
        "No new notifications.",
    ] {
        assert!(
            harness
                .query_all_by_label(label)
                .any(|n| rect.contains(n.rect().center())),
            "Build alerts missing {label:?}"
        );
    }

    harness
        .state_mut()
        .state
        .dev_panes
        .board_mut()
        .unwrap()
        .fail("Tools runner failed", 1);
    harness.run_steps(6);
    assert!(
        harness
            .query_all_by_label("Mark all seen")
            .any(|n| rect.contains(n.rect().center())),
        "Build alerts should show Mark all seen when notifications exist"
    );
}

#[test]
fn topics_pane_draws_topics_and_digs_without_tools_dir() {
    let mut board = Board::new(populated_board_value());
    board.topics = Some(vec![prw_dev::topics::Topic {
        stem: "t1".into(),
        name: "Topic one".into(),
        line: "Needs review".into(),
        state: "asking".into(),
        picture: None,
    }]);
    board.digs = Some(vec![prw_dev::loops::digs::Dig {
        topic: "t1".into(),
        brief: "Find".into(),
        queued: "2026-12-08".into(),
        tries: 0,
        state: prw_dev::loops::digs::Dig::QUEUED.into(),
    }]);
    let mut harness = open_with_board("dev-topics-no-tools.json");
    harness.state_mut().state.dev_panes.set_board(board);
    harness.state_mut().focus_pane(Pane::Topics);
    harness.run_steps(6);

    let rect = harness.state().pane_rect(Pane::Topics).unwrap();
    for label in ["Topics", "Needs you", "Topic one", "Digs", "t1"] {
        assert!(
            harness
                .query_all_by_label(label)
                .any(|n| rect.contains(n.rect().center())),
            "Topics pane missing {label:?}"
        );
    }
}

#[test]
fn build_settings_shows_four_tabs_with_one_body_at_a_time() {
    let mut harness = open_populated_board("dev-settings-pane.json");
    harness.state_mut().focus_pane(Pane::BuildSettings);
    harness.run_steps(6);

    let rect = harness.state().pane_rect(Pane::BuildSettings).unwrap();
    let inside = |harness: &Harness<'static, App>, role: Role, label: &str| {
        harness
            .query_all_by_role_and_label(role, label)
            .filter(|n| rect.contains(n.rect().center()))
            .count()
    };
    let tabs = [
        ("Sources", "Sources use"),
        ("Runners", "source runner"),
        ("By size", "by size source"),
        ("Jobs", "jobs source"),
    ];
    for (at, (picked, _)) in tabs.into_iter().enumerate() {
        for (name, _) in tabs {
            assert_eq!(
                inside(&harness, Role::Tab, name),
                1,
                "Build settings has no tab {name:?} while {picked:?} is open"
            );
        }
        if at > 0 {
            harness
                .query_all_by_role_and_label(Role::Tab, picked)
                .find(|n| rect.contains(n.rect().center()))
                .unwrap()
                .click();
            harness.run_steps(6);
        }
        for (name, control) in tabs {
            assert_eq!(
                inside(&harness, Role::ComboBox, control),
                usize::from(name == picked),
                "{control:?} while {picked:?} is open"
            );
        }
        for title in tabs
            .map(|(name, _)| name)
            .into_iter()
            .chain(["Jobs settings"])
        {
            assert_eq!(
                inside(&harness, Role::DisclosureTriangle, &format!("fold {title}")),
                0,
                "{title:?} still has its own title line"
            );
        }
    }
}

#[test]
fn topics_pane_snapshot() {
    let mut harness = open_with_board("dev-topics-snapshot.json");
    harness.state_mut().focus_pane(Pane::Topics);
    harness.run_steps(6);
    assert!(harness.state().on_screen(Pane::Topics));
    if let Some(folder) = std::env::var_os("PRW_PICTURES") {
        let dir = Path::new(&folder);
        std::fs::create_dir_all(dir).unwrap();
        harness
            .render()
            .unwrap()
            .save(dir.join("topics-pane.png"))
            .unwrap();
    }
}

#[test]
fn dev_tools_off_status_matches_standard_and_has_no_devboard_rows() {
    let mut harness = open_with_board("dev-off-status.json");
    harness
        .state_mut()
        .state
        .dev_panes
        .set_board(seeded_badge_board());
    harness.state_mut().state.errors.set_answer(Some(
        serde_json::from_str::<prw_window::errors::ErrorsAnswer>(include_str!(
            "worlds/errors.json"
        ))
        .unwrap(),
    ));
    harness.state_mut().state.sessions.set_answer(None);
    harness.state_mut().frame.set_dev_tools(false);
    harness.run_steps(4);

    harness.get_by_label("Status 2");
    harness.get_by_label("Load");
    assert!(harness.query_by_label_contains("Done").is_none());

    harness.get_by_label("Status 2").click();
    harness.run_steps(4);
    harness.get_by_label("Errors: 2 open, the worst critical");
    assert!(harness.query_by_label("PR Watch").is_none());
    assert!(harness.query_by_label("Watchdog").is_none());
}

#[test]
fn dev_tools_on_status_sums_app_and_board_counts_and_shows_both_groups() {
    let mut harness = open_with_board("dev-on-status.json");
    let mut snap = (*seeded_badge_board().snap).clone();
    snap.stuck = std::sync::Arc::new(Ok(vec![prw_dev::reader::stuck::StuckRow {
        key: "stuck-1".into(),
        tone: prw_dev::reader::stuck::Tone::Error,
        what: "Build stuck".into(),
        since: String::new(),
        lane: "queue".into(),
    }]));
    let mut board = seeded_badge_board();
    board.snap = std::sync::Arc::new(snap);
    let (board_count, _) = prw_dev::summary(&board);
    assert!(board_count > 0);
    harness.state_mut().state.dev_panes.set_board(board);
    harness.state_mut().state.errors.set_answer(Some(
        serde_json::from_str::<prw_window::errors::ErrorsAnswer>(include_str!(
            "worlds/errors.json"
        ))
        .unwrap(),
    ));
    harness.state_mut().state.sessions.set_answer(None);
    harness.state_mut().state.jira_signed_in = true;
    harness.state_mut().state.read_at = Some(1000.0);
    harness.state_mut().state.tickets.answer = Some(prw_window::tickets::Tickets {
        login: true,
        last_read: "Jira did not answer 02:00".into(),
        ..Default::default()
    });
    harness.run_steps(4);

    let total = 3 + board_count;
    let label = format!("Status {total}");
    harness.get_by_label(&label);
    harness.get_by_label_contains("Done");
    harness.get_by_label("Load");

    harness.get_by_label(&label).click();
    harness.run_steps(4);
    harness.get_by_label("PR Watch");
    assert!(
        harness
            .query_all_by_role_and_label(eframe::egui::accesskit::Role::Label, "Dev tools")
            .count()
            >= 2
    );
    harness.get_by_label("Errors: 2 open, the worst critical");
    harness.get_by_label("Jira: did not answer 02:00");
    harness.get_by_label("Watchdog");
}

#[test]
fn dev_tools_on_without_board_read_shows_only_pr_watch_rows() {
    let mut harness = open_with_board("dev-on-null-board.json");
    harness
        .state_mut()
        .state
        .dev_panes
        .set_board(Board::new(serde_json::Value::Null));
    harness.state_mut().state.errors.set_answer(Some(
        serde_json::from_str::<prw_window::errors::ErrorsAnswer>(include_str!(
            "worlds/errors.json"
        ))
        .unwrap(),
    ));
    harness.state_mut().state.sessions.set_answer(None);
    harness.run_steps(4);

    harness.get_by_label("Status 2").click();
    harness.run_steps(4);
    harness.get_by_label("Errors: 2 open, the worst critical");
    assert!(harness.query_by_label("PR Watch").is_none());
    assert!(harness.query_by_label("Watchdog").is_none());
}

#[test]
fn top_bar_dev_after_pictures() {
    let Some(folder) = std::env::var_os("PRW_PICTURES") else {
        return;
    };
    let dir = Path::new(&folder);
    std::fs::create_dir_all(dir).unwrap();
    let panel =
        serde_json::from_str::<prw_window::panel::PanelAnswer>(include_str!("worlds/panel.json"))
            .unwrap();
    let errors = serde_json::from_str::<prw_window::errors::ErrorsAnswer>(include_str!(
        "worlds/errors.json"
    ))
    .unwrap();
    for (suffix, dark) in [("dark", true), ("light", false)] {
        for (tag, dev_on) in [("off", false), ("on", true)] {
            let mut h = open_with_board(&format!("after-dev-{tag}-{suffix}.json"));
            let mut snap = (*seeded_badge_board().snap).clone();
            snap.stuck = std::sync::Arc::new(Ok(vec![prw_dev::reader::stuck::StuckRow {
                key: "stuck-1".into(),
                tone: prw_dev::reader::stuck::Tone::Error,
                what: "Build stuck".into(),
                since: String::new(),
                lane: "queue".into(),
            }]));
            let mut board = seeded_badge_board();
            board.snap = std::sync::Arc::new(snap);
            let (board_count, _) = prw_dev::summary(&board);
            h.state_mut().state.dev_panes.set_board(board);
            h.state_mut().state.panel.answer = Some(panel.clone());
            h.state_mut().state.errors.set_answer(Some(errors.clone()));
            h.state_mut().state.sessions.set_answer(None);
            h.state_mut().state.jira_signed_in = true;
            h.state_mut().state.read_at = Some(1000.0);
            h.state_mut().state.tickets.answer = Some(prw_window::tickets::Tickets {
                login: true,
                last_read: "Jira did not answer 02:00".into(),
                ..Default::default()
            });
            h.state_mut().frame.set_dev_tools(dev_on);
            let look = prw_window::appearance::Appearance {
                mode: if dark {
                    prw_ui::themes::Mode::Dark
                } else {
                    prw_ui::themes::Mode::Light
                },
                ..Default::default()
            };
            h.state_mut().keep_look(look.clone());
            prw_ui::theme::install(&h.ctx, look.shown(None).palette);
            h.run_steps(6);
            if dev_on {
                let total = 3 + board_count;
                h.get_by_label(&format!("Status {total}")).click();
                h.run_steps(4);
            }
            let full = h.render().expect("render");
            image::imageops::crop_imm(&full, 0, 0, full.width(), 500)
                .to_image()
                .save(dir.join(format!("top-dev-{tag}-after-{suffix}.png")))
                .unwrap();
        }
    }
}

#[test]
fn top_strip_load_meter_uses_board_snapshot_load_limit() {
    common::watching::fix_clock();
    let (prw, _) = Watching::new();
    let layout = common::watching::fresh("dev-load-limit.json");
    let mut harness = prw_ui::kit_harness::builder(&prw_ui::theme::SPRING_NIGHT, |ctx| {
        prw_window::window::Window::setup(ctx);
        prw_ui::collision::watch(ctx);
    })
    .with_size(vec2(1400.0, 900.0))
    .with_accessibility_check(true)
    .build_eframe(move |_cc| App::new(layout, Box::new(prw)));
    let mut board = Board::new(board_fixture());
    let mut snap = (*board.snap).clone();
    snap.load_limit = Some(11.5);
    board.snap = std::sync::Arc::new(snap);
    harness.state_mut().state.dev_panes.set_board(board);
    harness.state_mut().frame.set_dev_tools(true);
    harness.run_steps(4);
    harness.get_by_label("Load").hover();
    harness.run_steps(4);
    assert!(
        harness.query_by_label_contains("Above 11.5").is_some(),
        "expected configured limit 11.5 in load meter tip"
    );
}

struct Watched {
    harness: Harness<'static, App>,
    eyes: prw_dev::live::Eyes,
    woken: std::sync::mpsc::Receiver<()>,
    frames: std::sync::Arc<prw_types::seen::Seen>,
    clock: std::sync::Arc<std::sync::atomic::AtomicU64>,
    reads: usize,
}

impl Watched {
    fn open(name: &str, occluded: bool) -> Watched {
        use std::sync::atomic::{AtomicU64, Ordering};
        use std::sync::Arc;
        let (prw, _) = Watching::new();
        let mut harness = window_on(common::watching::fresh(name), prw, vec2(1400.0, 900.0));
        harness.run_steps(2);
        let clock = Arc::new(AtomicU64::new(10_000));
        let at = Arc::clone(&clock);
        let (live, eyes, woken) = prw_dev::live::Live::unread(
            harness.ctx.clone(),
            Box::new(move || std::time::Duration::from_millis(at.load(Ordering::Relaxed))),
        );
        let frames = Arc::clone(&live.frames);
        let mut board = Board::new(board_fixture());
        board.follow(live);
        harness.state_mut().state.dev_panes.set_board(board);
        let mut watched = Watched {
            harness,
            eyes,
            woken,
            frames,
            clock,
            reads: 0,
        };
        watched.occlude(occluded);
        watched
    }

    fn occlude(&mut self, occluded: bool) {
        self.harness
            .input_mut()
            .viewports
            .entry(ViewportId::ROOT)
            .or_default()
            .occluded = Some(occluded);
        self.step();
    }

    fn step(&mut self) {
        self.harness.step();
        while self.woken.try_recv().is_ok() {
            self.reads += 1;
        }
    }

    fn file_events(&mut self, count: usize) {
        for _ in 0..count {
            self.eyes.news();
            if self.harness.ctx.has_requested_repaint() {
                self.step();
            } else {
                while self.woken.try_recv().is_ok() {
                    self.reads += 1;
                }
            }
        }
    }

    fn later(&mut self, millis: u64) {
        self.clock
            .fetch_add(millis, std::sync::atomic::Ordering::Relaxed);
    }
}

#[test]
fn an_occluded_window_does_not_wake_the_board_reader_on_file_events() {
    let mut watched = Watched::open("occluded-reader.json", true);
    watched.file_events(10);
    assert!(watched.reads <= 1, "reads: {}", watched.reads);
    assert!(!watched.frames.is_seen());
}

#[test]
fn a_hidden_window_does_not_wake_the_board_reader_on_file_events() {
    let mut watched = Watched::open("hidden-reader.json", false);
    let before = watched.reads;
    watched
        .harness
        .input_mut()
        .viewports
        .entry(ViewportId::ROOT)
        .or_default()
        .events
        .push(ViewportEvent::Close);
    watched.step();
    assert!(watched.harness.state().is_hidden());
    watched.later(5_000);
    watched.file_events(10);
    assert!(
        watched.reads - before <= 1,
        "reads: {}",
        watched.reads - before
    );
    assert!(!watched.frames.is_seen());
}

#[test]
fn returning_on_screen_wakes_the_board_reader_at_once() {
    let mut watched = Watched::open("returning-reader.json", true);
    watched.file_events(10);
    let before = watched.reads;
    watched.occlude(false);
    assert!(watched.frames.is_seen());
    assert_eq!(watched.reads, before + 1);
    watched.later(5_000);
    assert!(!watched.frames.is_seen());
    watched.file_events(1);
    assert_eq!(watched.reads, before + 2);
}

#[test]
fn switching_devboard_tab_closes_opened_row() {
    use prw_dev::panes::DevCard;
    use prw_window::devpanes::DevPanes;

    struct TabState {
        panes: DevPanes,
        card: DevCard,
    }

    let mut board = Board::new(board_fixture());
    board.opened = Some(("FEATURES QUEUE".into(), "Item 1".into()));
    let mut panes = DevPanes::new();
    panes.set_board(board);
    let mut set_up = false;
    let mut h = Harness::builder()
        .with_size(vec2(700.0, 500.0))
        .with_pixels_per_point(2.0)
        .build_ui_state(
            move |ui, s: &mut TabState| {
                if !set_up {
                    prw_ui::theme::install(ui.ctx(), &prw_ui::theme::SPRING_NIGHT);
                    prw_dev::fonts::Fonts::install(ui.ctx());
                    set_up = true;
                }
                s.panes.tick(ui.ctx(), true);
                s.panes.draw(ui, s.card);
            },
            TabState {
                panes,
                card: DevCard::Lanes,
            },
        );
    h.run_steps(2);
    assert!(
        h.state().panes.board().unwrap().opened.is_some(),
        "row stays open while staying on the same devboard tab"
    );

    h.state_mut().card = DevCard::Topics;
    h.run_steps(2);
    assert!(
        h.state().panes.board().unwrap().opened.is_none(),
        "switching devboard tab must close opened row"
    );
}
