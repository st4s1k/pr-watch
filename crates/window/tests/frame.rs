// The window's frame: its kept layout, its key table, Check now and the keys that switch tabs. Drawn headless by
// egui_kittest; nothing opens a window.
use eframe::egui::{Key, Modifiers};
use egui_kittest::{
    kittest::{NodeT, Queryable},
    Harness,
};
use egui_tiles::Tree;
use prw_window::accounts::{Access, Accounts};
use prw_window::addrepo::SeenRepo;
use prw_window::app::App;
use prw_window::folds::Folds;
use prw_window::keys::Act;
use prw_window::layout::Layout;
use prw_window::myprs::MyPrs;
use prw_window::pane::Pane;
use prw_window::prw::{CardAction, Prw};
use prw_window::window::Window;
use serde_json::Value;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{mpsc, Arc};

/// A layout file of this test's own, under the target folder, with nothing on it
fn fresh(name: &str) -> PathBuf {
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("frame");
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join(name);
    let _ = std::fs::remove_file(&file);
    file
}

/// The tree as a value: the same layout is the same value, whatever order its tiles are held in
fn value(tree: &Tree<Pane>) -> Value {
    serde_json::to_value(tree).unwrap()
}

/// The tree a layout file holds
fn on_file(file: &Path) -> Tree<Pane> {
    serde_json::from_str(&std::fs::read_to_string(file).unwrap()).expect("the file holds a layout")
}

/// A `prw` that counts the checks it is asked for, and answers each at once
struct Counting(Arc<AtomicUsize>);

impl Prw for Counting {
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

