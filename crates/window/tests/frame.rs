#[cfg(feature = "plus")]
use eframe::egui::{Context, ViewportCommand};
use eframe::egui::{Key, Modifiers, Role, ViewportEvent, ViewportId};
use egui_kittest::{
    kittest::{NodeT, Queryable},
    Harness,
};
use prw_ui::theme;
use prw_window::accounts::{Access, Accounts};
use prw_window::addrepo::SeenRepo;
use prw_window::app::App;
#[cfg(feature = "plus")]
use prw_window::appmenu::AppMenu;
use prw_window::folds::Folds;
use prw_window::framelayout::FrameLayout;
use prw_window::keys::Act;
use prw_window::mainview::MainView;
use prw_window::menuaction::MenuAction;
use prw_window::myprs::MyPrs;
use prw_window::pane::Pane;
use prw_window::panel::PanelAnswer;
use prw_window::panelsizes::PanelSizes;
use prw_window::prw::{CardAction, Prw};
use prw_window::queue::QueueAnswer;
use prw_window::search::Scope;
use prw_window::slot::Slot;
use prw_window::tool::Tool;
#[cfg(feature = "plus")]
use prw_window::tray::{Bar, Item, Listen, Tray};
#[cfg(feature = "plus")]
use prw_window::traymenu::{Choice, Entry};
use prw_window::whatsnew::WhatsNew;
use serde_json::Value;
#[cfg(feature = "plus")]
use std::cell::RefCell;
use std::path::{Path, PathBuf};
#[cfg(feature = "plus")]
use std::rc::Rc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{mpsc, Arc};

fn fresh(name: &str) -> PathBuf {
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("frame");
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join(name);
    let _ = std::fs::remove_file(&file);
    file
}

fn value(frame: &FrameLayout) -> Value {
    serde_json::to_value(frame).unwrap()
}

fn on_file(file: &Path) -> FrameLayout {
    serde_json::from_str(&std::fs::read_to_string(file).unwrap()).expect("the file holds a layout")
}

struct Counting {
    asked: Arc<AtomicUsize>,
    panel: Option<PanelAnswer>,
    queue: Option<QueueAnswer>,
}

impl Counting {
    fn plain(asked: Arc<AtomicUsize>) -> Self {
        Self {
            asked,
            panel: None,
            queue: None,
        }
    }

    fn with_bars(asked: Arc<AtomicUsize>) -> Self {
        let panel = serde_json::from_str::<PanelAnswer>(include_str!("worlds/panel.json")).unwrap();
        let queue = serde_json::from_str::<QueueAnswer>(include_str!("worlds/queue.json")).unwrap();
        Self {
            asked,
            panel: Some(panel),
            queue: Some(queue),
        }
    }
}

impl Prw for Counting {
    fn layout_store(&self, path: std::path::PathBuf) -> Box<dyn prw_window::layout::LayoutStore> {
        Box::new(crate::common::FileLayoutStore(path))
    }

    fn reviews(&self) -> std::sync::mpsc::Receiver<Result<prw_window::reviews::Reviews, String>> {
        std::sync::mpsc::channel().1
    }

    fn sessions(
        &self,
        _page: usize,
    ) -> std::sync::mpsc::Receiver<Result<prw_window::sessions::SessionsAnswer, String>> {
        std::sync::mpsc::channel().1
    }

    fn session_screen(
        &self,
        _id: String,
        _since: String,
    ) -> std::sync::mpsc::Receiver<Result<prw_window::sessions::Screen, String>> {
        std::sync::mpsc::channel().1
    }

    fn activity(
        &self,
        _ask: prw_window::activity::ActivityAsk,
    ) -> std::sync::mpsc::Receiver<Result<prw_window::activity::ActivityAnswer, String>> {
        std::sync::mpsc::channel().1
    }

    fn logs(
        &self,
        _ask: prw_window::logs::LogsAsk,
    ) -> std::sync::mpsc::Receiver<Result<prw_window::logs::LogsAnswer, String>> {
        std::sync::mpsc::channel().1
    }

    fn tickets(
        &self,
        _read: prw_window::tickets::TicketsRead,
    ) -> std::sync::mpsc::Receiver<Result<prw_window::tickets::Tickets, String>> {
        std::sync::mpsc::channel().1
    }

    fn welcome(&self) -> std::sync::mpsc::Receiver<Result<prw_window::welcome::Welcome, String>> {
        std::sync::mpsc::channel().1
    }

    fn keys(
        &self,
    ) -> std::sync::mpsc::Receiver<Result<std::collections::BTreeMap<String, String>, String>> {
        std::sync::mpsc::channel().1
    }

    fn keep_keys(
        &self,
        _keys: std::collections::BTreeMap<String, String>,
    ) -> std::sync::mpsc::Receiver<Result<String, String>> {
        std::sync::mpsc::channel().1
    }

    fn panel(&self) -> mpsc::Receiver<Result<PanelAnswer, String>> {
        let (send, receive) = mpsc::channel();
        match &self.panel {
            Some(panel) => {
                let _ = send.send(Ok(panel.clone()));
            }
            None => {
                let _ = send.send(Err("no answer".into()));
            }
        }
        receive
    }

    fn queue(&self) -> mpsc::Receiver<Result<QueueAnswer, String>> {
        let (send, receive) = mpsc::channel();
        if let Some(queue) = &self.queue {
            let _ = send.send(Ok(queue.clone()));
        }
        receive
    }

    fn whats_new(&self, _version: String) -> mpsc::Receiver<Result<WhatsNew, String>> {
        let (send, receive) = mpsc::channel();
        let _ = send.send(Ok(WhatsNew {
            ok: true,
            ..WhatsNew::default()
        }));
        receive
    }

    fn check_now(&self) -> mpsc::Receiver<Result<String, String>> {
        let asked = self.asked.fetch_add(1, Ordering::SeqCst) + 1;
        let (send, receive) = mpsc::channel();
        send.send(Ok(format!("Check {asked} done"))).unwrap();
        receive
    }

    fn my_prs(&self) -> mpsc::Receiver<Result<MyPrs, String>> {
        let (send, receive) = mpsc::channel();
        send.send(Ok(MyPrs::default())).unwrap();
        receive
    }

    fn card_action(&self, _action: CardAction) -> mpsc::Receiver<Result<String, String>> {
        let (send, receive) = mpsc::channel();
        let _ = send.send(Ok(String::new()));
        receive
    }

    fn seen_repos(&self) -> mpsc::Receiver<Result<Vec<SeenRepo>, String>> {
        mpsc::channel().1
    }

    fn add_repo(&self, _repo: String) -> mpsc::Receiver<Result<String, String>> {
        mpsc::channel().1
    }

    fn accounts(&self) -> mpsc::Receiver<Result<Accounts, String>> {
        mpsc::channel().1
    }

    fn set_setting(&self, _key: String, _value: String) -> mpsc::Receiver<Result<String, String>> {
        mpsc::channel().1
    }

    fn check_access(&self) -> mpsc::Receiver<Result<Access, String>> {
        mpsc::channel().1
    }

    fn test_jira(
        &self,
        _site: String,
        _email: String,
        _token: String,
    ) -> mpsc::Receiver<Result<String, String>> {
        mpsc::channel().1
    }

    fn save_jira_login(
        &self,
        _email: String,
        _token: String,
    ) -> mpsc::Receiver<Result<String, String>> {
        mpsc::channel().1
    }

    fn errors(
        &self,
    ) -> std::sync::mpsc::Receiver<Result<prw_window::errors::ErrorsAnswer, String>> {
        std::sync::mpsc::channel().1
    }

    fn acknowledge_errors(
        &self,
        _which: prw_window::errors::Acknowledge,
    ) -> std::sync::mpsc::Receiver<Result<String, String>> {
        std::sync::mpsc::channel().1
    }

    fn health(
        &self,
        _fresh: bool,
    ) -> std::sync::mpsc::Receiver<Result<prw_window::health::Health, String>> {
        std::sync::mpsc::channel().1
    }

    fn reveal(
        &self,
        _reveal: prw_window::errors::Reveal,
    ) -> std::sync::mpsc::Receiver<Result<String, String>> {
        std::sync::mpsc::channel().1
    }
}

fn app_at(file: &Path) -> (App, Arc<AtomicUsize>) {
    let asked = Arc::new(AtomicUsize::new(0));
    let app = App::new(
        file.to_path_buf(),
        Box::new(Counting::plain(Arc::clone(&asked))),
    );
    (app, asked)
}

fn harness(app: App) -> Harness<'static, App> {
    prw_ui::kit_harness::builder(&prw_ui::theme::SPRING_NIGHT, crate::common::setup)
        .with_size(eframe::egui::vec2(1600.0, 900.0))
        .build_eframe(|_cc| app)
}

fn settle(harness: &mut Harness<'static, App>) {
    for _ in 0..3 {
        harness.step();
    }
}

fn shown(app: &App, pane: Pane) -> bool {
    app.on_screen(pane)
}

