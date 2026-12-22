use crate::common;

use common::watching::{fresh, window_on, Watching};
use eframe::egui::{vec2, Event, Key, Modifiers};
use eframe::App as _;
use egui_kittest::kittest::{NodeT, Queryable};
use egui_kittest::Harness;
use prw_ui::icons::Icon;
use prw_window::app::App;
use prw_window::framelayout::FrameLayout;
use prw_window::myprs::{Band, Card, MyPrs};
use prw_window::pane::Pane;
use prw_window::prw::Prw;
use prw_window::sessions::{RunStyle, ScreenHue, ScreenRun, ScreenSize};
use prw_window::slot::Slot;
use prw_window::terminal::TermSelection;
use prw_window::terminaldata::{
    TermCursor, TermPos, TerminalError, TerminalFolder, TerminalSnapshot,
};
use prw_window::tool::Tool;
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver};
use std::sync::{Arc, Mutex};

#[derive(Debug, PartialEq)]
enum FakeTermStep {
    Write(Vec<u8>),
    Clear,
}

#[derive(Default)]
struct FakeTermLog {
    next_id: u64,
    spawn_calls: usize,
    snapshot_calls: usize,
    snapshot_returns: usize,
    spawns: Vec<PathBuf>,
    writes: Vec<(u64, Vec<u8>)>,
    resizes: Vec<(u64, ScreenSize)>,
    clears: Vec<u64>,
    steps: Vec<FakeTermStep>,
    closes: Vec<u64>,
    close_all_calls: usize,
    tabs: BTreeMap<u64, TerminalSnapshot>,
}

struct FakeTerminalPrw {
    log: Arc<Mutex<FakeTermLog>>,
    folders: Arc<Mutex<Vec<TerminalFolder>>>,
    fail_spawn: Arc<AtomicBool>,
    my_prs: Option<MyPrs>,
}

impl FakeTerminalPrw {
    fn new(folders: Vec<TerminalFolder>, my_prs: Option<MyPrs>) -> (Self, Arc<Mutex<FakeTermLog>>) {
        let log = Arc::new(Mutex::new(FakeTermLog::default()));
        (
            Self {
                log: Arc::clone(&log),
                folders: Arc::new(Mutex::new(folders)),
                fail_spawn: Arc::new(AtomicBool::new(false)),
                my_prs,
            },
            log,
        )
    }

    fn run(text: &str) -> ScreenRun {
        ScreenRun {
            text: text.to_string(),
            fg: ScreenHue::Text,
            bg: ScreenHue::Ground,
            bold: false,
            dim: false,
            style: RunStyle::default(),
        }
    }
}

impl Prw for FakeTerminalPrw {
    fn layout_store(&self, path: PathBuf) -> Box<dyn prw_window::layout::LayoutStore> {
        Box::new(common::FileLayoutStore(path))
    }

    fn my_prs(&self) -> Receiver<Result<MyPrs, String>> {
        let (send, recv) = mpsc::channel();
        if let Some(prs) = &self.my_prs {
            let _ = send.send(Ok(prs.clone()));
        }
        recv
    }

    fn terminal_spawn(&self, cwd: PathBuf, size: ScreenSize) -> Result<u64, TerminalError> {
        let mut log = self.log.lock().unwrap();
        log.spawn_calls += 1;
        if self.fail_spawn.load(Ordering::SeqCst) {
            return Err(TerminalError("spawn failed".into()));
        }
        log.next_id += 1;
        let id = log.next_id;
        log.spawns.push(cwd);
        log.tabs.insert(
            id,
            TerminalSnapshot {
                rows: vec![vec![Self::run("prompt $ hello")]],
                cursor: TermCursor {
                    row: 0,
                    col: 14,
                    visible: true,
                },
                size,
                version: 1,
                bracketed_paste: false,
                exited: None,
            },
        );
        Ok(id)
    }

    fn terminal_write(&self, id: u64, bytes: Vec<u8>) {
        let mut log = self.log.lock().unwrap();
        log.steps.push(FakeTermStep::Write(bytes.clone()));
        log.writes.push((id, bytes));
    }

    fn terminal_resize(&self, id: u64, size: ScreenSize) {
        let mut log = self.log.lock().unwrap();
        log.resizes.push((id, size));
        if let Some(snap) = log.tabs.get_mut(&id) {
            snap.size = size;
            snap.version += 1;
        }
    }

    fn terminal_clear(&self, id: u64) {
        let mut log = self.log.lock().unwrap();
        log.clears.push(id);
        log.steps.push(FakeTermStep::Clear);
        if let Some(snap) = log.tabs.get_mut(&id) {
            snap.rows.clear();
            snap.cursor = TermCursor {
                row: 0,
                col: 0,
                visible: true,
            };
            snap.version += 1;
        }
    }

    fn terminal_close(&self, id: u64) {
        let mut log = self.log.lock().unwrap();
        log.closes.push(id);
        log.tabs.remove(&id);
    }

    fn terminal_close_all(&self) {
        let mut log = self.log.lock().unwrap();
        log.close_all_calls += 1;
        log.tabs.clear();
    }