    fn check_now(&self) -> mpsc::Receiver<String> {
        let asked = self.0.fetch_add(1, Ordering::SeqCst) + 1;
        let (send, receive) = mpsc::channel();
        send.send(format!("Check {asked} done")).unwrap();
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

    fn sign_in(&self) -> mpsc::Receiver<Result<String, String>> {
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
    let app = App::new(file.to_path_buf(), Box::new(Counting(asked.clone())));
    (app, asked)
}

fn harness(app: App) -> Harness<'static, App> {
    Harness::builder()
        .with_size(eframe::egui::vec2(1600.0, 900.0))
        .with_context_setup(Window::setup)
        .build_eframe(|_cc| app)
}

/// A few frames: a press is read in one, the answer in the next
fn settle(harness: &mut Harness<'static, App>) {
    for _ in 0..3 {
        harness.step();
    }
}

/// Takes a pane out of the tree, as its tab's × does
fn close(app: &mut App, pane: Pane) {
    let id = app.tree.tiles.find_pane(&pane).unwrap();
    app.tree.remove_recursively(id);
}

fn shown(app: &App, pane: Pane) -> bool {
    app.tree
        .active_tiles()
        .into_iter()
        .any(|id| app.tree.tiles.find_pane(&pane) == Some(id))
}

#[test]
fn a_kept_layout_read_back_gives_the_same_tree() {
    let file = fresh("kept.json");
    let (mut app, _) = app_at(&file);
    close(&mut app, Pane::Logs);
    app.keep_layout();

    let (again, _) = app_at(&file);
    assert_eq!(value(&again.tree), value(&app.tree));
    assert!(again.tree.tiles.find_pane(&Pane::Logs).is_none());
}

#[test]
fn the_folds_are_kept_beside_the_tree_and_read_back() {
    let file = fresh("folds-kept.json");
    let (mut app, _) = app_at(&file);
    close(&mut app, Pane::Logs);
    app.state.folds.keep(&Folds::group("API-5"), false);
    app.state.folds.keep(&Folds::band("Quiet"), true);
    app.keep_layout();

    let (again, _) = app_at(&file);
    assert_eq!(again.state.folds, app.state.folds);
    assert!(!again.state.folds.open(&Folds::group("API-5"), true));
    assert!(again.state.folds.open(&Folds::band("Quiet"), false));
    assert_eq!(
        value(&again.tree),
        value(&app.tree),
        "the tree is as kept too"
    );
    assert!(
        on_file(&file).tiles.find_pane(&Pane::Logs).is_none(),
        "the file still reads as a tree"
    );
}

#[test]
fn a_file_with_only_the_tree_reads_as_no_folds() {
    let file = fresh("tree-only.json");
    std::fs::write(
        &file,
        serde_json::to_string(&Layout::default_tree()).unwrap(),
    )
    .unwrap();
    let (app, _) = app_at(&file);
    assert_eq!(app.state.folds, Folds::default());
    assert_eq!(value(&app.tree), value(&Layout::default_tree()));
}

#[test]
fn the_layout_is_kept_at_each_change_without_a_call_of_the_window() {
    let file = fresh("each-change.json");
    let (app, _) = app_at(&file);
    let mut harness = harness(app);
    harness.run();
    close(harness.state_mut(), Pane::Logs);
    settle(&mut harness);
    assert!(
        on_file(&file).tiles.find_pane(&Pane::Logs).is_none(),
        "the file holds the tree without Logs"
    );
}

fn file_naming(name: &str) -> String {
    serde_json::to_string(&Layout::default_tree())
        .unwrap()
        .replace("\"Logs\"", &format!("\"{name}\""))
}

#[test]
fn a_kept_layout_naming_a_pane_this_build_lacks_opens_without_that_pane() {
    let file = fresh("unknown-pane.json");
    std::fs::write(&file, file_naming("NoSuchPane")).unwrap();
    let (app, _) = app_at(&file);
    let default = Layout::default_tree();
    assert!(app.tree.tiles.find_pane(&Pane::Logs).is_none());
    for pane in [
        Pane::Sidebar,
        Pane::List,
        Pane::Detail,
        Pane::Recent,
        Pane::Sessions,
    ] {
        assert!(app.tree.tiles.find_pane(&pane).is_some(), "{pane:?} stays");
    }
    assert_eq!(
        app.tree
            .tiles
            .iter()
            .filter(|(_, tile)| matches!(tile, egui_tiles::Tile::Pane(_)))
            .count(),
        default
            .tiles
            .iter()
            .filter(|(_, tile)| matches!(tile, egui_tiles::Tile::Pane(_)))
            .count()
            - 1,
        "the rest of the layout is the one kept"
    );
}

#[cfg(not(feature = "dev"))]
#[test]
fn a_release_build_has_no_ui_kit_and_a_layout_naming_it_opens_without_it() {
    assert!(
        Pane::ALL.iter().all(|pane| pane.title() != "UI kit"),
        "the pane list has no UI kit"
    );
    let file = fresh("ui-kit-kept.json");
    std::fs::write(&file, file_naming("UiKit")).unwrap();
    let (app, _) = app_at(&file);
    assert!(
        app.tree.tiles.find_pane(&Pane::Recent).is_some(),
        "the layout kept is read"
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
    assert_eq!(value(&app.tree), value(&Layout::default_tree()));
    assert_eq!(app.state.folds, Folds::default(), "no folds");
    assert_eq!(
        value(&on_file(&file)),
        value(&Layout::default_tree()),
        "the file now holds the default"
    );
}

#[test]
fn a_change_replaces_the_layout_file_and_never_rewrites_it_in_place() {
    // A second hard link to the file keeps what the file held: a rewrite in place would show on it half done, a replaced
    // file leaves it whole, so a window that reads while another writes never reads a torn layout.
    let file = fresh("replace.json");
    let (mut app, _) = app_at(&file);
    let before = std::fs::read_to_string(&file).unwrap();
    let held = file.with_extension("held");
    let _ = std::fs::remove_file(&held);
    std::fs::hard_link(&file, &held).unwrap();

    close(&mut app, Pane::Logs);
    app.keep_layout();

    assert_eq!(
        std::fs::read_to_string(&held).unwrap(),
        before,
        "the old file was left whole"
    );
    assert!(
        on_file(&file).tiles.find_pane(&Pane::Logs).is_none(),
        "the path holds the new tree"
    );
}

#[test]
fn a_kept_layout_leaves_no_file_but_its_own() {
    let file = fresh("alone.json");
    let (mut app, _) = app_at(&file);
    close(&mut app, Pane::Logs);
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
        harness.state().said,
        "Check 1 done",
        "the status bar says the answer"
    );

    harness.key_press_modifiers(Modifiers::COMMAND, Key::R);
    settle(&mut harness);
    assert_eq!(asked.load(Ordering::SeqCst), 2, "the key asks once");
    assert_eq!(harness.state().said, "Check 2 done");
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
    assert_eq!(app.said, "Checking…");
}

#[test]
fn keys_show_the_nth_pane_and_the_next_one() {
    let (app, _) = app_at(&fresh("tabs.json"));
    let mut harness = harness(app);
    harness.run();
    assert!(
        !shown(harness.state(), Pane::Logs),
        "Logs is behind Recent at the start"
    );

    harness.key_press_modifiers(Modifiers::COMMAND, Key::Num5);
    settle(&mut harness);
    assert!(
        shown(harness.state(), Pane::Logs),
        "Cmd/Ctrl+5 shows the fifth pane"
    );

    harness.key_press_modifiers(Modifiers::CTRL, Key::Tab);
    settle(&mut harness);
    assert!(
        shown(harness.state(), Pane::Sessions),
        "Ctrl+Tab shows the next one"
    );
}

#[test]
fn ctrl_tab_steps_from_the_tab_clicked_with_the_mouse() {
    let (app, _) = app_at(&fresh("tab-clicked.json"));
    let mut harness = harness(app);
    harness.run();

    // the tab, not the status bar's Logs item: only a tab says whether it is selected
    harness
        .query_all_by_label("Logs")
        .find(|node| node.accesskit_node().toggled().is_some())
        .expect("a tab named Logs")
        .click();
    settle(&mut harness);
    assert!(shown(harness.state(), Pane::Logs), "the click shows Logs");

    harness.key_press_modifiers(Modifiers::CTRL, Key::Tab);
    settle(&mut harness);
    assert!(
        shown(harness.state(), Pane::Sessions),
        "Ctrl+Tab goes on from the clicked tab, to Sessions"
    );
}

#[test]
fn ctrl_tab_steps_through_the_tabs_of_a_group_and_wraps() {
    let (app, _) = app_at(&fresh("tab-group.json"));
    let mut harness = harness(app);
    harness.run();
    let mut seen = Vec::new();
    for _ in 0..3 {
        harness.key_press_modifiers(Modifiers::CTRL, Key::Tab);
        settle(&mut harness);
        seen.push(
            [Pane::Recent, Pane::Logs, Pane::Sessions]
                .into_iter()
                .find(|pane| shown(harness.state(), *pane)),
        );
    }
    assert_eq!(
        seen,
        [Some(Pane::Logs), Some(Pane::Sessions), Some(Pane::Recent)],
        "each press shows a tab not shown before, round the one group that has tabs"
    );
}

#[test]
fn the_view_menu_brings_a_closed_pane_back_and_resets_the_layout() {
    let (app, _) = app_at(&fresh("view.json"));
    let mut harness = harness(app);
    harness.run();
    close(harness.state_mut(), Pane::Logs);
    harness.run();

    harness.get_by_label("View").click();
    harness.run();
    harness.get_by_label("Show Logs").click();
    harness.run();
    assert!(
        harness.state().tree.tiles.find_pane(&Pane::Logs).is_some(),
        "Show Logs brings it back"
    );

    harness.get_by_label("View").click();
    harness.run();
    harness.get_by_label("Reset layout").click();
    harness.run();
    assert_eq!(
        value(&harness.state().tree),
        value(&Layout::default_tree()),
        "Reset layout gives the default"
    );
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
        package("prw")["features"]["dev"],
        serde_json::json!(["prw-window/dev"]),
        "prw forwards its dev feature to the window"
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
        for line in text.lines() {
            let flag = line.contains("--features") || line.contains(" -F");
            assert!(
                !line.contains("all-features") && !(flag && line.contains("dev")),
                "{script} turns the dev feature on: {line}"
            );
        }
    }
}