#[test]
fn a_kept_layout_read_back_gives_the_same_frame() {
    let file = fresh("kept.json");
    let (mut app, _) = app_at(&file);
    app.focus_pane(Pane::Logs);
    app.close_pane(Pane::Detail);
    app.keep_layout();

    let (again, _) = app_at(&file);
    assert_eq!(value(&again.frame), value(&app.frame));
    assert!(again.on_screen(Pane::Logs));
    assert!(!again.on_screen(Pane::Detail));
}

#[test]
fn the_folds_are_kept_beside_the_frame_and_read_back() {
    let file = fresh("folds-kept.json");
    let (mut app, _) = app_at(&file);
    app.focus_pane(Pane::Logs);
    app.state.folds.keep(&Folds::group("API-5"), false);
    app.state.folds.keep(&Folds::band("Quiet"), true);
    app.keep_layout();

    let (again, _) = app_at(&file);
    assert_eq!(again.state.folds, app.state.folds);
    assert!(!again.state.folds.open(&Folds::group("API-5"), true));
    assert!(again.state.folds.open(&Folds::band("Quiet"), false));
    assert_eq!(value(&again.frame), value(&app.frame));
    assert_eq!(on_file(&file).left_bottom.open, Some(Tool::Logs));
}

#[test]
fn a_file_with_only_the_frame_reads_as_no_folds() {
    let file = fresh("frame-only.json");
    std::fs::write(
        &file,
        serde_json::to_string(&FrameLayout::default()).unwrap(),
    )
    .unwrap();
    let (app, _) = app_at(&file);
    assert_eq!(app.state.folds, Folds::default());
    assert_eq!(value(&app.frame), value(&FrameLayout::default()));
}

#[test]
fn an_old_egui_tiles_file_resets_to_default_while_keeping_folds() {
    let file = fresh("old-tiles.json");
    let mut folds = Folds::default();
    folds.keep(&Folds::group("API-5"), false);
    let old = serde_json::json!({
        "tiles": {"next_id": 1, "tiles": {}},
        "root": null,
        "folds": folds,
    });
    std::fs::write(&file, old.to_string()).unwrap();

    let (app, _) = app_at(&file);
    assert_eq!(value(&app.frame), value(&FrameLayout::default()));
    assert!(!app.state.folds.open(&Folds::group("API-5"), true));
    assert_eq!(value(&on_file(&file)), value(&FrameLayout::default()));
}

#[test]
fn the_layout_is_kept_at_each_change_without_a_call_of_the_window() {
    let file = fresh("each-change.json");
    let (app, _) = app_at(&file);
    let mut harness = harness(app);
    harness.run();
    harness.state_mut().focus_pane(Pane::Logs);
    settle(&mut harness);
    assert_eq!(on_file(&file).left_bottom.open, Some(Tool::Logs));
}

#[test]
fn a_kept_layout_naming_a_tool_this_build_lacks_drops_that_tool() {
    let file = fresh("unknown-tool.json");
    let mut raw = serde_json::to_value(FrameLayout::default()).unwrap();
    raw["left_bottom"]["tools"]
        .as_array_mut()
        .unwrap()
        .push(Value::String("NoSuchTool".into()));
    raw["left_bottom"]["open"] = Value::String("NoSuchTool".into());
    std::fs::write(&file, raw.to_string()).unwrap();

    let (app, _) = app_at(&file);
    assert_eq!(value(&app.frame), value(&FrameLayout::default()));
    assert!(!app.on_screen(Pane::Detail));
}

#[cfg(not(feature = "dev"))]
#[test]
fn a_release_build_has_no_ui_kit() {
    assert!(
        Pane::ALL.iter().all(|pane| pane.title() != "UI kit"),
        "the pane list has no UI kit"
    );
}

#[cfg(feature = "dev")]
#[test]
fn a_developer_build_lists_the_ui_kit_in_the_view_menu() {
    assert!(Pane::ALL.contains(&Pane::UiKit));
    assert!(Pane::UiKit.in_view_menu(false));
}

#[test]
fn a_broken_layout_file_gives_the_default_and_is_replaced() {
    let file = fresh("broken.json");
    std::fs::write(&file, "{oops").unwrap();
    let (app, _) = app_at(&file);
    assert_eq!(value(&app.frame), value(&FrameLayout::default()));
    assert_eq!(app.state.folds, Folds::default(), "no folds");
    assert_eq!(
        value(&on_file(&file)),
        value(&FrameLayout::default()),
        "the file now holds the default"
    );
}

#[test]
fn a_change_replaces_the_layout_file_and_never_rewrites_it_in_place() {
    let file = fresh("replace.json");
    let (mut app, _) = app_at(&file);
    let before = std::fs::read_to_string(&file).unwrap();
    let held = file.with_extension("held");
    let _ = std::fs::remove_file(&held);
    std::fs::hard_link(&file, &held).unwrap();

    app.focus_pane(Pane::Logs);
    app.keep_layout();

    assert_eq!(
        std::fs::read_to_string(&held).unwrap(),
        before,
        "the old file was left whole"
    );
    assert_eq!(on_file(&file).left_bottom.open, Some(Tool::Logs));
}

#[test]
fn a_kept_layout_leaves_no_file_but_its_own() {
    let file = fresh("alone.json");
    let (mut app, _) = app_at(&file);
    app.focus_pane(Pane::Logs);
    app.keep_layout();

    let name = file.file_name().unwrap().to_string_lossy().to_string();
    let others: Vec<String> = std::fs::read_dir(file.parent().unwrap())
        .unwrap()
        .flatten()
        .map(|e| e.file_name().to_string_lossy().to_string())
        .filter(|n| n.starts_with(&name) && *n != name)
        .collect();
    assert!(others.is_empty(), "left over: {others:?}");
}

#[test]
fn check_now_and_cmd_r_ask_prw_once_each() {
    let (app, asked) = app_at(&fresh("check.json"));
    let mut harness = harness(app);
    harness.run();
    assert_eq!(
        asked.load(Ordering::SeqCst),
        0,
        "nothing is asked before a press"
    );

    harness.get_by_label("Check now").click();
    settle(&mut harness);
    assert_eq!(asked.load(Ordering::SeqCst), 1, "the button asks once");
    assert_eq!(
        harness.state().said.words(),
        None,
        "a check that works says nothing in the status bar"
    );

    harness.key_press_modifiers(Modifiers::COMMAND, Key::R);
    settle(&mut harness);
    assert_eq!(asked.load(Ordering::SeqCst), 2, "the key asks once");
}

#[test]
fn a_press_while_a_check_runs_asks_nothing() {
    let (mut app, asked) = app_at(&fresh("while.json"));
    app.act(Act::CheckNow);
    app.act(Act::CheckNow);
    assert_eq!(
        asked.load(Ordering::SeqCst),
        1,
        "the second press waits for the first answer"
    );
    assert!(app.is_checking(), "the first press still runs");
}

fn next_tool_keys() -> Modifiers {
    if cfg!(target_os = "macos") {
        Modifiers::CTRL
    } else {
        Modifiers::COMMAND
    }
}

#[cfg(feature = "plus")]
#[test]
fn keys_show_the_nth_pane_and_the_next_one() {
    let (app, _) = app_at(&fresh("tabs.json"));
    let mut harness = harness(app);
    harness.run();
    #[cfg(not(feature = "dev"))]
    let (eighth, next) = (Pane::Logs, Pane::Activity);
    #[cfg(feature = "dev")]
    let (eighth, next) = (Pane::Chat, Pane::BuildUsage);
    assert!(!shown(harness.state(), eighth));

    harness.key_press_modifiers(Modifiers::COMMAND, Key::Num8);
    settle(&mut harness);
    assert!(shown(harness.state(), eighth));

    harness.key_press_modifiers(next_tool_keys(), Key::Tab);
    settle(&mut harness);
    assert!(shown(harness.state(), next));
}

#[test]
fn ctrl_tab_steps_from_the_tool_clicked_with_the_mouse() {
    let (app, _) = app_at(&fresh("tab-clicked.json"));
    let mut harness = harness(app);
    harness.run();

    harness
        .query_all_by_label("Logs")
        .find(|node| node.accesskit_node().toggled().is_some())
        .expect("an icon button named Logs")
        .click();
    settle(&mut harness);
    assert!(shown(harness.state(), Pane::Logs));

    harness.key_press_modifiers(next_tool_keys(), Key::Tab);
    settle(&mut harness);
    assert!(shown(harness.state(), Pane::Activity));
}

#[test]
fn ctrl_tab_steps_through_the_tools_of_a_slot_and_wraps() {
    let (app, _) = app_at(&fresh("tab-group.json"));
    let mut harness = harness(app);
    harness.run();
    harness.state_mut().focus_pane(Pane::Detail);
    let mut seen = Vec::new();
    for _ in 0..4 {
        harness.key_press_modifiers(next_tool_keys(), Key::Tab);
        settle(&mut harness);
        seen.push(
            harness
                .state()
                .frame
                .right_top
                .tools
                .iter()
                .map(|tool| tool.pane())
                .find(|pane| shown(harness.state(), *pane)),
        );
    }
    #[cfg(not(feature = "dev"))]
    assert_eq!(
        seen,
        [
            Some(Pane::Queue),
            Some(Pane::Chat),
            Some(Pane::Sidebar),
            Some(Pane::Detail)
        ],
    );
    #[cfg(feature = "dev")]
    assert_eq!(
        seen,
        [
            Some(Pane::Queue),
            Some(Pane::Chat),
            Some(Pane::BuildUsage),
            Some(Pane::BuildActivity)
        ],
    );
}