    fn terminal_snapshot(&self, id: u64, since_version: Option<u64>) -> Option<TerminalSnapshot> {
        let mut log = self.log.lock().unwrap();
        log.snapshot_calls += 1;
        let snap = log.tabs.get(&id)?.clone();
        if since_version == Some(snap.version) {
            return None;
        }
        log.snapshot_returns += 1;
        Some(snap)
    }

    fn terminal_folders(&self) -> Vec<TerminalFolder> {
        self.folders.lock().unwrap().clone()
    }
}

fn temp_dir(name: &str) -> PathBuf {
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
        .join("terminal-tests")
        .join(name);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn harness_with(prw: FakeTerminalPrw, name: &str) -> Harness<'static, App> {
    let layout = fresh(name);
    let mut harness = prw_ui::kit_harness::builder(&prw_ui::theme::SPRING_NIGHT, common::setup)
        .with_size(vec2(1400.0, 900.0))
        .with_accessibility_check(true)
        .build_eframe(move |_cc| App::new(layout, Box::new(prw)));
    harness.run_steps(3);
    harness
}

fn icon_button_top(harness: &Harness<'static, App>, name: &str) -> f32 {
    harness
        .query_all_by_label(name)
        .find(|node| node.accesskit_node().toggled().is_some())
        .unwrap_or_else(|| panic!("icon bar button {name}"))
        .rect()
        .top()
}

#[test]
fn terminal_button_sits_at_bottom_of_left_bottom_below_recent() {
    assert_eq!(Tool::Sessions.icon(), Icon::Sessions);
    assert_eq!(Tool::Terminal.icon(), Icon::Terminal);
    assert_eq!(Tool::Terminal.default_slot(), Slot::LeftBottom);

    let (prw, _) = Watching::new();
    let harness = window_on(fresh("term-pos.json"), prw, vec2(1400.0, 900.0));
    let recent_top = icon_button_top(&harness, "Recent");
    let terminal_top = icon_button_top(&harness, "Terminal");
    assert!(recent_top < terminal_top);
    let bottom = harness.ctx.content_rect().bottom();
    assert!(terminal_top > bottom - 100.0);
}

#[test]
fn saved_layout_without_terminal_normalizes_with_terminal_at_end_of_left_bottom() {
    let saved = r#"{
        "view": "MyPrs",
        "left_top": {"tools": [], "open": null},
        "right_top": {"tools": ["Repos", "Detail", "ReviewQueue", "Chat"], "open": null},
        "left_bottom": {"tools": ["Sessions", "Logs", "Activity", "Errors", "Recent"], "open": null},
        "right_bottom": {"tools": [], "open": null}
    }"#;
    let mut frame: FrameLayout = serde_json::from_str(saved).unwrap();
    frame.normalize();
    assert_eq!(
        frame.left_bottom.tools.last().copied(),
        Some(Tool::Terminal)
    );
    assert_eq!(frame.slot_of(Tool::Terminal), Some(Slot::LeftBottom));
}

#[test]
fn opening_terminal_auto_spawns_in_selected_pr_repo_folder_and_falls_back_to_home() {
    let root = temp_dir("auto-spawn");
    let orders = root.join("orders");
    let home = root.join("Home");
    std::fs::create_dir_all(&orders).unwrap();
    std::fs::create_dir_all(&home).unwrap();
    let folders = vec![
        TerminalFolder {
            label: "orders".into(),
            path: orders.clone(),
            repo: Some("orders".into()),
            pr: None,
        },
        TerminalFolder {
            label: "Home".into(),
            path: home.clone(),
            repo: None,
            pr: None,
        },
    ];
    let prs = MyPrs {
        band: Band {
            cards: vec![Card {
                key: "orders#12".into(),
                repo: "orders".into(),
                number: prw_types::PrNumber::new(12),
                title: "Fix order state".into(),
                ..Card::default()
            }],
            ..Band::default()
        },
        ..MyPrs::default()
    };
    let (prw, log) = FakeTerminalPrw::new(folders.clone(), Some(prs));
    let mut harness = harness_with(prw, "term-selected-pr.json");
    harness.state_mut().state.selected = Some("orders#12".into());
    harness.state_mut().focus_pane(Pane::Terminal);
    harness.run_steps(4);
    assert_eq!(log.lock().unwrap().spawns, vec![orders]);

    let (prw2, log2) = FakeTerminalPrw::new(folders, None);
    let mut harness2 = harness_with(prw2, "term-fallback-home.json");
    harness2.state_mut().focus_pane(Pane::Terminal);
    harness2.run_steps(4);
    assert_eq!(log2.lock().unwrap().spawns, vec![home]);
}

