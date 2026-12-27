use crate::common;
use crate::panelled;

use common::bars::Bars;
use common::watching::Watching;
use eframe::egui::{
    self, vec2, Event, Key, Modifiers, OutputCommand, ViewportCommand, ViewportEvent, ViewportId,
};
use eframe::App as _;
use egui_kittest::kittest::Queryable;
use panelled::Panelled;
use prw_answers::uninstall::AppFate;
use prw_types::System;
use prw_window::app::App;
use prw_window::around::Around;
use prw_window::loginitem::{AskedStore, Login, LoginItem, LoginState, MemAsked};
use prw_window::logs::{LogName, LogsState};
use prw_window::logspane::LogsPane;
use prw_window::pane::Pane;
use prw_window::panel::PanelAnswer;
use prw_window::sessions::ScreenSize;
use prw_window::shell::Shell;
use prw_window::systemerror::SystemError;
use prw_window::terminal::{TerminalGo, TerminalState, TerminalTab};
use prw_window::terminaldata::{TermCursor, TerminalSnapshot};
use prw_window::terminalpane::TerminalPane;
use prw_window::traymenu::{Choice, Entry, TrayMenu};
use prw_window::uninstall::{Question, UninstallState};
use prw_window::uninstalldialog::UninstallDialog;
use prw_window::updateline::{Show, UpdateInstall, UpdateLine, UpdateText};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{channel, Receiver};
use std::sync::{Arc, Mutex};

const PANEL_WORLD: &str = include_str!("worlds/panel.json");

#[derive(Default)]
struct SpyAround {
    calls: Mutex<Vec<String>>,
    no_trash: AtomicBool,
}

impl SpyAround {
    fn calls(&self) -> Vec<String> {
        self.calls.lock().unwrap().clone()
    }
}

struct SpyHandle(Arc<SpyAround>);

impl Around for SpyHandle {
    fn stop_everything(&self, reason: &str) -> Receiver<String> {
        self.0.calls.lock().unwrap().push(format!("stop {reason}"));
        let (send, recv) = channel();
        let _ = send.send("stopped".into());
        recv
    }

    fn leaving(&self, shown: bool, reason: &str) -> Receiver<String> {
        self.0
            .calls
            .lock()
            .unwrap()
            .push(format!("leaving {shown} {reason}"));
        let (send, recv) = channel();
        let _ = send.send("left".into());
        recv
    }

    fn leaving_to(&self, bundle: &Path, shown: bool, reason: &str) -> Receiver<String> {
        self.0
            .calls
            .lock()
            .unwrap()
            .push(format!("leaving_to {} {shown} {reason}", bundle.display()));
        let (send, recv) = channel();
        let _ = send.send("left".into());
        recv
    }

    fn report(&self, message: &str, detail: &str) {
        self.0
            .calls
            .lock()
            .unwrap()
            .push(format!("report {message} | {detail}"));
    }

    fn uninstalled(&self) {
        self.0.calls.lock().unwrap().push("uninstalled".into());
    }

    fn app_after_uninstall(&self) -> AppFate {
        AppFate::Goes
    }

    fn trash_app(&self) -> Result<(), SystemError> {
        if self.0.no_trash.load(Ordering::Relaxed) {
            return Err(SystemError::NoTrash("/opt/pr-watch".into()));
        }
        self.0.calls.lock().unwrap().push("trash".into());
        Ok(())
    }
}

struct UnsupportedLogin {
    registered: Arc<AtomicBool>,
}

impl LoginItem for UnsupportedLogin {
    fn state(&self) -> LoginState {
        LoginState::Off
    }

    fn register(&self) -> Result<(), SystemError> {
        self.registered.store(true, Ordering::SeqCst);
        Err(SystemError::Login("unsupported".into()))
    }

    fn unregister(&self) -> Result<(), SystemError> {
        Ok(())
    }

    fn open_settings(&self) {}

    fn supported(&self) -> bool {
        false
    }
}