#[test]
fn the_view_menu_brings_a_closed_pane_back_and_resets_the_layout() {
    let (app, _) = app_at(&fresh("view.json"));
    let mut harness = harness(app);
    harness.run();
    assert!(!harness.state().on_screen(Pane::Logs));

    harness
        .state_mut()
        .menu_action(MenuAction::Show(Pane::Logs));
    harness.run();
    assert!(harness.state().on_screen(Pane::Logs));

    harness.state_mut().menu_action(MenuAction::ResetLayout);
    harness.run();
    assert_eq!(
        value(&harness.state().frame),
        value(&FrameLayout::default()),
        "Reset layout gives the default"
    );
}

#[test]
fn version_sits_in_the_status_bar_at_least_24px_tall() {
    let asked = Arc::new(AtomicUsize::new(0));
    let app = App::new(fresh("version.json"), Box::new(Counting::with_bars(asked)));
    let mut harness = harness(app);
    harness.run_steps(4);

    let button = harness.get_by_role_and_label(Role::Button, "What's new");
    let rect = button.rect();
    let content = harness.ctx.content_rect();
    assert!(rect.height() >= 24.0);
    assert!(rect.top() >= content.bottom() - 30.0);
    assert!(rect.right() >= content.right() - 20.0);

    button.click();
    harness.run_steps(4);
    harness.get_by_role_and_label(Role::Label, "What's new");
}

#[test]
fn tool_slots_never_stack_and_keep_open_state_across_relaunch() {
    let file = fresh("slots-relaunch.json");
    let (app, _) = app_at(&file);
    let mut harness = harness(app);
    harness.run();

    harness.state_mut().toggle_tool(Tool::Logs);
    harness.run_steps(2);
    assert!(harness.state().on_screen(Pane::Logs));

    harness.state_mut().toggle_tool(Tool::Sessions);
    harness.run_steps(2);
    assert!(harness.state().on_screen(Pane::Sessions));
    assert!(!harness.state().on_screen(Pane::Logs));

    harness.state_mut().toggle_tool(Tool::Sessions);
    harness.run_steps(2);
    assert!(!harness.state().on_screen(Pane::Sessions));

    harness.state_mut().toggle_tool(Tool::Logs);
    harness.state_mut().toggle_tool(Tool::Repos);
    harness.run_steps(2);
    assert!(harness.state().on_screen(Pane::Logs));
    assert!(harness.state().on_screen(Pane::Sidebar));
    assert!(!harness.state().on_screen(Pane::Detail));

    let (reopened, _) = app_at(&file);
    assert!(reopened.on_screen(Pane::Logs));
    assert!(reopened.on_screen(Pane::Sidebar));
    assert!(!reopened.on_screen(Pane::Detail));
}

#[cfg(feature = "plus")]
#[test]
fn status_queue_click_switches_to_reviews_and_opens_queue() {
    let asked = Arc::new(AtomicUsize::new(0));
    let app = App::new(
        fresh("status-queue.json"),
        Box::new(Counting::with_bars(asked)),
    );
    let mut harness = harness(app);
    harness.run_steps(4);
    assert_eq!(harness.state().frame.view, MainView::MyPrs);
    assert!(!harness.state().on_screen(Pane::Detail));
    assert!(!harness.state().on_screen(Pane::Queue));

    harness
        .get_by_label("PR reviews: 1 running, 2 workers")
        .click();
    harness.run_steps(4);
    assert!(harness.state().on_screen(Pane::Reviews));
    assert!(harness.state().on_screen(Pane::Queue));
    assert!(!harness.state().on_screen(Pane::Detail));
}

#[cfg(feature = "plus")]
#[test]
fn each_view_opens_its_own_right_panel_and_a_hidden_one_stays_hidden() {
    let mut frame = FrameLayout::default();
    assert_eq!(frame.right_top.open, None);
    frame.open_tool(Tool::Detail);
    assert_eq!(frame.right_top.open, Some(Tool::Detail));

    frame.set_view(MainView::Reviews);
    assert_eq!(frame.right_top.open, Some(Tool::ReviewQueue));
    frame.set_view(MainView::MyTickets);
    assert_eq!(frame.right_top.open, Some(Tool::Detail));
    frame.set_view(MainView::MyPrs);
    assert_eq!(frame.right_top.open, Some(Tool::Detail));

    frame.toggle_tool(Tool::Detail);
    frame.set_view(MainView::Reviews);
    assert_eq!(frame.right_top.open, None);

    frame.toggle_tool(Tool::Chat);
    frame.set_view(MainView::MyPrs);
    assert_eq!(frame.right_top.open, Some(Tool::Chat));
}

#[cfg(feature = "plus")]
#[test]
fn a_second_modal_replaces_the_first() {
    let mut frame = FrameLayout::default();
    frame.focus_pane(Pane::Welcome);
    frame.focus_pane(Pane::Settings);
    assert_eq!(frame.middle_pane(), Pane::List);
    assert!(!frame.on_screen(Pane::Welcome));
    assert!(frame.on_screen(Pane::Settings));

    frame.close_pane(Pane::Settings);
    assert!(!frame.on_screen(Pane::Welcome));
    assert!(!frame.on_screen(Pane::Settings));

    frame.focus_pane(Pane::Usage);
    frame.set_view(MainView::MyPrs);
    assert_eq!(frame.middle_pane(), Pane::List);
    assert!(frame.on_screen(Pane::Usage));
    assert!(!frame.on_screen(Pane::Settings));
}

fn with_repos_open_on_the_left() -> FrameLayout {
    let mut frame = FrameLayout::default();
    frame.move_tool(Tool::Repos, Slot::LeftTop, 0);
    frame.open_tool(Tool::Repos);
    frame.open_tool(Tool::Detail);
    frame
}

#[test]
fn the_panel_sizes_are_kept_and_the_panels_open_at_them() {
    let file = fresh("sizes.json");
    let mut frame = FrameLayout {
        sizes: PanelSizes {
            left: 260.0,
            right: 300.0,
            bottom: 200.0,
            bottom_left: 500.0,
        },
        ..with_repos_open_on_the_left()
    };
    frame.left_bottom.open = Some(Tool::Logs);
    std::fs::write(&file, serde_json::to_string(&frame).unwrap()).unwrap();

    let (app, _) = app_at(&file);
    assert_eq!(app.frame.sizes, frame.sizes);
    let mut harness = harness(app);
    harness.run_steps(4);

    let state = harness.state();
    let width = |pane| state.pane_rect(pane).unwrap().width();
    assert!((width(Pane::Sidebar) - 260.0).abs() < 2.0);
    assert!((width(Pane::Detail) - 300.0).abs() < 2.0);
    assert!((state.pane_rect(Pane::Logs).unwrap().height() - 200.0).abs() < 2.0);
    assert_eq!(state.frame.sizes, frame.sizes);
}

fn drag_edge(harness: &mut Harness<'static, App>, from: f32, to: f32, y: f32) {
    harness.hover_at(eframe::egui::pos2(from, y));
    harness.step();
    harness.drag_at(eframe::egui::pos2(from, y));
    harness.step();
    harness.hover_at(eframe::egui::pos2(f32::midpoint(from, to), y));
    harness.step();
    harness.hover_at(eframe::egui::pos2(to, y));
    harness.step();
    harness.drop_at(eframe::egui::pos2(to, y));
    settle(harness);
}

#[test]
fn a_dragged_panel_edge_is_written_when_it_is_let_go() {
    let file = fresh("drag-written.json");
    let (app, _) = app_at(&file);
    let mut harness = harness(app);
    harness.state_mut().focus_pane(Pane::Detail);
    harness.run_steps(4);
    let edge = harness.state().pane_rect(Pane::Detail).unwrap();
    let (from, to, y) = (edge.left(), edge.left() - 80.0, 300.0);
    harness.hover_at(eframe::egui::pos2(from, y));
    harness.step();
    harness.drag_at(eframe::egui::pos2(from, y));
    harness.step();
    harness.hover_at(eframe::egui::pos2(f32::midpoint(from, to), y));
    harness.step();
    harness.hover_at(eframe::egui::pos2(to, y));
    harness.step();
    assert_eq!(
        on_file(&file).sizes,
        PanelSizes::default(),
        "the file is not written while the edge is held"
    );

    harness.drop_at(eframe::egui::pos2(to, y));
    settle(&mut harness);
    let written = on_file(&file).sizes.right;
    assert!(
        (written - (theme::SIDE_RIGHT + 80.0)).abs() < 3.0,
        "the file holds the new width once the edge is let go, now {written}"
    );
}