#[test]
fn tab_add_switch_and_close_work_through_tab_strip() {
    let root = temp_dir("tabs");
    let home = root.join("Home");
    std::fs::create_dir_all(&home).unwrap();
    let folders = vec![TerminalFolder {
        label: "Home".into(),
        path: home,
        repo: None,
        pr: None,
    }];
    let (prw, log) = FakeTerminalPrw::new(folders, None);
    let mut harness = harness_with(prw, "term-tabs.json");
    harness.state_mut().focus_pane(Pane::Terminal);
    harness.run_steps(4);
    assert_eq!(harness.state().state.terminal.tabs.len(), 1);

    harness.get_by_label("New terminal").click();
    harness.run_steps(4);
    assert_eq!(harness.state().state.terminal.tabs.len(), 2);
    assert_eq!(harness.state().state.terminal.picked, 1);

    harness.get_by_label("Home").click();
    harness.run_steps(4);
    assert_eq!(harness.state().state.terminal.picked, 0);

    harness.get_by_label("Close Home (2)").click();
    harness.run_steps(4);
    assert_eq!(harness.state().state.terminal.tabs.len(), 1);
    assert_eq!(log.lock().unwrap().closes, vec![2]);
}

#[test]
fn folder_picker_spawns_tab_in_chosen_folder() {
    let root = temp_dir("folder-picker");
    let home = root.join("Home");
    let orders = root.join("orders");
    std::fs::create_dir_all(&home).unwrap();
    std::fs::create_dir_all(&orders).unwrap();
    let folders = vec![
        TerminalFolder {
            label: "Home".into(),
            path: home,
            repo: None,
            pr: None,
        },
        TerminalFolder {
            label: "orders".into(),
            path: orders.clone(),
            repo: Some("orders".into()),
            pr: None,
        },
    ];
    let (prw, log) = FakeTerminalPrw::new(folders, None);
    let mut harness = harness_with(prw, "term-folder.json");
    harness.state_mut().focus_pane(Pane::Terminal);
    harness.run_steps(4);

    harness.get_by_label("New in folder").click();
    harness.run_steps(4);
    harness.get_by_label("orders").click();
    harness.run_steps(4);
    assert_eq!(log.lock().unwrap().spawns.last(), Some(&orders));
    assert_eq!(harness.state().state.terminal.tabs.len(), 2);
}

#[test]
fn keyboard_routing_sends_ctrl_c_esc_paste_and_handles_cmd_k_clear_and_cmd_c_copy() {
    let root = temp_dir("keys");
    let home = root.join("Home");
    std::fs::create_dir_all(&home).unwrap();
    let folders = vec![TerminalFolder {
        label: "Home".into(),
        path: home,
        repo: None,
        pr: None,
    }];
    let (prw, log) = FakeTerminalPrw::new(folders, None);
    let mut harness = harness_with(prw, "term-keys.json");
    harness.state_mut().focus_pane(Pane::Terminal);
    harness.run_steps(4);

    let send_key = |harness: &mut Harness<'static, App>, event: Event| {
        harness.input_mut().events.push(event);
        harness.run_steps(2);
    };

    send_key(
        &mut harness,
        Event::Key {
            key: Key::C,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: Modifiers::CTRL,
        },
    );
    send_key(
        &mut harness,
        Event::Key {
            key: Key::Escape,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: Modifiers::NONE,
        },
    );
    send_key(&mut harness, Event::Paste("ls -la".into()));
    {
        let writes = &log.lock().unwrap().writes;
        assert_eq!(writes[0].1, b"\x03");
        assert_eq!(writes[1].1, b"\x1b");
        assert_eq!(writes[2].1, b"ls -la");
    }

    harness.state_mut().state.terminal.tabs[0].selection = Some(TermSelection {
        start: TermPos { row: 0, col: 9 },
        end: TermPos { row: 0, col: 14 },
    });
    harness.input_mut().events.push(Event::Copy);
    harness.step();
    let copied = harness
        .output()
        .platform_output
        .commands
        .iter()
        .find_map(|cmd| match cmd {
            eframe::egui::OutputCommand::CopyText(text) => Some(text.clone()),
            _ => None,
        });
    assert_eq!(copied.as_deref(), Some("hello"));
    harness.run_steps(2);

    send_key(
        &mut harness,
        Event::Key {
            key: Key::K,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: Modifiers::COMMAND,
        },
    );
    assert_eq!(log.lock().unwrap().clears, vec![1]);
}

fn keys_harness(name: &str) -> (Harness<'static, App>, Arc<Mutex<FakeTermLog>>) {
    let root = temp_dir(name);
    let home = root.join("Home");
    std::fs::create_dir_all(&home).unwrap();
    let folders = vec![TerminalFolder {
        label: "Home".into(),
        path: home,
        repo: None,
        pr: None,
    }];
    let (prw, log) = FakeTerminalPrw::new(folders, None);
    let mut harness = harness_with(prw, &format!("{name}.json"));
    harness.state_mut().focus_pane(Pane::Terminal);
    harness.run_steps(4);
    (harness, log)
}

fn cmd_k() -> Event {
    Event::Key {
        key: Key::K,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: Modifiers::COMMAND,
    }
}

#[test]
fn a_paste_and_a_clear_in_one_frame_both_reach_the_shell() {
    let (mut harness, log) = keys_harness("term-paste-clear");
    harness.input_mut().events.push(Event::Paste("ls".into()));
    harness.input_mut().events.push(cmd_k());
    harness.run_steps(2);
    let log = log.lock().unwrap();
    assert_eq!(log.writes, vec![(1, b"ls".to_vec())]);
    assert_eq!(log.clears, vec![1]);
    assert_eq!(
        log.steps,
        vec![FakeTermStep::Write(b"ls".to_vec()), FakeTermStep::Clear]
    );
}