fn temp_dir(name: &str) -> PathBuf {
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
        .join(format!("prw-cross-os-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

#[test]
fn closing_window_without_tray_exits_cleanly_instead_of_hiding() {
    let dir = temp_dir("close-no-tray");
    let layout = dir.join("layout.json");
    let spy = Arc::new(SpyAround::default());
    let registered = Arc::new(AtomicBool::new(false));
    let login = Login::new(
        Box::new(UnsupportedLogin {
            registered: Arc::clone(&registered),
        }),
        Box::new(MemAsked::default()),
    );
    let (_swap, swapped) = channel();
    let shell = Shell::new(Box::new(SpyHandle(Arc::clone(&spy))), login, swapped);
    let (prw, _) = Panelled::new(&[PANEL_WORLD]);
    let mut harness =
        prw_ui::kit_harness::builder(&prw_ui::theme::SPRING_NIGHT, crate::common::setup)
            .with_size(vec2(1000.0, 700.0))
            .build_eframe(move |_cc| App::new(layout, Box::new(prw)).with_shell(shell));
    harness.run_steps(3);

    harness
        .input_mut()
        .viewports
        .entry(ViewportId::ROOT)
        .or_default()
        .events
        .push(ViewportEvent::Close);
    harness.step();
    let commands = harness.output().viewport_output[&ViewportId::ROOT]
        .commands
        .clone();

    assert!(
        !commands.contains(&ViewportCommand::CancelClose),
        "no-tray close must not cancel close: {commands:?}"
    );
    assert!(
        !commands.contains(&ViewportCommand::Visible(false)),
        "no-tray close must not hide forever: {commands:?}"
    );
    assert!(
        commands.contains(&ViewportCommand::Close),
        "no-tray close must trigger quit: {commands:?}"
    );
    assert_eq!(spy.calls(), ["stop window close"]);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn unsupported_login_skips_registration_returns_none_and_omits_tray_entry() {
    struct SharedAsked(Arc<MemAsked>);
    impl AskedStore for SharedAsked {
        fn exists(&self) -> bool {
            self.0.exists()
        }
        fn mark(&self) {
            self.0.mark();
        }
        fn clear(&self) {
            self.0.clear();
        }
    }
    let registered = Arc::new(AtomicBool::new(false));
    let asked = Arc::new(MemAsked::default());
    let mut login = Login::new(
        Box::new(UnsupportedLogin {
            registered: Arc::clone(&registered),
        }),
        Box::new(SharedAsked(Arc::clone(&asked))),
    );

    assert_eq!(login.once_by_default(), Ok(()));
    assert!(!asked.exists(), "unsupported login must not mark asked");
    assert!(
        !registered.load(Ordering::SeqCst),
        "unsupported login must not call register"
    );
    assert_eq!(login.seen_on(1.0), None);
    assert_eq!(login.seen_on(5.0), None);

    let answer: PanelAnswer = serde_json::from_str(PANEL_WORLD).unwrap();
    let menu = TrayMenu {
        answer: Some(&answer),
        lost: None,
        checking: false,
        login_on: login.seen_on(10.0),
    };
    assert!(
        !menu.entries().iter().any(|entry| matches!(
            entry,
            Entry::Item {
                choice: Choice::ToggleLogin,
                ..
            }
        )),
        "Open at Login must be omitted when login_on is None"
    );
}

#[test]
fn update_dialog_renders_clickable_release_link_on_read_only_refusal() {
    let dir = temp_dir("update-link");
    let layout = dir.join("layout.json");
    let release_url = "https://github.com/acme/pr-watch/releases/tag/v1.261.17";
    let update = UpdateLine {
        show: Show::Line,
        words: "Update to v1.261.17".into(),
        why: None,
        dialog: UpdateText {
            sub: "v1.261.16 -> v1.261.17".into(),
            warnings: vec![],
            notes: vec![],
        },
    };
    let (prw, _) = Watching::new();
    let prw = prw
        .update_answers(vec![Ok(update)])
        .update_now_install_answers(vec![Ok(UpdateInstall::failed(
            "not updated: folder is read-only",
            Some(release_url.into()),
        ))]);
    let mut harness =
        prw_ui::kit_harness::builder(&prw_ui::theme::SPRING_NIGHT, crate::common::setup)
            .with_size(vec2(1200.0, 800.0))
            .build_eframe(move |_cc| App::new(layout, Box::new(prw)));
    harness.run_steps(6);

    harness
        .get_by_role_and_label(egui::Role::Button, "Update to v1.261.17")
        .click();
    harness.run_steps(6);
    harness
        .get_by_role_and_label(egui::Role::Button, "Update now")
        .click();
    harness.run_steps(8);

    harness.get_by_label("not updated: folder is read-only");
    harness.get_by_label("Open release page \u{2197}").click();
    harness.step();
    let opened: Vec<String> = harness
        .output()
        .platform_output
        .commands
        .iter()
        .filter_map(|cmd| match cmd {
            OutputCommand::OpenUrl(open) => Some(open.url.clone()),
            _ => None,
        })
        .collect();
    assert!(
        opened.iter().any(|url| url == release_url),
        "expected {release_url} in {opened:?}"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn menu_bar_uninstall_opens_uninstall_dialog() {
    let dir = temp_dir("menu-uninstall");
    let layout = dir.join("layout.json");
    let spy = Arc::new(SpyAround::default());
    let bars = Bars::default();
    let tray = bars.tray();
    let (_swap, swapped) = channel();
    let login = Login::new(
        Box::new(UnsupportedLogin {
            registered: Arc::new(AtomicBool::new(false)),
        }),
        Box::new(MemAsked::default()),
    );
    let shell = Shell::new(Box::new(SpyHandle(Arc::clone(&spy))), login, swapped);
    let (prw, _) = Panelled::new(&[PANEL_WORLD]);
    let mut harness =
        prw_ui::kit_harness::builder(&prw_ui::theme::SPRING_NIGHT, crate::common::setup)
            .with_size(vec2(1200.0, 800.0))
            .build_eframe(move |_cc| {
                App::new(layout, Box::new(prw))
                    .with_tray(tray)
                    .with_shell(shell)
            });
    harness.run_steps(4);

    let sender = bars.choices.lock().unwrap().clone().expect("tray choices");
    sender.send(Choice::Uninstall).unwrap();
    harness.run_steps(6);

    assert!(harness.state().on_screen(Pane::Settings));
    harness.get_by_label("Uninstall PR Watch?");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn uninstall_dialog_stays_open_while_running_and_omits_login_item_off_macos() {
    let mut state = UninstallState::default();
    state.question = Question::Running;
    let mut harness =
        prw_ui::kit_harness::builder(&prw_ui::theme::SPRING_NIGHT, crate::common::setup)
            .with_size(vec2(700.0, 500.0))
            .build_ui(move |ui| {
                UninstallDialog::show(ui.ctx(), &mut state);
            });
    harness.run_steps(3);
    harness.get_by_label("Uninstalling\u{2026}");

    harness.key_press(Key::Escape);
    harness.run_steps(3);
    harness.get_by_label("Uninstalling\u{2026}");

    for system in [System::Linux, System::Windows] {
        for app in [AppFate::Goes, AppFate::Stays] {
            let lines = UninstallDialog::changes_for(app, system);
            assert!(
                !lines.iter().any(|line| line.contains("login item")),
                "{system:?} {app:?}: {lines:?}"
            );
        }
    }
    assert!(UninstallDialog::changes_for(AppFate::Goes, System::Mac)
        .iter()
        .any(|line| line.contains("login item")));
}

#[test]
fn shell_on_exit_ignores_no_trash_and_uninstalled_app_writes_no_layout() {
    let spy = Arc::new(SpyAround::default());
    spy.no_trash.store(true, Ordering::Relaxed);
    let (_swap, swapped) = channel();
    let login = Login::new(
        Box::new(UnsupportedLogin {
            registered: Arc::new(AtomicBool::new(false)),
        }),
        Box::new(MemAsked::default()),
    );
    let mut shell = Shell::new(Box::new(SpyHandle(Arc::clone(&spy))), login, swapped);
    shell.uninstalled(AppFate::Goes);
    shell.on_exit();
    assert!(
        !spy.calls().iter().any(|call| call.starts_with("report ")),
        "NoTrash must not report an error: {:?}",
        spy.calls()
    );

    let dir = temp_dir("no-layout-after-uninstall");
    let state_dir = dir.join("state");
    let layout = state_dir.join("layout.json");
    let (prw, _) = Panelled::new(&[PANEL_WORLD]);
    let mut app = App::new(layout.clone(), Box::new(prw)).with_shell(shell);
    let _ = std::fs::remove_dir_all(&state_dir);
    app.on_exit();
    assert!(
        !layout.exists(),
        "layout.json must not be recreated after uninstall"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn logs_filter_is_labelled_and_narrow_footers_do_not_clip_controls() {
    let mut logs = LogsState::default();
    logs.picked = LogName::Events;
    logs.events.file = "/Users/example/.pr-watch/logs/events.log".into();
    logs.events.total = 42;
    let mut logs_harness =
        prw_ui::kit_harness::builder(&prw_ui::theme::SPRING_NIGHT, crate::common::setup)
            .with_size(vec2(260.0, 260.0))
            .build_ui(move |ui| {
                let mut pane = LogsPane { state: &mut logs };
                pane.ui(ui);
            });
    logs_harness.run_steps(4);
    let screen = logs_harness.ctx.content_rect();
    let filter_input = logs_harness.get_by_role_and_label(egui::Role::TextInput, "Filter");
    assert!(screen.contains_rect(filter_input.rect()));
    let show_file = logs_harness.get_by_label("Show the file");
    assert!(
        screen.contains_rect(show_file.rect()),
        "logs_foot clipped Show the file: {:?} outside {:?}",
        show_file.rect(),
        screen
    );

    let mut term = TerminalState {
        tabs: vec![TerminalTab {
            id: 1,
            cwd: PathBuf::from("/tmp"),
            size: ScreenSize { cols: 40, rows: 10 },
            snapshot: Some(Arc::new(TerminalSnapshot {
                rows: vec![],
                cursor: TermCursor {
                    row: 0,
                    col: 0,
                    visible: false,
                },
                size: ScreenSize { cols: 40, rows: 10 },
                version: 1,
                bracketed_paste: false,
                exited: Some(1),
            })),
            selection: None,
            snap_bottom: false,
            failed: None,
        }],
        picked: 0,
        ..TerminalState::default()
    };
    let mut term_harness =
        prw_ui::kit_harness::builder(&prw_ui::theme::SPRING_NIGHT, crate::common::setup)
            .with_size(vec2(190.0, 220.0))
            .build_ui(move |ui| {
                let mut pane = TerminalPane { state: &mut term };
                pane.ui(ui);
            });
    term_harness.run_steps(4);
    let t_screen = term_harness.ctx.content_rect();
    for label in ["Restart", "Close"] {
        let btn = term_harness.get_by_role_and_label(egui::Role::Button, label);
        assert!(
            t_screen.contains_rect(btn.rect()),
            "terminal_exited clipped {label}: {:?} outside {:?}",
            btn.rect(),
            t_screen
        );
    }
}

#[test]
fn terminal_pane_shift_escape_releases_focus_without_sending_bytes() {
    let written = Arc::new(Mutex::new(Vec::<Vec<u8>>::new()));
    let written_out = Arc::clone(&written);
    let mut term = TerminalState {
        tabs: vec![TerminalTab {
            id: 1,
            cwd: PathBuf::from("/tmp"),
            size: ScreenSize { cols: 80, rows: 24 },
            snapshot: Some(Arc::new(TerminalSnapshot {
                rows: vec![],
                cursor: TermCursor {
                    row: 0,
                    col: 0,
                    visible: true,
                },
                size: ScreenSize { cols: 80, rows: 24 },
                version: 1,
                bracketed_paste: false,
                exited: None,
            })),
            selection: None,
            snap_bottom: false,
            failed: None,
        }],
        picked: 0,
        focus_next: true,
        ..TerminalState::default()
    };
    let mut harness =
        prw_ui::kit_harness::builder(&prw_ui::theme::SPRING_NIGHT, crate::common::setup)
            .with_size(vec2(600.0, 300.0))
            .build_ui(move |ui| {
                let mut pane = TerminalPane { state: &mut term };
                for go in pane.ui(ui) {
                    if let TerminalGo::Write { bytes, .. } = go {
                        written_out.lock().unwrap().push(bytes);
                    }
                }
            });
    harness.run_steps(3);
    assert!(
        harness
            .ctx
            .memory(|m| m.has_focus(TerminalState::input_id())),
        "terminal should start focused"
    );

    harness.input_mut().events.push(Event::Key {
        key: Key::Escape,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: Modifiers::SHIFT,
    });
    harness.run_steps(2);

    assert!(
        !harness
            .ctx
            .memory(|m| m.has_focus(TerminalState::input_id())),
        "Shift+Escape must release terminal focus"
    );
    assert!(
        written.lock().unwrap().is_empty(),
        "Shift+Escape must not send ESC to the PTY: {:?}",
        written.lock().unwrap()
    );
}