#[test]
fn a_dragged_panel_keeps_its_new_width_and_reset_layout_gives_the_default_back() {
    let (app, _) = app_at(&fresh("drag-reset.json"));
    let mut harness = harness(app);
    harness.state_mut().focus_pane(Pane::Detail);
    harness.run_steps(4);
    let edge = harness.state().pane_rect(Pane::Detail).unwrap();
    drag_edge(&mut harness, edge.left(), edge.left() - 80.0, 300.0);
    let dragged = harness.state().pane_rect(Pane::Detail).unwrap().width();
    assert!(
        (dragged - (theme::SIDE_RIGHT + 80.0)).abs() < 3.0,
        "the drag widens Detail, now {dragged}"
    );
    assert!((harness.state().frame.sizes.right - dragged).abs() < 2.0);

    harness.state_mut().menu_action(MenuAction::ResetLayout);
    settle(&mut harness);
    assert!(!harness.state().on_screen(Pane::Detail));
    assert_eq!(harness.state().frame.sizes, PanelSizes::default());
    harness.state_mut().focus_pane(Pane::Detail);
    harness.run_steps(4);
    let after = harness.state().pane_rect(Pane::Detail).unwrap().width();
    assert!(
        (after - theme::SIDE_RIGHT).abs() < 2.0,
        "Reset layout draws Detail at its default again, now {after}"
    );
}

#[test]
fn a_smaller_window_cuts_the_panels_without_changing_their_kept_sizes() {
    let file = fresh("small-window.json");
    let mut frame = FrameLayout::default();
    frame.open_tool(Tool::Detail);
    frame.left_bottom.open = Some(Tool::Logs);
    std::fs::write(&file, serde_json::to_string(&frame).unwrap()).unwrap();
    let (app, _) = app_at(&file);
    let mut harness = harness(app);
    harness.run_steps(4);
    harness.set_size(eframe::egui::vec2(700.0, 500.0));
    settle(&mut harness);

    let state = harness.state();
    let cut = state.pane_rect(Pane::Detail).unwrap().width();
    assert!(
        cut < theme::SIDE_RIGHT - 10.0,
        "the small window cuts Detail, now {cut}"
    );
    assert_eq!(
        state.frame.sizes,
        PanelSizes::default(),
        "the kept sizes stay"
    );

    harness.set_size(eframe::egui::vec2(1600.0, 900.0));
    settle(&mut harness);
    let back = harness.state().pane_rect(Pane::Detail).unwrap().width();
    assert!(
        (back - theme::SIDE_RIGHT).abs() < 2.0,
        "the larger window draws Detail at the kept width, now {back}"
    );
}

#[test]
fn the_bottom_panel_runs_under_both_side_panels() {
    let file = fresh("bottom-wide.json");
    let mut frame = with_repos_open_on_the_left();
    frame.left_bottom.open = Some(Tool::Logs);
    std::fs::write(&file, serde_json::to_string(&frame).unwrap()).unwrap();
    let (app, _) = app_at(&file);
    let mut harness = harness(app);
    harness.run_steps(4);

    let state = harness.state();
    let rect = |pane| state.pane_rect(pane).unwrap();
    let (logs, side, detail) = (rect(Pane::Logs), rect(Pane::Sidebar), rect(Pane::Detail));
    assert!(logs.left() <= side.left() + 1.0);
    assert!(logs.right() >= detail.right() - 1.0);
    assert!(logs.top() >= side.bottom() - 1.0);
}

#[allow(clippy::disallowed_methods)]
fn cargo_says(root: &Path, args: &[&str]) -> Vec<u8> {
    let cargo = std::env::var_os("CARGO").unwrap_or_else(|| "cargo".into());
    let output = std::process::Command::new(cargo)
        .args(args)
        .current_dir(root)
        .output()
        .expect("run cargo");
    assert!(output.status.success(), "cargo {args:?} failed");
    output.stdout
}

#[test]
fn no_release_build_has_puffin() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let metadata: Value = serde_json::from_slice(&cargo_says(
        &root,
        &["metadata", "--format-version", "1", "--no-deps"],
    ))
    .expect("cargo metadata is JSON");
    let package = |name: &str| {
        metadata["packages"]
            .as_array()
            .unwrap()
            .iter()
            .find(|found| found["name"] == name)
            .unwrap_or_else(|| panic!("the workspace has no package {name}"))
            .clone()
    };
    let window = package("prw-window");
    let puffin = window["dependencies"]
        .as_array()
        .unwrap()
        .iter()
        .find(|dep| dep["name"] == "puffin")
        .expect("the window holds puffin");
    assert_eq!(
        puffin["optional"], true,
        "puffin is an optional dependency of the window's dev feature"
    );
    assert_eq!(
        package("prw-app")["features"]["dev"],
        serde_json::json!(["plus", "prw-window/dev", "prw-backend/dev", "dep:prw-dev"]),
        "prw-app forwards its dev feature to plus, the window, backend and prw-dev"
    );
    assert_eq!(
        package("prw-backend")["features"]["dev"],
        serde_json::json!(["plus", "prw-updates/dev"]),
        "prw-backend forwards its dev feature to plus and updates"
    );

    let release = cargo_says(
        &root,
        &[
            "tree",
            "--workspace",
            "-e",
            "no-dev",
            "--locked",
            "--prefix",
            "none",
        ],
    );
    let release = String::from_utf8(release).expect("cargo tree is text");
    let found: Vec<&str> = release
        .lines()
        .filter(|line| line.starts_with("puffin"))
        .collect();
    assert!(
        found.is_empty(),
        "the crates a release builds hold puffin: {found:?}"
    );

    for script in [
        "bin/build-app.sh",
        "bin/release.sh",
        ".github/workflows/release-dmg.yml",
    ] {
        let text = std::fs::read_to_string(root.join(script)).expect("a build script");
        if script == "bin/build-app.sh" {
            assert!(
                text.lines().any(|line| line.trim() == "DEV=0"),
                "{script} does not default DEV=0"
            );
        }
        let mut in_dev_branch = false;
        for line in text.lines() {
            let trimmed = line.trim();
            if script == "bin/build-app.sh" && trimmed == "if [ $DEV = 1 ]; then" {
                in_dev_branch = true;
                continue;
            }
            let flag = line.contains("--features") || line.contains(" -F");
            let dev_only = in_dev_branch && trimmed == "feature_flags=(--features dev)";
            in_dev_branch = false;
            assert!(
                !line.contains("all-features") && (!flag || !line.contains("dev") || dev_only),
                "{script} turns the dev feature on: {line}"
            );
        }
    }
}

fn click_at(harness: &mut Harness<'static, App>, pos: eframe::egui::Pos2) {
    harness.hover_at(pos);
    harness.step();
    for pressed in [true, false] {
        harness.event(eframe::egui::Event::PointerButton {
            pos,
            button: eframe::egui::PointerButton::Primary,
            pressed,
            modifiers: Modifiers::NONE,
        });
        harness.step();
    }
    settle(harness);
}

#[cfg(feature = "plus")]
#[test]
fn settings_gear_opens_a_modal_in_the_main_window() {
    let (app, _) = app_at(&fresh("settings-modal.json"));
    let mut harness = harness(app);
    harness.run();

    harness.get_by_label("Settings").click();
    settle(&mut harness);
    assert!(
        harness
            .query_by_role_and_label(Role::Window, "Settings")
            .is_none(),
        "Settings opens inside the main window, not a standalone window"
    );
    harness
        .get_by_label("Appearance, checking interval, working hours, notifications, and updates.");
    assert!(harness.state().on_screen(Pane::Settings));
    assert!(harness.state().on_screen(Pane::List));
    assert!(harness.state().pane_rect(Pane::List).is_some());
    let viewports: Vec<_> = harness.output().viewport_output.keys().copied().collect();
    assert_eq!(viewports, [ViewportId::ROOT]);
}

#[test]
fn welcome_and_usage_open_as_the_modal() {
    let (app, _) = app_at(&fresh("welcome-usage-modal.json"));
    let mut harness = harness(app);
    harness.run();

    harness.state_mut().menu_action(MenuAction::Welcome);
    settle(&mut harness);
    assert!(harness
        .query_by_role_and_label(Role::Window, "Welcome")
        .is_none());
    assert!(harness.state().on_screen(Pane::Welcome));
    assert_eq!(
        harness
            .output()
            .viewport_output
            .keys()
            .copied()
            .collect::<Vec<_>>(),
        [ViewportId::ROOT]
    );

    harness
        .state_mut()
        .menu_action(MenuAction::Show(Pane::Usage));
    settle(&mut harness);
    assert!(harness
        .query_by_role_and_label(Role::Window, "Usage")
        .is_none());
    assert!(harness.state().on_screen(Pane::Usage));
    assert!(!harness.state().on_screen(Pane::Welcome));
    assert_eq!(
        harness
            .output()
            .viewport_output
            .keys()
            .copied()
            .collect::<Vec<_>>(),
        [ViewportId::ROOT]
    );
}

#[test]
fn esc_closes_each_modal() {
    let (app, _) = app_at(&fresh("esc-modal.json"));
    let mut harness = harness(app);
    harness.run();

    for pane in [Pane::Settings, Pane::Welcome, Pane::Usage] {
        harness.state_mut().focus_pane(pane);
        settle(&mut harness);
        assert!(harness.state().on_screen(pane), "{pane:?} opened");
        harness.key_press(Key::Escape);
        settle(&mut harness);
        assert!(
            !harness.state().on_screen(pane),
            "Esc closes the {pane:?} modal"
        );
    }
}