#[test]
fn a_copy_and_typed_text_in_one_frame_both_happen() {
    let (mut harness, log) = keys_harness("term-copy-type");
    harness.state_mut().state.terminal.tabs[0].selection = Some(TermSelection {
        start: TermPos { row: 0, col: 9 },
        end: TermPos { row: 0, col: 14 },
    });
    harness.input_mut().events.push(Event::Copy);
    harness.input_mut().events.push(Event::Paste("x".into()));
    harness.step();
    let copied = harness
        .output()
        .platform_output
        .commands
        .iter()
        .find_map(|cmd| match cmd {
            eframe::egui::OutputCommand::CopyText(text) => Some(text.clone()),
            _ => None,
        });
    harness.step();
    assert_eq!(copied.as_deref(), Some("hello"));
    assert_eq!(log.lock().unwrap().writes, vec![(1, b"x".to_vec())]);
}

#[test]
fn a_clear_then_typed_text_keeps_the_order() {
    let (mut harness, log) = keys_harness("term-clear-type");
    harness.input_mut().events.push(cmd_k());
    harness.input_mut().events.push(Event::Paste("pwd".into()));
    harness.run_steps(2);
    let log = log.lock().unwrap();
    assert_eq!(log.clears, vec![1]);
    assert_eq!(log.writes, vec![(1, b"pwd".to_vec())]);
    assert_eq!(
        log.steps,
        vec![FakeTermStep::Clear, FakeTermStep::Write(b"pwd".to_vec())]
    );
}

#[test]
fn exited_shell_shows_banner_and_supports_restart_and_close() {
    let root = temp_dir("exit-banner");
    let home = root.join("Home");
    std::fs::create_dir_all(&home).unwrap();
    let folders = vec![TerminalFolder {
        label: "Home".into(),
        path: home,
        repo: None,
        pr: None,
    }];
    let (prw, log) = FakeTerminalPrw::new(folders, None);
    let mut harness = harness_with(prw, "term-exit.json");
    harness.state_mut().focus_pane(Pane::Terminal);
    harness.run_steps(4);

    {
        let mut guard = log.lock().unwrap();
        let snap = guard.tabs.get_mut(&1).unwrap();
        snap.exited = Some(42);
        snap.version += 1;
    }
    harness.run_steps(4);
    harness.get_by_label("Process exited (42)");

    harness.get_by_label("Restart").click();
    harness.run_steps(4);
    assert_eq!(harness.state().state.terminal.tabs[0].id, 2);
    assert!(harness.query_by_label("Process exited (42)").is_none());

    {
        let mut guard = log.lock().unwrap();
        let snap = guard.tabs.get_mut(&2).unwrap();
        snap.exited = Some(0);
        snap.version += 1;
    }
    harness.run_steps(4);
    harness.get_by_label("Process exited (0)");
    harness.get_by_label("Close").click();
    harness.run_steps(4);
    assert!(harness.state().state.terminal.tabs.is_empty());
}

#[test]
fn closing_app_calls_terminal_close_all() {
    let (prw, log) = FakeTerminalPrw::new(Vec::new(), None);
    let mut app = App::new(fresh("term-exit-app.json"), Box::new(prw));
    app.on_exit();
    assert_eq!(log.lock().unwrap().close_all_calls, 1);
}

#[test]
fn failed_terminal_spawn_does_not_retry_every_frame_and_resets_on_reopen() {
    let root = temp_dir("fail-spawn");
    let home = root.join("Home");
    std::fs::create_dir_all(&home).unwrap();
    let folders = vec![TerminalFolder {
        label: "Home".into(),
        path: home,
        repo: None,
        pr: None,
    }];
    let (prw, log) = FakeTerminalPrw::new(folders, None);
    prw.fail_spawn.store(true, Ordering::SeqCst);
    let fail = Arc::clone(&prw.fail_spawn);
    let mut harness = harness_with(prw, "term-fail-spawn.json");
    harness.state_mut().focus_pane(Pane::Terminal);
    harness.run_steps(6);
    assert_eq!(log.lock().unwrap().spawn_calls, 1);
    harness.get_by_label("spawn failed");

    harness.state_mut().close_pane(Pane::Terminal);
    harness.run_steps(2);
    fail.store(false, Ordering::SeqCst);
    harness.state_mut().focus_pane(Pane::Terminal);
    harness.run_steps(4);
    assert_eq!(log.lock().unwrap().spawn_calls, 2);
    assert_eq!(harness.state().state.terminal.tabs.len(), 1);
}