#[test]
fn a_click_on_the_fade_closes_the_modal_and_one_inside_does_not() {
    let (app, _) = app_at(&fresh("fade-modal.json"));
    let mut harness = harness(app);
    harness.run();

    harness.state_mut().focus_pane(Pane::Settings);
    settle(&mut harness);
    let inside = harness.state().pane_rect(Pane::Settings).unwrap().center();
    click_at(&mut harness, inside);
    assert!(
        harness.state().on_screen(Pane::Settings),
        "a click inside keeps the modal open"
    );

    click_at(&mut harness, eframe::egui::pos2(5.0, 5.0));
    assert!(
        !harness.state().on_screen(Pane::Settings),
        "a click on the fade closes the modal"
    );
}

#[cfg(feature = "plus")]
#[test]
fn cmd_w_closes_the_modal_and_keeps_the_main_window() {
    let (app, _) = app_at(&fresh("cmd-w-modal.json"));
    let mut harness = harness(app);
    harness.run();

    harness.state_mut().focus_pane(Pane::Settings);
    settle(&mut harness);
    harness.key_press_modifiers(Modifiers::COMMAND, Key::W);
    settle(&mut harness);
    assert!(!harness.state().on_screen(Pane::Settings));
    assert!(!harness.state().is_hidden());
    assert!(!harness.output().viewport_output[&ViewportId::ROOT]
        .commands
        .contains(&ViewportCommand::Visible(false)));
    assert!(harness.state().on_screen(Pane::List));
}

#[test]
fn the_modal_has_its_fixed_size_and_does_not_move() {
    let (app, _) = app_at(&fresh("size-modal.json"));
    let mut harness = harness(app);
    harness.run();
    harness.state_mut().focus_pane(Pane::Settings);
    settle(&mut harness);

    let before = harness.state().pane_rect(Pane::Settings).unwrap();
    assert_eq!(before.size(), theme::SETTINGS_MODAL);

    let start = eframe::egui::pos2(before.center().x, before.top() + 4.0);
    harness.hover_at(start);
    harness.event(eframe::egui::Event::PointerButton {
        pos: start,
        button: eframe::egui::PointerButton::Primary,
        pressed: true,
        modifiers: Modifiers::NONE,
    });
    harness.step();
    let moved = start + eframe::egui::vec2(80.0, 60.0);
    harness.hover_at(moved);
    harness.step();
    harness.event(eframe::egui::Event::PointerButton {
        pos: moved,
        button: eframe::egui::PointerButton::Primary,
        pressed: false,
        modifiers: Modifiers::NONE,
    });
    settle(&mut harness);
    assert_eq!(harness.state().pane_rect(Pane::Settings), Some(before));

    let (mut small_app, _) = app_at(&fresh("small-modal.json"));
    small_app.focus_pane(Pane::Settings);
    let mut small =
        prw_ui::kit_harness::builder(&prw_ui::theme::SPRING_NIGHT, crate::common::setup)
            .with_size(eframe::egui::vec2(700.0, 500.0))
            .build_eframe(|_cc| small_app);
    settle(&mut small);
    let rect = small.state().pane_rect(Pane::Settings).unwrap();
    let margin = theme::MODAL_EDGE + theme::MODAL_EDGE;
    assert_eq!(
        rect.size(),
        eframe::egui::vec2(700.0 - margin, 500.0 - margin)
    );
}

#[cfg(feature = "plus")]
#[test]
fn top_bar_drops_view_and_help_and_native_menu_carries_their_entries() {
    struct FakeItem {
        calls: Rc<RefCell<usize>>,
    }
    impl Item for FakeItem {
        fn set_icon(&self, _rgba: Vec<u8>, _side: u32, _template: bool) {}
        fn set_title(&self, _title: &str) {}
        fn set_tooltip(&self, _tip: &str) {}
        fn set_menu(&self, _entries: &[Entry]) {}
        fn set_app_menu(&self, _menu: &AppMenu) {
            *self.calls.borrow_mut() += 1;
        }
    }
    struct FakeBar {
        calls: Rc<RefCell<usize>>,
        sender: Rc<RefCell<Option<mpsc::SyncSender<MenuAction>>>>,
    }
    impl Bar for FakeBar {
        fn item(&self, _autosave_name: &str, listen: Listen) -> Option<Box<dyn Item>> {
            *self.sender.borrow_mut() = Some(listen.menu_actions);
            Some(Box::new(FakeItem {
                calls: Rc::clone(&self.calls),
            }))
        }
    }

    let (app, _) = app_at(&fresh("no-view-help.json"));
    let mut harness = harness(app);
    harness.run();
    assert!(harness.query_by_label("View").is_none());
    assert!(harness.query_by_label("Help").is_none());

    let mut frame = FrameLayout::default();
    let signed_out = AppMenu::build(&frame, false, true);
    assert!(!signed_out.view_panes.iter().any(|item| matches!(
        item.action,
        MenuAction::Show(Pane::Tickets | Pane::Welcome | Pane::Draft)
    )));
    let logs = signed_out
        .view_panes
        .iter()
        .find(|item| item.action == MenuAction::Show(Pane::Logs))
        .unwrap();
    assert!(logs.enabled);
    frame.focus_pane(Pane::Logs);
    frame.focus_pane(Pane::Settings);
    frame.focus_pane(Pane::Usage);
    let opened = AppMenu::build(&frame, false, true);
    let logs_open = opened
        .view_panes
        .iter()
        .find(|item| item.action == MenuAction::Show(Pane::Logs))
        .unwrap();
    assert!(!logs_open.enabled);
    let settings = opened
        .view_panes
        .iter()
        .find(|item| item.action == MenuAction::Show(Pane::Settings))
        .unwrap();
    let usage = opened
        .view_panes
        .iter()
        .find(|item| item.action == MenuAction::Show(Pane::Usage))
        .unwrap();
    assert!(settings.enabled);
    assert!(usage.enabled);

    let signed_in = AppMenu::build(&frame, true, true);
    let tickets = signed_in
        .view_panes
        .iter()
        .find(|item| item.action == MenuAction::Show(Pane::Tickets))
        .unwrap();
    assert!(tickets.enabled);
    frame.focus_pane(Pane::Tickets);
    let tickets_open = AppMenu::build(&frame, true, true)
        .view_panes
        .into_iter()
        .find(|item| item.action == MenuAction::Show(Pane::Tickets))
        .unwrap();
    assert!(!tickets_open.enabled);

    let mut actions = vec![
        MenuAction::Settings,
        MenuAction::ResetLayout,
        MenuAction::Welcome,
    ];
    for pane in Pane::ALL {
        actions.push(MenuAction::Show(*pane));
    }
    for action in actions {
        assert_eq!(MenuAction::from_id(action.id()), Some(action));
        assert_eq!(Choice::named(action.id()), None);
    }
    for choice in [
        Choice::OpenWindow,
        Choice::CheckNow,
        Choice::PowerOn,
        Choice::Settings,
        Choice::Update,
        Choice::ToggleLogin,
        Choice::Uninstall,
        Choice::Quit,
    ] {
        assert_eq!(MenuAction::from_id(choice.name()), None);
    }

    let calls = Rc::new(RefCell::new(0));
    let sender = Rc::new(RefCell::new(None));
    let mut tray = Tray::new(Box::new(FakeBar {
        calls: Rc::clone(&calls),
        sender: Rc::clone(&sender),
    }));
    tray.show(
        &Context::default(),
        prw_window::tray::TrayShown {
            look: prw_window::menuicon::IconLook::default(),
            ink: prw_window::menuicon::Ink::Dark,
            count: 0,
            tip: String::new(),
        },
    );
    let menu_a = AppMenu::build(&FrameLayout::default(), false, true);
    tray.set_app_menu(menu_a.clone());
    tray.set_app_menu(menu_a);
    assert_eq!(*calls.borrow(), 1);
    tray.set_app_menu(AppMenu::build(&frame, true, true));
    assert_eq!(*calls.borrow(), 2);

    let tx = sender.borrow().clone().unwrap();
    tx.send(MenuAction::Settings).unwrap();
    tx.send(MenuAction::ResetLayout).unwrap();
    tx.send(MenuAction::Welcome).unwrap();
    assert_eq!(
        tray.menu_actions(),
        vec![
            MenuAction::Settings,
            MenuAction::ResetLayout,
            MenuAction::Welcome,
        ]
    );
}

fn viewport_info<'a>(harness: &'a mut Harness<'static, App>) -> &'a mut eframe::egui::ViewportInfo {
    harness
        .input_mut()
        .viewports
        .entry(ViewportId::ROOT)
        .or_default()
}

#[test]
fn closing_the_main_window_closes_the_modal() {
    let (mut app, _) = app_at(&fresh("close-main.json"));
    app.focus_pane(Pane::Settings);
    app.focus_pane(Pane::Usage);
    let mut harness = harness(app);
    settle(&mut harness);
    assert!(!harness.state().on_screen(Pane::Settings));
    assert!(harness.state().on_screen(Pane::Usage));

    viewport_info(&mut harness)
        .events
        .push(ViewportEvent::Close);
    settle(&mut harness);
    assert!(harness.state().is_hidden());
    assert!(!harness.state().on_screen(Pane::Settings));
    assert!(!harness.state().on_screen(Pane::Usage));
}

#[test]
fn the_find_key_finds_in_the_main_panes_after_the_settings_modal_closed() {
    let (app, _) = app_at(&fresh("focus-back.json"));
    let mut harness = harness(app);
    harness.run();
    harness.state_mut().focus_pane(Pane::Settings);
    settle(&mut harness);
    harness.state_mut().act(Act::Find);
    assert_eq!(
        harness.state().state.search.as_ref().map(|s| s.scope),
        Some(Scope::Settings),
        "Settings is open: Find looks through settings"
    );
    harness.state_mut().state.search = None;

    harness.key_press(Key::Escape);
    settle(&mut harness);
    assert!(!harness.state().on_screen(Pane::Settings));
    harness.state_mut().act(Act::Find);
    assert_eq!(
        harness.state().state.search.as_ref().map(|s| s.scope),
        Some(Scope::All),
        "the main window has the keyboard again"
    );
}

#[test]
fn reset_layout_closes_the_modal_and_gives_the_keyboard_to_the_main_window() {
    let (app, _) = app_at(&fresh("reset-windows.json"));
    let mut harness = harness(app);
    harness.run();
    harness.state_mut().focus_pane(Pane::Settings);
    harness.state_mut().focus_pane(Pane::Usage);
    settle(&mut harness);
    assert!(harness.state().on_screen(Pane::Usage));

    harness.state_mut().reset_layout();
    settle(&mut harness);
    assert!(!harness.state().on_screen(Pane::Settings));
    assert!(!harness.state().on_screen(Pane::Usage));
    harness.state_mut().act(Act::Find);
    assert_eq!(
        harness.state().state.search.as_ref().map(|s| s.scope),
        Some(Scope::All)
    );
}

#[test]
fn a_main_pane_asked_while_a_modal_is_open_closes_the_modal() {
    let (app, _) = app_at(&fresh("close-modal-on-pane.json"));
    let mut harness = harness(app);
    harness.run();

    harness.state_mut().focus_pane(Pane::Settings);
    settle(&mut harness);
    assert!(harness.state().on_screen(Pane::Settings));

    harness.state_mut().focus_pane(Pane::Sessions);
    settle(&mut harness);
    assert!(!harness.state().on_screen(Pane::Settings));
    assert!(harness.state().on_screen(Pane::Sessions));
}

#[test]
fn closing_an_unopened_modal_keeps_add_repo_open() {
    let (mut app, _) = app_at(&fresh("keep-add-repo.json"));
    app.state.add_repo = Some(prw_window::addrepo::AddRepo::new());
    app.close_pane(Pane::Welcome);
    assert!(app.state.add_repo.is_some());
}

#[cfg(feature = "plus")]
#[test]
fn the_view_menu_lists_the_current_view_and_the_open_panels_as_ways_back_while_the_main_window_is_out_of_sight(
) {
    let mut frame = FrameLayout::default();
    frame.focus_pane(Pane::Logs);
    let enabled = |menu: &AppMenu, pane: Pane| {
        menu.view_panes
            .iter()
            .find(|item| item.action == MenuAction::Show(pane))
            .unwrap()
            .enabled
    };
    let shown = AppMenu::build(&frame, false, true);
    assert!(!enabled(&shown, Pane::List));
    assert!(!enabled(&shown, Pane::Logs));
    let away = AppMenu::build(&frame, false, false);
    assert!(enabled(&away, Pane::List));
    assert!(enabled(&away, Pane::Logs));
}

#[test]
fn a_moved_tool_sits_once_in_its_new_slot_at_the_place_given() {
    let mut frame = FrameLayout::default();
    let mut expected = frame.right_top.tools.clone();
    expected.insert(1, Tool::Sessions);
    frame.move_tool(Tool::Sessions, Slot::RightTop, 1);
    assert_eq!(frame.right_top.tools, expected);
    assert_eq!(
        frame.left_bottom.tools,
        [
            Tool::Logs,
            Tool::Activity,
            Tool::Errors,
            Tool::Recent,
            Tool::Terminal
        ]
    );
    let once = frame.clone();
    frame.move_tool(Tool::Sessions, Slot::RightTop, 1);
    assert_eq!(frame, once);
}

#[test]
fn an_open_tool_moves_open_and_a_closed_one_stays_closed() {
    let mut frame = FrameLayout::default();
    frame.open_tool(Tool::Detail);
    frame.move_tool(Tool::Detail, Slot::RightBottom, 0);
    assert_eq!(frame.right_bottom.open, Some(Tool::Detail));
    assert_eq!(frame.right_top.open, None);
    frame.move_tool(Tool::Logs, Slot::RightTop, 0);
    assert_eq!(frame.right_top.open, None);
}

#[test]
fn a_moved_tool_button_is_kept_across_relaunch() {
    let file = fresh("moved-tool.json");
    let (app, _) = app_at(&file);
    let mut harness = harness(app);
    harness
        .state_mut()
        .frame
        .move_tool(Tool::Logs, Slot::RightBottom, 0);
    settle(&mut harness);
    assert_eq!(on_file(&file).slot_of(Tool::Logs), Some(Slot::RightBottom));
    let (again, _) = app_at(&file);
    assert_eq!(again.frame.slot_of(Tool::Logs), Some(Slot::RightBottom));
}

#[cfg(feature = "plus")]
#[test]
fn a_view_switch_after_a_move_still_opens_that_views_own_panel() {
    let mut frame = FrameLayout::default();
    frame.open_tool(Tool::Detail);
    frame.move_tool(Tool::ReviewQueue, Slot::RightBottom, 0);
    frame.set_view(MainView::Reviews);
    assert_eq!(frame.right_top.open, None);
    assert_eq!(frame.right_bottom.open, Some(Tool::ReviewQueue));
    frame.set_view(MainView::MyPrs);
    assert_eq!(frame.right_top.open, Some(Tool::Detail));
    assert_eq!(frame.right_bottom.open, None);
}

#[test]
fn a_side_tint_stops_above_an_open_bottom_panel_and_a_lone_bottom_one_fills_the_width() {
    use eframe::egui::{pos2, Rect};
    let area = Rect::from_min_max(pos2(0.0, 0.0), pos2(1000.0, 600.0));
    let sizes = PanelSizes::default();
    let bottom_open = |slot: Slot| matches!(slot, Slot::LeftBottom | Slot::LeftTop);
    let side = sizes.zone(Slot::LeftTop, area, bottom_open);
    let bottom = sizes.zone(Slot::LeftBottom, area, bottom_open);
    assert!(side.bottom() <= bottom.top());
    assert_eq!(bottom.right(), area.right());
    assert_eq!(bottom.left(), area.left());

    let only_side = sizes.zone(Slot::RightTop, area, |slot| slot == Slot::RightTop);
    assert_eq!(only_side.bottom(), area.bottom());

    let both = |slot: Slot| matches!(slot, Slot::LeftBottom | Slot::RightBottom);
    let left = sizes.zone(Slot::LeftBottom, area, both);
    let right = sizes.zone(Slot::RightBottom, area, both);
    assert_eq!(left.right(), right.left());
    assert!(left.width() < area.width());
}

#[test]
fn a_view_switch_leaves_a_panel_that_holds_another_tool_alone() {
    let mut frame = FrameLayout::default();
    frame.set_view(MainView::Reviews);
    frame.move_tool(Tool::ReviewQueue, Slot::RightBottom, 0);
    frame.open_tool(Tool::Chat);
    frame.set_view(MainView::MyPrs);
    assert_eq!(frame.right_top.open, Some(Tool::Chat));

    let mut frame = FrameLayout::default();
    frame.move_tool(Tool::ReviewQueue, Slot::LeftBottom, 0);
    frame.open_tool(Tool::Logs);
    frame.set_view(MainView::Reviews);
    assert_eq!(frame.left_bottom.open, Some(Tool::Logs));
}

#[test]
fn a_side_tint_is_as_wide_as_the_side_panel_opens() {
    use eframe::egui::{pos2, Rect};
    let area = Rect::from_min_max(pos2(0.0, 0.0), pos2(1190.0, 600.0));
    let wide = PanelSizes {
        left: 700.0,
        right: 5.0,
        ..PanelSizes::default()
    };
    let shown = |_: Slot| false;
    assert_eq!(wide.zone(Slot::LeftTop, area, shown).width(), 1190.0 * 0.45);
    assert_eq!(
        wide.zone(Slot::RightTop, area, shown).width(),
        theme::SIDE_MIN
    );

    let wide_right = PanelSizes {
        left: 300.0,
        right: 1100.0,
        ..PanelSizes::default()
    };
    assert_eq!(
        wide_right.zone(Slot::RightTop, area, shown).width(),
        1190.0 - theme::CENTER_MIN
    );
    assert_eq!(
        wide_right
            .zone(Slot::RightTop, area, |slot| slot == Slot::LeftTop)
            .width(),
        1190.0 - 300.0 - theme::CENTER_MIN
    );
}