#[test]
fn clicking_tab_bar_still_renders_terminal_body_on_that_frame() {
    let root = temp_dir("no-flash");
    let home = root.join("Home");
    std::fs::create_dir_all(&home).unwrap();
    let folders = vec![TerminalFolder {
        label: "Home".into(),
        path: home,
        repo: None,
        pr: None,
    }];
    let (prw, _) = FakeTerminalPrw::new(folders, None);
    let mut harness = harness_with(prw, "term-no-flash.json");
    harness.state_mut().focus_pane(Pane::Terminal);
    harness.run_steps(4);
    harness.get_by_label("prompt $ hello");

    harness.get_by_label("New terminal").click();
    harness.step();
    harness.get_by_label("prompt $ hello");
}

#[test]
fn clear_header_button_is_not_dropped_when_body_also_resizes() {
    let root = temp_dir("clear-with-resize");
    let home = root.join("Home");
    std::fs::create_dir_all(&home).unwrap();
    let folders = vec![TerminalFolder {
        label: "Home".into(),
        path: home,
        repo: None,
        pr: None,
    }];
    let (prw, log) = FakeTerminalPrw::new(folders, None);
    let mut harness = harness_with(prw, "term-clear-resize.json");
    harness.state_mut().focus_pane(Pane::Terminal);
    harness.run_steps(4);

    let pos = harness.get_by_label("Clear the screen").rect().center();
    harness.state_mut().state.terminal.tabs[0].size = ScreenSize { cols: 10, rows: 2 };
    harness.input_mut().events.push(Event::PointerMoved(pos));
    harness.input_mut().events.push(Event::PointerButton {
        pos,
        button: eframe::egui::PointerButton::Primary,
        pressed: true,
        modifiers: Modifiers::NONE,
    });
    harness.input_mut().events.push(Event::PointerButton {
        pos,
        button: eframe::egui::PointerButton::Primary,
        pressed: false,
        modifiers: Modifiers::NONE,
    });
    harness.run_steps(2);
    assert_eq!(log.lock().unwrap().clears, vec![1]);
}

#[test]
fn poll_skips_unchanged_snapshots_by_version() {
    let root = temp_dir("poll-version");
    let home = root.join("Home");
    std::fs::create_dir_all(&home).unwrap();
    let folders = vec![TerminalFolder {
        label: "Home".into(),
        path: home,
        repo: None,
        pr: None,
    }];
    let (prw, log) = FakeTerminalPrw::new(folders, None);
    let mut harness = harness_with(prw, "term-poll-version.json");
    harness.state_mut().focus_pane(Pane::Terminal);
    harness.run_steps(4);

    let v0 = harness.state().state.terminal.tabs[0]
        .snapshot
        .as_ref()
        .unwrap()
        .version;
    let (before_calls, before_returns) = {
        let guard = log.lock().unwrap();
        (guard.snapshot_calls, guard.snapshot_returns)
    };
    harness.run_steps(3);
    {
        let guard = log.lock().unwrap();
        assert!(guard.snapshot_calls > before_calls);
        assert_eq!(guard.snapshot_returns, before_returns);
    }

    {
        let mut guard = log.lock().unwrap();
        let tab = guard.tabs.get_mut(&1).unwrap();
        tab.rows = vec![vec![FakeTerminalPrw::run("updated output")]];
        tab.version = v0 + 1;
    }
    harness.run_steps(2);
    harness.get_by_label("updated output");
    assert_eq!(
        harness.state().state.terminal.tabs[0]
            .snapshot
            .as_ref()
            .unwrap()
            .version,
        v0 + 1
    );
    assert_eq!(log.lock().unwrap().snapshot_returns, before_returns + 1);
}

#[test]
fn frames_without_a_new_version_share_the_tabs_snapshot() {
    let root = temp_dir("shared-snapshot");
    let home = root.join("Home");
    std::fs::create_dir_all(&home).unwrap();
    let folders = vec![TerminalFolder {
        label: "Home".into(),
        path: home,
        repo: None,
        pr: None,
    }];
    let (prw, _log) = FakeTerminalPrw::new(folders, None);
    let mut harness = harness_with(prw, "term-shared-snapshot.json");
    harness.state_mut().focus_pane(Pane::Terminal);
    harness.run_steps(4);

    let held = Arc::clone(
        harness.state().state.terminal.tabs[0]
            .snapshot
            .as_ref()
            .unwrap(),
    );
    harness.run_steps(2);

    let tab_snapshot = harness.state().state.terminal.tabs[0]
        .snapshot
        .as_ref()
        .unwrap();
    assert!(Arc::ptr_eq(&held, tab_snapshot));
    assert_eq!(Arc::strong_count(&held), 2);
}

#[test]
fn folder_list_refreshes_on_reopen_and_folder_picker_open() {
    let root = temp_dir("refresh-folders");
    let home = root.join("Home");
    let added = root.join("added-repo");
    std::fs::create_dir_all(&home).unwrap();
    std::fs::create_dir_all(&added).unwrap();
    let (prw, _) = FakeTerminalPrw::new(
        vec![TerminalFolder {
            label: "Home".into(),
            path: home,
            repo: None,
            pr: None,
        }],
        None,
    );
    let shared_folders = Arc::clone(&prw.folders);
    let mut harness = harness_with(prw, "term-refresh-folders.json");
    harness.state_mut().focus_pane(Pane::Terminal);
    harness.run_steps(4);
    assert_eq!(harness.state().state.terminal.folders.len(), 1);

    shared_folders.lock().unwrap().push(TerminalFolder {
        label: "added-repo".into(),
        path: added,
        repo: None,
        pr: None,
    });
    harness.get_by_label("New in folder").click();
    harness.run_steps(4);
    harness.get_by_label("added-repo");
}