#[test]
fn right_sidebar_can_expand_past_45_percent_when_left_is_closed() {
    use eframe::egui::{pos2, Rect};
    let area = Rect::from_min_max(pos2(0.0, 0.0), pos2(1000.0, 600.0));
    let wide = PanelSizes {
        right: 750.0,
        ..PanelSizes::default()
    };
    let right = wide.zone(Slot::RightTop, area, |slot| slot == Slot::RightTop);
    assert_eq!(right.width(), 1000.0 - theme::CENTER_MIN);
    assert!(right.width() > area.width() * 0.45);
}

#[test]
fn status_bar_cli_source_sits_left_of_version_without_builds_label() {
    let asked = Arc::new(AtomicUsize::new(0));
    let mut prw = Counting::with_bars(asked);
    if let Some(panel) = prw.panel.as_mut() {
        panel.cli_source = prw_window::panel::PanelCliSource {
            label: "Claude Code + Antigravity".into(),
            hover: vec![
                "Review: Antigravity, gemini-4-neon".into(),
                "Fix: Claude Code, default model".into(),
            ],
        };
    }
    let app = App::new(fresh("status-bar-cli.json"), Box::new(prw));
    let mut harness = harness(app);
    harness.run_steps(4);

    let version = harness.get_by_role_and_label(Role::Button, "What's new");
    let source = harness.get_by_label("Claude Code + Antigravity");
    assert!(source.rect().right() <= version.rect().left());
    assert!(harness.query_by_label_contains("Builds:").is_none());
}

#[test]
fn status_bar_cli_standard_pictures() {
    let Some(folder) = std::env::var_os("PRW_PICTURES") else {
        return;
    };
    let phase = std::env::var("PRW_PICTURES_PHASE").unwrap_or_else(|_| "after".into());
    let folder = PathBuf::from(folder);
    std::fs::create_dir_all(&folder).unwrap();

    let shot = |name: &str, dark: bool, label: &str| {
        let asked = Arc::new(AtomicUsize::new(0));
        let mut prw = Counting::with_bars(asked);
        if let Some(panel) = prw.panel.as_mut() {
            panel.cli_source = prw_window::panel::PanelCliSource {
                label: label.into(),
                hover: vec![
                    "Review: Antigravity, gemini-4-neon".into(),
                    "Fix: Claude Code, default model".into(),
                ],
            };
        }
        let app = App::new(fresh(&format!("{name}.json")), Box::new(prw));
        let mut h = harness(app);
        let look = prw_window::appearance::Appearance {
            mode: if dark {
                prw_ui::themes::Mode::Dark
            } else {
                prw_ui::themes::Mode::Light
            },
            ..prw_window::appearance::Appearance::default()
        };
        h.state_mut().keep_look(look.clone());
        prw_ui::theme::install(&h.ctx, look.shown(None).palette);
        h.run_steps(4);
        let full = h.render().expect("render status bar");
        let strip = full.height().min(96);
        image::imageops::crop_imm(&full, 0, full.height() - strip, full.width(), strip)
            .to_image()
            .save(folder.join(format!("{name}.png")))
            .unwrap();
    };

    for (tone, dark) in [("dark", true), ("light", false)] {
        shot(
            &format!("status-bar-standard-{phase}-{tone}"),
            dark,
            "Claude Code",
        );
    }
    if phase == "after" {
        shot(
            "status-bar-standard-rule-after-dark",
            true,
            "Claude Code + Antigravity",
        );
    }
}

#[cfg(feature = "plus")]
#[test]
fn pr_reviews_swaps_detail_and_the_queue() {
    use crate::common::watching::{reviews_world, window, Watching};
    let (prw, _) = Watching::new();
    let mut harness = window("frame-reviews-swap.json", prw);
    let shown = |harness: &Harness<'static, App>| {
        [Pane::Queue, Pane::Detail, Pane::Sidebar].map(|pane| harness.state().on_screen(pane))
    };
    harness.state_mut().focus_pane(Pane::Detail);
    harness.state_mut().focus_pane(Pane::Reviews);
    harness.run_steps(4);
    assert_eq!(
        shown(&harness),
        [true, false, false],
        "the queue opens first"
    );

    let detail = format!(
        "Open Detail for {}",
        reviews_world().band.bands[0].rows[0].key
    );
    harness.get_by_label(&detail).click();
    harness.run_steps(4);
    assert_eq!(
        shown(&harness),
        [false, true, false],
        "opening Detail brings Detail"
    );

    harness.state_mut().focus_pane(Pane::Queue);
    harness.run_steps(4);
    assert_eq!(shown(&harness), [true, false, false]);

    harness.state_mut().focus_pane(Pane::Sidebar);
    harness.run_steps(4);
    assert_eq!(
        shown(&harness),
        [false, false, true],
        "Repos takes the place"
    );
    harness.get_by_label(&detail).click();
    harness.run_steps(4);
    assert_eq!(shown(&harness), [false, true, false]);
}

fn bar_text_rects(
    shapes: &[eframe::egui::epaint::ClippedShape],
    band: eframe::egui::Rect,
) -> Vec<(String, eframe::egui::Rect)> {
    fn walk(
        shape: &eframe::egui::Shape,
        clip: eframe::egui::Rect,
        band: eframe::egui::Rect,
        out: &mut Vec<(String, eframe::egui::Rect)>,
    ) {
        match shape {
            eframe::egui::Shape::Text(text) => {
                if text.galley.text().trim().is_empty() {
                    return;
                }
                let vis = text.visual_bounding_rect().intersect(clip);
                if vis.is_positive()
                    && vis.width() > 0.5
                    && vis.height() > 0.5
                    && vis.center().y >= band.top()
                    && vis.center().y <= band.bottom()
                {
                    out.push((text.galley.text().to_owned(), vis));
                }
            }
            eframe::egui::Shape::Vec(items) => {
                for one in items {
                    walk(one, clip, band, out);
                }
            }
            _ => {}
        }
    }
    let mut out = Vec::new();
    for clipped in shapes {
        walk(&clipped.shape, clipped.clip_rect, band, &mut out);
    }
    out
}

fn assert_bar_clear(
    harness: &Harness<'static, App>,
    label: &str,
    band: eframe::egui::Rect,
    width: f32,
) {
    let boxes = bar_text_rects(&harness.output().shapes, band);
    assert!(!boxes.is_empty(), "{label} at {width}: no text painted");
    for (text, rect) in &boxes {
        assert!(
            rect.left() >= -1.0 && rect.right() <= width + 1.0,
            "{label} at {width}: '{text}' {rect:?} overflows [0, {width}]"
        );
    }
    for (i, (a_text, a_rect)) in boxes.iter().enumerate() {
        for (b_text, b_rect) in &boxes[i + 1..] {
            let cut = a_rect.intersect(*b_rect);
            assert!(
                !(cut.width() > 1.0 && cut.height() > 1.0),
                "{label} at {width}: '{a_text}' {a_rect:?} overlaps '{b_text}' {b_rect:?}"
            );
        }
    }
}

#[test]
fn rail_labels_auto_fold_under_1100_without_changing_saved_flags() {
    use eframe::egui::vec2;
    let asked = Arc::new(AtomicUsize::new(0));
    let prw = Counting::with_bars(asked);
    let mut narrow =
        prw_ui::kit_harness::builder(&prw_ui::theme::SPRING_NIGHT, crate::common::setup)
            .with_size(vec2(1099.0, 700.0))
            .build_eframe(move |_cc| {
                let mut app = App::new(fresh("rail-auto-fold-narrow.json"), Box::new(prw));
                app.frame.right_labels = true;
                app
            });
    narrow.run_steps(4);

    assert!(narrow.state().frame.left_labels);
    assert!(narrow.state().frame.right_labels);
    assert_eq!(
        narrow
            .query_all_by_role_and_label(Role::Button, "Hide labels")
            .count(),
        0,
        "labels fold visually under 1100 px"
    );
    assert_eq!(
        narrow
            .query_all_by_role_and_label(Role::Button, "Show labels")
            .count(),
        2,
        "both rails show folded Show labels button under 1100 px"
    );

    let asked = Arc::new(AtomicUsize::new(0));
    let prw = Counting::with_bars(asked);
    let mut wide = prw_ui::kit_harness::builder(&prw_ui::theme::SPRING_NIGHT, crate::common::setup)
        .with_size(vec2(1100.0, 700.0))
        .build_eframe(move |_cc| {
            let mut app = App::new(fresh("rail-auto-fold-wide.json"), Box::new(prw));
            app.frame.right_labels = true;
            app
        });
    wide.run_steps(4);
    assert_eq!(
        wide.query_all_by_role_and_label(Role::Button, "Hide labels")
            .count(),
        2,
        "labels restore automatically at 1100 px"
    );
}