#[test]
fn copy_event_without_selection_sends_sigint_when_ctrl_held_and_not_for_mac_cmd() {
    let root = temp_dir("copy-sigint");
    let home = root.join("Home");
    std::fs::create_dir_all(&home).unwrap();
    let folders = vec![TerminalFolder {
        label: "Home".into(),
        path: home,
        repo: None,
        pr: None,
    }];
    let (prw, log) = FakeTerminalPrw::new(folders, None);
    let mut harness = harness_with(prw, "term-copy-sigint.json");
    harness.state_mut().focus_pane(Pane::Terminal);
    harness.run_steps(4);

    harness
        .input_mut()
        .events
        .push(Event::ModifiersChanged(Modifiers::CTRL));
    harness.input_mut().events.push(Event::Copy);
    harness.run_steps(2);
    assert_eq!(log.lock().unwrap().writes, vec![(1, b"\x03".to_vec())]);

    #[cfg(target_os = "macos")]
    {
        log.lock().unwrap().writes.clear();
        harness
            .input_mut()
            .events
            .push(Event::ModifiersChanged(Modifiers::MAC_CMD));
        harness.input_mut().events.push(Event::Copy);
        harness.run_steps(2);
        assert_eq!(log.lock().unwrap().writes, Vec::new());
    }
}

fn collect_rect_shapes(
    shapes: &[eframe::egui::epaint::ClippedShape],
    inside: eframe::egui::Rect,
) -> Vec<(eframe::egui::Color32, eframe::egui::Stroke)> {
    fn visit(
        shape: &eframe::egui::Shape,
        inside: eframe::egui::Rect,
        out: &mut Vec<(eframe::egui::Color32, eframe::egui::Stroke)>,
    ) {
        match shape {
            eframe::egui::Shape::Rect(r) => {
                if inside.intersects(r.rect)
                    && (r.rect.width() - inside.width()).abs() <= 2.0
                    && (r.rect.height() - inside.height()).abs() <= 2.0
                {
                    out.push((r.fill, r.stroke));
                }
            }
            eframe::egui::Shape::Vec(list) => {
                for item in list {
                    visit(item, inside, out);
                }
            }
            _ => {}
        }
    }
    let mut out = Vec::new();
    for clipped in shapes {
        visit(&clipped.shape, inside, &mut out);
    }
    out
}

#[test]
fn folder_button_lines_up_with_tabs_and_is_flat_at_rest() {
    let root = temp_dir("folder-button-align");
    let home = root.join("Home");
    std::fs::create_dir_all(&home).unwrap();
    let folders = vec![TerminalFolder {
        label: "Home".into(),
        path: home,
        repo: None,
        pr: None,
    }];
    let (prw, _) = FakeTerminalPrw::new(folders, None);
    let mut harness = harness_with(prw, "term-folder-align.json");
    harness.state_mut().focus_pane(Pane::Terminal);
    harness.run_steps(4);

    let folder_rect = harness.get_by_label("New in folder").rect();
    let add_rect = harness.get_by_label("New terminal").rect();
    let tab_rect = harness.get_by_label("Home").rect();

    assert!(
        (folder_rect.height() - add_rect.height()).abs() <= 0.5,
        "folder height {} != add height {}",
        folder_rect.height(),
        add_rect.height()
    );
    assert!(
        (folder_rect.height() - prw_ui::theme::ICON_BUTTON.y).abs() <= 0.5,
        "folder height {} != {}",
        folder_rect.height(),
        prw_ui::theme::ICON_BUTTON.y
    );
    assert!(
        (folder_rect.center().y - tab_rect.center().y).abs() <= 0.5,
        "folder center y {} != tab center y {}",
        folder_rect.center().y,
        tab_rect.center().y
    );

    let rest_shapes = collect_rect_shapes(&harness.output().shapes, folder_rect);
    assert!(
        rest_shapes.iter().all(|(fill, stroke)| {
            *fill == eframe::egui::Color32::TRANSPARENT
                && (stroke.width == 0.0 || stroke.color == eframe::egui::Color32::TRANSPARENT)
        }),
        "expected no fill or stroke at rest, got {rest_shapes:?}"
    );

    harness.get_by_label("New in folder").hover();
    harness.run_steps(2);
    let hover_shapes = collect_rect_shapes(&harness.output().shapes, folder_rect);
    assert!(
        hover_shapes
            .iter()
            .any(|(fill, _)| *fill != eframe::egui::Color32::TRANSPARENT),
        "expected hover wash when hovered, got {hover_shapes:?}"
    );
}