#[test]
fn center_keeps_320_px_floor_and_clamps_side_title_need() {
    use eframe::egui::vec2;
    let asked = Arc::new(AtomicUsize::new(0));
    let prw = Counting::with_bars(asked);
    let mut h = prw_ui::kit_harness::builder(&prw_ui::theme::SPRING_NIGHT, crate::common::setup)
        .with_size(vec2(620.0, 700.0))
        .build_eframe(move |_cc| {
            let mut app = App::new(fresh("center-floor.json"), Box::new(prw));
            app.frame.open_tool(Tool::Detail);
            app.frame.sizes.right = 500.0;
            app
        });
    h.run_steps(4);

    let center = h
        .state()
        .pane_rect(h.state().frame.middle_pane())
        .expect("center pane drawn");
    assert!(
        center.width() >= 319.0,
        "center width {} must stay at least 320 px",
        center.width()
    );
    assert_eq!(h.state().frame.sizes.right, 500.0);
}

#[test]
fn narrow_window_hides_older_side_dock_and_keeps_saved_sizes() {
    use eframe::egui::vec2;
    let asked = Arc::new(AtomicUsize::new(0));
    let prw = Counting::with_bars(asked);
    let mut h = prw_ui::kit_harness::builder(&prw_ui::theme::SPRING_NIGHT, crate::common::setup)
        .with_size(vec2(700.0, 700.0))
        .build_eframe(move |_cc| {
            let mut app = App::new(fresh("exclusive-sides.json"), Box::new(prw));
            app.frame.sizes.left = 260.0;
            app.frame.sizes.right = 380.0;
            app.frame.move_tool(Tool::Repos, Slot::LeftTop, 0);
            app.frame.open_tool(Tool::Detail);
            app.frame.open_tool(Tool::Repos);
            app
        });
    h.run_steps(4);

    assert!(h.state().pane_rect(Pane::Sidebar).is_some());
    assert!(h.state().pane_rect(Pane::Detail).is_none());
    assert_eq!(h.state().frame.open_in(Slot::RightTop), Some(Tool::Detail));
    assert_eq!(h.state().frame.sizes.left, 260.0);
    assert_eq!(h.state().frame.sizes.right, 380.0);
    let center = h
        .state()
        .pane_rect(h.state().frame.middle_pane())
        .expect("center pane drawn");
    assert!(
        center.width() >= 319.0,
        "center width {} must stay at least 320 px",
        center.width()
    );

    h.state_mut().frame.open_tool(Tool::Detail);
    h.run_steps(4);
    assert!(h.state().pane_rect(Pane::Detail).is_some());
    assert!(h.state().pane_rect(Pane::Sidebar).is_none());
    assert_eq!(h.state().frame.open_in(Slot::LeftTop), Some(Tool::Repos));
    assert_eq!(h.state().frame.sizes.left, 260.0);
    assert_eq!(h.state().frame.sizes.right, 380.0);
}

#[test]
fn a_rail_press_on_a_side_panel_the_narrow_window_hides_shows_it() {
    use eframe::egui::vec2;
    let asked = Arc::new(AtomicUsize::new(0));
    let prw = Counting::with_bars(asked);
    let mut h = prw_ui::kit_harness::builder(&prw_ui::theme::SPRING_NIGHT, crate::common::setup)
        .with_size(vec2(700.0, 700.0))
        .build_eframe(move |_cc| {
            let mut app = App::new(fresh("hidden-side-press.json"), Box::new(prw));
            app.frame.move_tool(Tool::Repos, Slot::LeftTop, 0);
            app.frame.open_tool(Tool::Detail);
            app.frame.open_tool(Tool::Repos);
            app
        });
    h.run_steps(4);
    assert!(
        h.state().pane_rect(Pane::Detail).is_none(),
        "the narrow window hides Detail"
    );

    h.get_all_by_role_and_label(Role::Button, "Detail")
        .next()
        .expect("Detail's rail button")
        .click();
    h.run_steps(4);

    assert!(
        h.state().pane_rect(Pane::Detail).is_some(),
        "one press on Detail's rail button shows Detail; open on the right: {:?}",
        h.state().frame.open_in(Slot::RightTop)
    );
}

#[test]
fn top_bar_and_status_bar_have_no_text_overlap_at_800_and_600() {
    use eframe::egui::{pos2, vec2, Rect};
    for width in [800.0_f32, 600.0] {
        let height = 700.0_f32;
        let asked = Arc::new(AtomicUsize::new(0));
        let mut prw = Counting::with_bars(asked);
        if let Some(panel) = prw.panel.as_mut() {
            panel.cli_source = prw_window::panel::PanelCliSource {
                label: "Claude Code + Antigravity".into(),
                hover: vec![],
            };
        }
        let mut h = prw_ui::kit_harness::builder(&prw_ui::theme::SPRING_NIGHT, crate::common::setup)
            .with_size(vec2(width, height))
            .build_eframe(move |_cc| {
                let mut app = App::new(fresh(&format!("bars-clear-{width}.json")), Box::new(prw));
                app.said.failed(
                    prw_window::said::Press::Check,
                    "Merge refused: the branch is behind main by 14 commits and needs a manual rebase before pushing".into(),
                );
                app
            });
        h.run_steps(4);

        let top_band = Rect::from_min_max(pos2(0.0, 0.0), pos2(width, theme::BAR + 2.0));
        let bottom_band =
            Rect::from_min_max(pos2(0.0, height - theme::STATUS - 2.0), pos2(width, height));
        assert_bar_clear(&h, "top_bar", top_band, width);
        assert_bar_clear(&h, "status_bar", bottom_band, width);

        let asked = Arc::new(AtomicUsize::new(0));
        let prw = Counting::plain(asked);
        let mut lost = prw_ui::kit_harness::builder(&prw_ui::theme::SPRING_NIGHT, crate::common::setup)
            .with_size(vec2(width, height))
            .build_eframe(move |_cc| {
                let mut app = App::new(fresh(&format!("bars-lost-{width}.json")), Box::new(prw));
                app.state.panel.lost = Some(
                    "GitHub API request failed with HTTP 502 Bad Gateway after 3 retries while fetching pull request review threads".into(),
                );
                app
            });
        lost.run_steps(4);
        assert_bar_clear(&lost, "top_bar (lost)", top_band, width);
    }
}

#[test]
fn top_bar_shows_status_count_at_520_without_overlap() {
    use eframe::egui::{pos2, vec2, Rect};
    let width = if cfg!(target_os = "macos") {
        520.0_f32
    } else {
        560.0_f32
    };
    let height = 700.0_f32;
    #[cfg(feature = "dev")]
    let modes = [false, true];
    #[cfg(not(feature = "dev"))]
    let modes = [false];
    for dev_on in modes {
        let asked = Arc::new(AtomicUsize::new(0));
        let prw = Counting::with_bars(asked);
        let mut h =
            prw_ui::kit_harness::builder(&prw_ui::theme::SPRING_NIGHT, crate::common::setup)
                .with_size(vec2(width, height))
                .build_eframe(move |_cc| {
                    let mut app = App::new(
                        fresh(&format!("bars-status-520-{dev_on}.json")),
                        Box::new(prw),
                    );
                    #[cfg(feature = "dev")]
                    app.frame.set_dev_tools(dev_on);
                    app.state
                        .errors
                        .set_answer(Some(prw_window::errors::ErrorsAnswer {
                            summary: prw_window::errors::Summary {
                                open: 3,
                                worst: Some("error".into()),
                            },
                            errors: Vec::new(),
                        }));
                    app
                });
        h.run_steps(4);
        h.get_by_role_and_label(Role::Button, "Status 3");
        let top_band = Rect::from_min_max(pos2(0.0, 0.0), pos2(width, theme::BAR + 2.0));
        assert_bar_clear(&h, "top_bar (520)", top_band, width);
    }
}

#[test]
fn fresh_default_starts_calm_while_saved_layout_is_kept() {
    let default_frame = FrameLayout::default();
    assert_eq!(default_frame.right_top.open, None);
    assert!(!default_frame.right_labels);

    let fresh_file = fresh("calm-fresh.json");
    let (fresh_app, _) = app_at(&fresh_file);
    assert!(!fresh_app.on_screen(Pane::Detail));
    assert!(!fresh_app.frame.right_labels);

    let kept_file = fresh("calm-kept.json");
    let mut saved = FrameLayout::default();
    saved.right_top.open = Some(Tool::Detail);
    saved.right_labels = true;
    std::fs::write(&kept_file, serde_json::to_string(&saved).unwrap()).unwrap();
    let (kept_app, _) = app_at(&kept_file);
    assert!(kept_app.on_screen(Pane::Detail));
    assert!(kept_app.frame.right_labels);

    let legacy_file = fresh("calm-legacy.json");
    let legacy = serde_json::json!({
        "version": FrameLayout::VERSION,
        "view": "MyPrs",
        "left_labels": true,
        "left_top": {"tools": ["Repos"], "open": null},
        "right_top": {"tools": ["Detail", "ReviewQueue", "Chat"], "open": "Detail"},
        "left_bottom": {"tools": ["Sessions", "Logs", "Activity", "Errors", "Recent"], "open": null},
        "right_bottom": {"tools": [], "open": null}
    });
    std::fs::write(&legacy_file, legacy.to_string()).unwrap();
    let (legacy_app, _) = app_at(&legacy_file);
    assert!(legacy_app.on_screen(Pane::Detail));
    assert!(legacy_app.frame.right_labels);
}