#[test]
fn chat_model_picker_keeps_composer_button_height() {
    let model = prw_window::chatmodel::ChatModel {
        id: "alpha".into(),
        effort: "medium".into(),
        face: "Alpha \u{b7} medium".into(),
        models: vec![prw_window::chatmodel::Offer {
            id: "alpha".into(),
            name: "Alpha".into(),
            efforts: vec!["medium".into()],
        }],
        restart: false,
    };
    let mut harness = Harness::builder()
        .with_size(vec2(320.0, 120.0))
        .build_ui(move |ui| {
            prw_ui::theme::install(ui.ctx(), &prw_ui::theme::SPRING_NIGHT);
            egui_extras::install_image_loaders(ui.ctx());
            prw_window::chatmodel::ChatModelPicker {
                model: &model,
                busy: false,
                waits: false,
            }
            .show(ui);
        });
    harness.run_steps(2);
    let rect = harness.get_by_label("Alpha \u{b7} medium").rect();
    assert!(
        (rect.height() - prw_ui::theme::COMPOSER_BUTTON.y).abs() <= 0.5,
        "chat model picker height {} != {}",
        rect.height(),
        prw_ui::theme::COMPOSER_BUTTON.y
    );
}

#[test]
fn clear_button_uses_clear_the_screen_and_picked_tab_uses_picked_fill() {
    fn walk_rects(
        shape: &eframe::egui::Shape,
        point: eframe::egui::Pos2,
        out: &mut Vec<eframe::egui::Color32>,
    ) {
        match shape {
            eframe::egui::Shape::Rect(r) if r.rect.contains(point) && r.fill.a() > 0 => {
                out.push(r.fill);
            }
            eframe::egui::Shape::Vec(list) => {
                for item in list {
                    walk_rects(item, point, out);
                }
            }
            _ => {}
        }
    }
    let root = temp_dir("clear-label-tab-fill");
    let home = root.join("Home");
    std::fs::create_dir_all(&home).unwrap();
    let folders = vec![TerminalFolder {
        label: "Home".into(),
        path: home,
        repo: None,
        pr: None,
    }];
    let (prw, _) = FakeTerminalPrw::new(folders, None);
    let mut harness = harness_with(prw, "term-clear-label-tab-fill.json");
    harness.state_mut().focus_pane(Pane::Terminal);
    harness.run_steps(4);

    harness.get_by_label("Clear the screen");
    let tab_rect = harness.get_by_label("Home").rect();
    let t = prw_ui::theme::tokens(&harness.ctx);
    let mut fills = Vec::new();
    for clipped in &harness.output().shapes {
        walk_rects(&clipped.shape, tab_rect.center(), &mut fills);
    }
    assert!(
        fills.contains(&t.picked),
        "picked terminal tab must fill with t.picked {:?}, got {fills:?}",
        t.picked
    );
}

#[test]
fn folder_button_reads_new_in_folder_with_matching_hover() {
    let root = temp_dir("folder-label-hover");
    let home = root.join("Home");
    std::fs::create_dir_all(&home).unwrap();
    let folders = vec![TerminalFolder {
        label: "Home".into(),
        path: home,
        repo: None,
        pr: None,
    }];
    let (prw, _) = FakeTerminalPrw::new(folders, None);
    let mut harness = harness_with(prw, "term-new-in-folder.json");
    harness.state_mut().focus_pane(Pane::Terminal);
    harness.run_steps(4);

    let button = harness.get_by_label("New in folder");
    button.hover();
    harness.run_steps(40);
    assert_eq!(
        harness.query_all_by_label("New in folder").count(),
        2,
        "button label and hover tooltip both read New in folder"
    );
}

fn code_bg_bottom(harness: &Harness<'static, App>) -> f32 {
    fn visit(shape: &eframe::egui::Shape, ground: eframe::egui::Color32, bottom: &mut f32) {
        match shape {
            eframe::egui::Shape::Rect(r) if r.fill == ground => {
                *bottom = bottom.max(r.rect.bottom());
            }
            eframe::egui::Shape::Vec(list) => {
                for item in list {
                    visit(item, ground, bottom);
                }
            }
            _ => {}
        }
    }
    let ground = prw_ui::theme::SPRING_NIGHT.code_bg;
    let mut bottom = 0.0;
    for clipped in &harness.output().shapes {
        visit(&clipped.shape, ground, &mut bottom);
    }
    bottom
}

#[test]
fn empty_terminal_pane_fills_to_the_bottom_like_a_running_one() {
    let root = temp_dir("empty-fill");
    let home = root.join("Home");
    std::fs::create_dir_all(&home).unwrap();
    let folders = vec![TerminalFolder {
        label: "Home".into(),
        path: home,
        repo: None,
        pr: None,
    }];
    let (prw, _) = FakeTerminalPrw::new(folders.clone(), None);
    let mut running = harness_with(prw, "term-fill-running.json");
    running.state_mut().focus_pane(Pane::Terminal);
    running.run_steps(4);
    let running_bottom = code_bg_bottom(&running);

    let (prw, _) = FakeTerminalPrw::new(folders, None);
    prw.fail_spawn.store(true, Ordering::SeqCst);
    let mut empty = harness_with(prw, "term-fill-empty.json");
    empty.state_mut().focus_pane(Pane::Terminal);
    empty.run_steps(4);
    let said = empty.get_by_label("spawn failed").rect();
    let pane = empty.state().pane_rect(Pane::Terminal).unwrap();
    assert!(
        (said.center().x - pane.center().x).abs() <= 1.0,
        "{said:?} is in the middle of {pane:?}, as in the other panes"
    );
    assert!(running_bottom > 100.0, "running body not drawn");
    assert!(
        (code_bg_bottom(&empty) - running_bottom).abs() <= 1.0,
        "empty pane ground ends at {}, running at {running_bottom}",
        code_bg_bottom(&empty)
    );
}

#[test]
fn the_folder_path_stands_on_the_line_of_the_tabs() {
    let home = temp_dir("path-line").join("Home");
    std::fs::create_dir_all(&home).unwrap();
    let shown = prw_window::terminal::TerminalState::display_cwd(&home);
    let folders = vec![TerminalFolder {
        label: "Home".into(),
        path: home,
        repo: None,
        pr: None,
    }];
    let (prw, _) = FakeTerminalPrw::new(folders, None);
    let mut harness = harness_with(prw, "term-path-line.json");
    harness.state_mut().focus_pane(Pane::Terminal);
    harness.run_steps(4);
    let tab = harness.get_by_label("Home").rect();
    let path = harness.get_by_label(&shown).rect();
    assert!(
        (path.center().y - tab.center().y).abs() <= 0.5,
        "{path:?} and {tab:?}"
    );
}

#[test]
fn an_empty_terminal_and_an_empty_folder_list_say_what_to_do() {
    let (prw, _) = FakeTerminalPrw::new(Vec::new(), None);
    let mut harness = harness_with(prw, "term-empty-words.json");
    harness.state_mut().focus_pane(Pane::Terminal);
    harness.run_steps(4);
    harness.state_mut().state.terminal.tabs.clear();
    harness.state_mut().state.terminal.user_closed_all = true;
    harness.run_steps(4);
    harness.get_by_label("No terminal open. Press + to open one.");
    harness.get_by_label("New in folder").click();
    harness.run_steps(4);
    harness.get_by_label("No folder yet. Set a repo's folder in Settings › Repos & rules.");
}

fn card_of(repo: &str, number: u64) -> Card {
    Card {
        key: format!("{repo}#{number}"),
        repo: repo.into(),
        number: prw_types::PrNumber::new(number),
        title: "A change".into(),
        ..Card::default()
    }
}

fn folder_of(label: &str, path: PathBuf, repo: &str, pr: Option<u64>) -> TerminalFolder {
    TerminalFolder {
        label: label.into(),
        path,
        repo: Some(repo.into()),
        pr: pr.map(prw_types::PrNumber::new),
    }
}

fn spawn_cwd_for_selected(folders: Vec<TerminalFolder>, name: &str) -> Vec<PathBuf> {
    let prs = MyPrs {
        band: Band {
            cards: vec![card_of("orders", 12)],
            ..Band::default()
        },
        ..MyPrs::default()
    };
    let (prw, log) = FakeTerminalPrw::new(folders, Some(prs));
    let mut harness = harness_with(prw, name);
    harness.state_mut().state.selected = Some("orders#12".into());
    harness.state_mut().focus_pane(Pane::Terminal);
    harness.run_steps(4);
    let spawns = log.lock().unwrap().spawns.clone();
    spawns
}

#[test]
fn plus_opens_in_the_selected_prs_own_folder_by_repo_and_number() {
    let root = temp_dir("pr-own");
    let other = root.join("orders-7");
    let own = root.join("orders-12");
    let home = root.join("Home");
    for dir in [&other, &own, &home] {
        std::fs::create_dir_all(dir).unwrap();
    }
    let folders = vec![
        folder_of("shop #7", other, "shop", Some(7)),
        folder_of("orders #7", root.join("orders-7"), "orders", Some(7)),
        folder_of("orders #12", own.clone(), "orders", Some(12)),
        TerminalFolder {
            label: "Home".into(),
            path: home,
            repo: None,
            pr: None,
        },
    ];
    assert_eq!(
        spawn_cwd_for_selected(folders, "term-pr-own.json"),
        vec![own]
    );
}

#[test]
fn plus_falls_back_to_the_repo_settings_folder_then_home() {
    let root = temp_dir("pr-fallback");
    let settings = root.join("orders-settings");
    let home = root.join("Home");
    for dir in [&settings, &home] {
        std::fs::create_dir_all(dir).unwrap();
    }
    let with_settings = vec![
        folder_of("orders", settings.clone(), "orders", None),
        TerminalFolder {
            label: "Home".into(),
            path: home.clone(),
            repo: None,
            pr: None,
        },
    ];
    assert_eq!(
        spawn_cwd_for_selected(with_settings, "term-pr-settings.json"),
        vec![settings]
    );
    let only_home = vec![
        folder_of("shop", root.join("shop"), "shop", None),
        TerminalFolder {
            label: "Home".into(),
            path: home.clone(),
            repo: None,
            pr: None,
        },
    ];
    assert_eq!(
        spawn_cwd_for_selected(only_home, "term-pr-home.json"),
        vec![home]
    );
}
