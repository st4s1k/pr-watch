use crate::common::watching::{window, Seen as Recorder, Watching};
use eframe::egui;
use egui_kittest::kittest::NodeT;
use egui_kittest::{kittest::Queryable, Harness};
use prw_ui::theme;
use prw_window::addrepo::{AddRepo, Picked, SeenRepo};
use prw_window::app::App;
use prw_window::longlist::LongList;
use prw_window::myprs::{MyPrs, Watched};
use prw_window::pane::Pane;
use prw_window::prw::Prw;
use prw_window::settings::Section;
use prw_window::sidebar::Sidebar;
use prw_window::state::State;
use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex};

type Seen = Result<Vec<SeenRepo>, String>;

fn repo(name: &str, private: bool, watched: bool) -> SeenRepo {
    SeenRepo {
        repo: name.into(),
        private,
        watched,
        folder: String::new(),
    }
}

fn cloned(name: &str, folder: &str) -> SeenRepo {
    SeenRepo {
        folder: folder.into(),
        ..repo(name, false, false)
    }
}

fn picking_a_reference(name: &str) -> (Harness<'static, App>, Arc<Mutex<Recorder>>) {
    let (prw, seen) = Watching::new();
    let prw = prw.seeing(vec![
        cloned("acme/billing", "/Users/me/Workspace/billing"),
        cloned("acme/decisions", "/Users/me/work/decisions/"),
        cloned("acme/ledger", ""),
    ]);
    let mut harness = window(name, prw);
    harness.state_mut().close_pane(Pane::List);
    harness.state_mut().close_pane(Pane::Detail);
    harness.state_mut().state.settings.section = Section::ReposRules;
    harness.state_mut().focus_pane(Pane::Settings);
    harness.run_steps(8);
    harness.get_by_label("Reference repos").scroll_to_me();
    harness.run_steps(3);
    harness.get_by_label("Reference repos").click();
    harness.run_steps(4);
    let picks = harness.get_all_by_label("Pick from GitHub…");
    picks.last().unwrap().scroll_to_me();
    harness.run_steps(3);
    let picks = harness.get_all_by_label("Pick from GitHub…");
    picks.last().unwrap().click();
    harness.run_steps(6);
    harness.get_by_label("Add reference");
    (harness, seen)
}

fn reference_posts(seen: &Arc<Mutex<Recorder>>) -> Vec<serde_json::Value> {
    seen.lock()
        .unwrap()
        .tool_posts
        .iter()
        .map(|(_, body)| body.clone())
        .collect()
}

#[test]
fn a_reference_pick_sends_refs_add_with_its_folder() {
    let (mut harness, seen) = picking_a_reference("reference-pick.json");
    harness.get_by_label("acme/billing").click();
    harness.run_steps(6);
    assert_eq!(
        reference_posts(&seen),
        [serde_json::json!({"do": "refs.add", "folder": "/Users/me/Workspace/billing"})]
    );
    assert!(
        harness.state().state.add_repo.is_none(),
        "the dialog closes"
    );
    assert!(seen.lock().unwrap().added.is_empty(), "nothing is watched");
}

#[test]
fn listed_and_uncloned_repos_cannot_be_picked_as_references() {
    let (mut harness, seen) = picking_a_reference("reference-shut.json");
    harness.get_by_label("listed");
    harness.get_by_label("no clone at ~/Workspace/ledger");
    for name in ["acme/decisions", "acme/ledger"] {
        harness.get_by_label(name).click();
        harness.run_steps(3);
    }
    assert_eq!(reference_posts(&seen), Vec::<serde_json::Value>::new());
    assert!(harness.state().state.add_repo.is_some(), "the dialog stays");
}

fn repos() -> Vec<SeenRepo> {
    vec![
        repo("acme/orders-api", false, false),
        repo("acme/ledger", true, false),
        repo("acme/web", false, true),
    ]
}

struct Fake {
    reads: Mutex<VecDeque<Seen>>,
    asked: Arc<Mutex<usize>>,
    added: Arc<Mutex<Vec<String>>>,
    add_reply: Option<Result<String, String>>,
    held: Mutex<Vec<Sender<Result<String, String>>>>,
}

type Recorded = (Arc<Mutex<usize>>, Arc<Mutex<Vec<String>>>);

impl Fake {
    fn new(reads: Vec<Seen>, add_reply: Option<Result<String, String>>) -> (Self, Recorded) {
        let asked = Arc::new(Mutex::new(0));
        let added = Arc::new(Mutex::new(Vec::new()));
        let fake = Fake {
            reads: Mutex::new(reads.into()),
            asked: Arc::clone(&asked),
            added: Arc::clone(&added),
            add_reply,
            held: Mutex::new(Vec::new()),
        };
        (fake, (asked, added))
    }
}

impl Prw for Fake {
    fn seen_repos(&self) -> Receiver<Seen> {
        *self.asked.lock().unwrap() += 1;
        let (send, receive) = mpsc::channel();
        let next = self.reads.lock().unwrap().pop_front();
        let _ = send.send(next.unwrap_or_else(|| Ok(Vec::new())));
        receive
    }

    fn add_repo(&self, repo: String) -> Receiver<Result<String, String>> {
        self.added.lock().unwrap().push(repo);
        let (send, receive) = mpsc::channel();
        match &self.add_reply {
            Some(reply) => {
                let _ = send.send(reply.clone());
            }
            None => self.held.lock().unwrap().push(send),
        }
        receive
    }
}

struct SlowRead {
    answer: Mutex<Option<Receiver<Seen>>>,
}

impl SlowRead {
    fn new() -> (Self, Sender<Seen>) {
        let (send, receive) = mpsc::channel();
        let prw = SlowRead {
            answer: Mutex::new(Some(receive)),
        };
        (prw, send)
    }
}

impl Prw for SlowRead {
    fn seen_repos(&self) -> Receiver<Seen> {
        self.answer.lock().unwrap().take().expect("one read")
    }
}

struct World {
    slot: Option<AddRepo>,
    prw: Box<dyn Prw>,
    said: Vec<String>,
}

const ROOMY: egui::Vec2 = egui::vec2(900.0, 600.0);

fn dialog<'a>(prw: impl Prw + 'static, filter: &str) -> Harness<'a, World> {
    dialog_in(ROOMY, prw, filter)
}

fn dialog_in<'a>(window: egui::Vec2, prw: impl Prw + 'static, filter: &str) -> Harness<'a, World> {
    let mut open = AddRepo::new();
    open.filter = filter.into();
    let world = World {
        slot: Some(open),
        prw: Box::new(prw),
        said: Vec::new(),
    };
    let mut harness =
        prw_ui::kit_harness::builder(&prw_ui::theme::SPRING_NIGHT, crate::common::setup)
            .with_size(window)
            .build_ui_state(
                |ui, world: &mut World| {
                    if let Some(Picked::Watched(words)) =
                        AddRepo::show(ui.ctx(), &mut world.slot, world.prw.as_ref())
                    {
                        world.said.push(words);
                    }
                },
                world,
            );
    harness.run_steps(4);
    harness
}

#[test]
fn the_seen_answer_parses() {
    let body = r#"{"ok": true, "repos": [
        {"repo": "acme/orders-api", "private": false, "watched": false},
        {"repo": "acme/ledger", "private": true, "watched": true}]}"#;
    let answer: prw_answers::settings::SeenReposAnswer =
        serde_json::from_str(body).expect("parses");
    assert!(answer.ok);
    assert_eq!(
        answer.repos,
        vec![
            repo("acme/orders-api", false, false),
            repo("acme/ledger", true, true)
        ]
    );
}

#[test]
fn a_seen_answer_that_is_not_ok_gives_its_words() {
    let empty: prw_answers::settings::SeenReposAnswer =
        serde_json::from_str(r#"{"ok": false}"#).expect("parses");
    assert!(!empty.ok);
    assert_eq!(empty.repos, Vec::new());
    assert!(serde_json::from_str::<prw_answers::settings::SeenReposAnswer>("not json").is_err());
}

#[test]
fn the_filter_keeps_rows_with_its_words() {
    let mut open = AddRepo::new();
    open.list = repos();
    let names = |open: &AddRepo| -> Vec<String> {
        open.shown().iter().map(|one| one.repo.clone()).collect()
    };
    assert_eq!(names(&open).len(), 3, "no words keep every row");
    open.filter = "ORDERS api".into();
    assert_eq!(
        names(&open),
        ["acme/orders-api"],
        "every word, case ignored"
    );
    open.filter = "nothing like it".into();
    assert_eq!(names(&open), Vec::<String>::new());
}

#[test]
fn the_dialog_reads_the_repos_once_and_lists_them() {
    let (prw, (asked, _)) = Fake::new(vec![Ok(repos())], None);
    let harness = dialog(prw, "");
    harness.get_by_label("Add repo");
    harness.get_by_label("acme/orders-api");
    harness.get_by_label("acme/ledger");
    assert_eq!(
        *asked.lock().unwrap(),
        1,
        "the repos are read once, at open"
    );
}

#[test]
fn the_repo_list_draws_fewer_rows_than_it_holds() {
    let (prw, _) = Fake::new(vec![Ok(numbered(200))], None);
    let harness = dialog(prw, "");
    let tally = LongList::tally(&harness.ctx);
    assert_eq!(tally.rows, 200, "the list holds every repo: {tally:?}");
    assert!(
        0 < tally.drawn && tally.drawn < tally.rows,
        "only the rows in view are drawn: {tally:?}"
    );
}

fn numbered(count: usize) -> Vec<SeenRepo> {
    (0..count)
        .map(|at| repo(&format!("acme/repo-{at}"), false, false))
        .collect()
}

fn list_room(harness: &Harness<'_, World>) -> egui::Rangef {
    let filter = harness.get_by_role(egui::Role::TextInput).rect();
    let cancel = harness.get_by_label("Cancel").rect();
    egui::Rangef::new(filter.bottom(), cancel.top())
}

fn rows_in_view(harness: &Harness<'_, World>) -> usize {
    let room = list_room(harness);
    harness
        .query_all_by_label_contains("acme/repo-")
        .map(|row| row.rect())
        .filter(|row| room.contains(row.top()) && room.contains(row.bottom()))
        .count()
}

fn opened_with_40_repos<'a>() -> Harness<'a, World> {
    let (prw, _) = Fake::new(vec![Ok(numbered(40))], None);
    let harness = dialog(prw, "");
    let high = list_room(&harness).span();
    assert!(
        high >= theme::DIALOG_LIST,
        "the list has its whole height when it opens: {high}"
    );
    harness
}

#[test]
fn the_list_is_whole_again_after_a_filter_with_one_hit() {
    let mut harness = opened_with_40_repos();
    let (rows, room) = (rows_in_view(&harness), list_room(&harness));
    harness
        .get_by_role(egui::Role::TextInput)
        .type_text("repo-39");
    harness.run_steps(4);
    assert_eq!(rows_in_view(&harness), 1);
    harness.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::A);
    harness.run_steps(4);
    harness.key_press(egui::Key::Backspace);
    harness.step();
    assert_eq!(harness.state().slot.as_ref().unwrap().filter, "");
    assert_eq!(list_room(&harness).span(), room.span());
    assert_eq!(rows_in_view(&harness), rows);
}

#[test]
fn repos_that_come_after_the_dialog_get_the_whole_list() {
    let ready = opened_with_40_repos();
    let (prw, answer) = SlowRead::new();
    let mut harness = dialog(prw, "");
    harness.get_by_label("Reading your repos…");
    answer.send(Ok(numbered(40))).unwrap();
    harness.step();
    assert_eq!(list_room(&harness).span(), list_room(&ready).span());
    assert_eq!(rows_in_view(&harness), rows_in_view(&ready));
    assert_eq!(
        harness.get_by_label("Add repo").rect(),
        ready.get_by_label("Add repo").rect(),
        "the dialog stands in the middle at once"
    );
}

#[test]
fn a_list_of_two_repos_stays_two_rows_high() {
    let (prw, _) = Fake::new(vec![Ok(numbered(2))], None);
    let harness = dialog(prw, "");
    assert_eq!(rows_in_view(&harness), 2);
    let high = list_room(&harness).span();
    assert!(high < 4.0 * theme::ROW, "two rows and the gaps: {high}");
}

#[test]
fn the_dialog_stays_in_a_small_window_with_every_part_in_reach() {
    for height in [500.0, 320.0] {
        let window = egui::vec2(800.0, height);
        let (prw, _) = Fake::new(
            vec![Ok(numbered(40))],
            Some(Err("config.json is locked".into())),
        );
        let mut harness = dialog_in(window, prw, "");
        harness.get_by_label("acme/repo-0").click();
        harness.run_steps(4);
        harness.get_by_label("config.json is locked");
        let title = harness.get_by_label("Add repo").rect();
        let cancel = harness.get_by_label("Cancel").rect();
        let edge = theme::MODAL_EDGE + f32::from(theme::DIALOG_PAD) - 1.0;
        assert!(
            title.top() >= edge && cancel.bottom() <= height - edge,
            "the dialog keeps the edge of an {height} px window: {title:?} to {cancel:?}"
        );
        assert!(rows_in_view(&harness) >= 1);
    }
}

#[test]
fn typing_in_the_filter_narrows_the_list() {
    let (prw, _) = Fake::new(vec![Ok(repos())], None);
    let mut harness = dialog(prw, "");
    harness
        .get_by_role(egui::accesskit::Role::TextInput)
        .type_text("ledg");
    harness.run_steps(3);
    harness.get_by_label("acme/ledger");
    assert!(harness.query_by_label("acme/orders-api").is_none());
    assert_eq!(harness.state().slot.as_ref().unwrap().filter, "ledg");
}

#[test]
fn a_pick_asks_prw_to_add_it_once() {
    let (prw, (_, added)) = Fake::new(vec![Ok(repos())], None);
    let mut harness = dialog(prw, "");
    harness.get_by_label("acme/orders-api").click();
    harness.run_steps(3);
    harness.get_by_label("Adding acme/orders-api…");
    harness.get_by_label("acme/ledger").click();
    harness.get_by_label("acme/orders-api").click();
    harness.run_steps(3);
    assert_eq!(
        *added.lock().unwrap(),
        ["acme/orders-api"],
        "the list is greyed while the add is on its way"
    );
}

#[test]
fn a_watched_repo_cannot_be_picked() {
    let (prw, (_, added)) = Fake::new(vec![Ok(repos())], None);
    let mut harness = dialog(prw, "");
    harness.get_by_label("acme/web").click();
    harness.run_steps(3);
    assert!(added.lock().unwrap().is_empty());
    assert!(harness.state().slot.is_some(), "the dialog stays");
}

#[test]
fn a_failed_add_keeps_the_dialog_and_says_why() {
    let (prw, (_, added)) = Fake::new(vec![Ok(repos())], Some(Err("config.json is locked".into())));
    let mut harness = dialog(prw, "");
    harness.get_by_label("acme/ledger").click();
    harness.run_steps(4);
    harness.get_by_label("config.json is locked");
    assert!(harness.state().slot.is_some(), "the dialog stays open");
    assert_eq!(harness.state().said, Vec::<String>::new());
    harness.get_by_label("acme/ledger").click();
    harness.run_steps(4);
    assert_eq!(
        *added.lock().unwrap(),
        ["acme/ledger", "acme/ledger"],
        "a second try is sent"
    );
}

#[test]
fn an_add_that_worked_closes_the_dialog_and_gives_prws_words() {
    let (prw, _) = Fake::new(vec![Ok(repos())], Some(Ok("acme/ledger added".into())));
    let mut harness = dialog(prw, "");
    harness.get_by_label("acme/ledger").click();
    harness.run_steps(4);
    assert!(harness.state().slot.is_none(), "the dialog closes");
    assert_eq!(harness.state().said, ["acme/ledger added"]);
}

#[test]
fn a_failed_read_says_why_and_retry_reads_again() {
    let (prw, (asked, _)) = Fake::new(vec![Err("gh is not signed in".into()), Ok(repos())], None);
    let mut harness = dialog(prw, "");
    harness.get_by_label("gh is not signed in");
    assert_eq!(*asked.lock().unwrap(), 1);
    harness.get_by_label("Retry").click();
    harness.run_steps(4);
    harness.get_by_label("acme/ledger");
    assert_eq!(*asked.lock().unwrap(), 2, "Retry reads once more");
}

#[test]
fn cancel_closes_the_dialog_and_adds_nothing() {
    let (prw, (_, added)) = Fake::new(vec![Ok(repos())], None);
    let mut harness = dialog(prw, "");
    harness.get_by_label("Cancel").click();
    harness.run_steps(3);
    assert!(harness.state().slot.is_none());
    assert!(added.lock().unwrap().is_empty());
}

#[test]
fn cancel_waits_while_an_add_is_on_its_way() {
    let (prw, (_, added)) = Fake::new(vec![Ok(repos())], None);
    let mut harness = dialog(prw, "");
    harness.get_by_label("acme/ledger").click();
    harness.run_steps(3);
    harness.get_by_label("Adding acme/ledger…");
    harness.get_by_label("Cancel").click();
    harness.run_steps(3);
    assert!(
        harness.state().slot.is_some(),
        "Cancel does not drop the answer of an add on its way"
    );
    assert_eq!(*added.lock().unwrap(), ["acme/ledger"]);
}

#[test]
fn no_repo_found_says_so_and_does_not_blame_the_filter() {
    let (prw, _) = Fake::new(vec![Ok(Vec::new())], None);
    let harness = dialog(prw, "");
    harness.get_by_label("No repo found on your GitHub account.");
    assert!(harness.query_by_label("No repo has these words.").is_none());
}

#[test]
fn a_filter_that_matches_no_repo_says_no_repo_has_its_words() {
    let (prw, _) = Fake::new(vec![Ok(repos())], None);
    let harness = dialog(prw, "nothing like it");
    harness.get_by_label("No repo has these words.");
}

#[test]
fn the_plus_on_the_repos_line_opens_add_repo() {
    let mut harness =
        prw_ui::kit_harness::builder(&prw_ui::theme::SPRING_NIGHT, crate::common::setup)
            .with_size(egui::vec2(300.0, 400.0))
            .build_ui_state(
                |ui, state: &mut State| {
                    Sidebar { state }.ui(ui);
                },
                State::new(),
            );
    harness.run();
    assert!(harness.state().add_repo.is_none());
    harness
        .get_by_role_and_label(egui::Role::Button, "Add repo")
        .click();
    harness.run();
    assert!(harness.state().add_repo.is_some());
}

fn watched(name: &str, waiting: bool, error: &str) -> Watched {
    Watched {
        name: name.into(),
        repo: format!("acme/{name}"),
        auto_review: true,
        waiting,
        error: error.into(),
        ..Watched::default()
    }
}

#[test]
fn the_watched_answer_parses() {
    let body = r#"{"band": {}, "watched": [
        {"name": "orders", "repo": "acme/orders", "autoReview": false, "waiting": true, "error": ""}]}"#;
    let read = serde_json::from_str::<MyPrs>(body).expect("parses");
    assert_eq!(
        read.watched,
        [Watched {
            name: "orders".into(),
            repo: "acme/orders".into(),
            auto_review: false,
            waiting: true,
            error: String::new(),
            ..Watched::default()
        }]
    );
    let old =
        serde_json::from_str::<MyPrs>(r#"{"band": {}}"#).expect("an older prw serve says no repos");
    assert_eq!(old.watched, []);
}

#[test]
fn the_sidebar_lists_the_repos_prw_watches() {
    let mut state = State::new();
    state.my_prs = Some(MyPrs {
        watched: vec![
            watched("orders", false, ""),
            watched("ledger", true, ""),
            watched("web", false, "dial tcp: no such host"),
        ],
        ..Default::default()
    });
    let mut harness =
        prw_ui::kit_harness::builder(&prw_ui::theme::SPRING_NIGHT, crate::common::setup)
            .with_size(egui::vec2(300.0, 400.0))
            .build_ui_state(
                |ui, state: &mut State| {
                    Sidebar { state }.ui(ui);
                },
                state,
            );
    harness.run();
    harness.get_by_label("All repos");
    for name in ["orders", "ledger", "web"] {
        harness.get_by_label(name);
    }
    assert!(
        harness.query_by_label("api").is_none(),
        "no sample repo is drawn"
    );
}

#[test]
fn a_repo_switch_says_why_it_is_off_while_the_master_is_off() {
    const WHY: &str = "Auto review is off for every repo";
    for master in [false, true] {
        let mut state = State::new();
        state.my_prs = Some(MyPrs {
            watched: vec![watched("orders", false, "")],
            auto_review: master,
            ..Default::default()
        });
        let mut harness =
            prw_ui::kit_harness::builder(&prw_ui::theme::SPRING_NIGHT, crate::common::setup)
                .with_size(egui::vec2(300.0, 400.0))
                .build_ui_state(
                    |ui, state: &mut State| {
                        Sidebar { state }.ui(ui);
                    },
                    state,
                );
        harness.run();
        let switch = harness.get_by_label("Auto review, orders");
        assert_eq!(switch.accesskit_node().is_disabled(), !master);
        switch.hover();
        harness.run_steps(8);
        assert_eq!(harness.query_by_label(WHY).is_some(), !master, "{master}");
    }
}

#[test]
fn the_sidebar_lists_no_repo_before_the_first_read() {
    let mut harness =
        prw_ui::kit_harness::builder(&prw_ui::theme::SPRING_NIGHT, crate::common::setup)
            .with_size(egui::vec2(300.0, 400.0))
            .build_ui_state(
                |ui, state: &mut State| {
                    Sidebar { state }.ui(ui);
                },
                State::new(),
            );
    harness.run();
    harness.get_by_label("All repos");
    assert!(harness.query_by_label("api").is_none());
    assert!(harness.query_by_label("web").is_none());
}

struct Whole {
    added: Arc<AtomicBool>,
}

impl Prw for Whole {
    fn my_prs(&self) -> Receiver<Result<MyPrs, String>> {
        let mut read = MyPrs {
            watched: vec![watched("orders", false, "")],
            ..Default::default()
        };
        if self.added.load(Ordering::SeqCst) {
            read.watched.push(watched("ledger", true, ""));
        }
        let (send, receive) = mpsc::channel();
        let _ = send.send(Ok(read));
        receive
    }

    fn seen_repos(&self) -> Receiver<Seen> {
        let (send, receive) = mpsc::channel();
        let _ = send.send(Ok(repos()));
        receive
    }

    fn add_repo(&self, _repo: String) -> Receiver<Result<String, String>> {
        self.added.store(true, Ordering::SeqCst);
        let (send, receive) = mpsc::channel();
        let _ = send.send(Ok("acme/ledger added".into()));
        receive
    }
}

#[test]
fn an_added_repo_shows_in_the_sidebar_at_once() {
    let layout = std::path::PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("addrepo-sidebar.json");
    let _ = std::fs::remove_file(&layout);
    let prw = Whole {
        added: Arc::new(AtomicBool::new(false)),
    };
    let mut harness =
        prw_ui::kit_harness::builder(&prw_ui::theme::SPRING_NIGHT, crate::common::setup)
            .with_size(egui::vec2(1600.0, 900.0))
            .build_eframe(|_cc| App::new(layout, Box::new(prw)));
    harness.run_steps(4);
    harness
        .get_by_role_and_label(egui::Role::Button, "Repos")
        .click();
    harness.run_steps(4);
    harness.get_by_label("orders");
    assert!(harness.query_by_label("ledger").is_none());
    harness
        .get_by_role_and_label(egui::Role::Button, "Add repo")
        .click();
    harness.run_steps(4);
    harness.get_by_label("acme/ledger").click();
    harness.run_steps(6);
    harness.get_by_label("ledger");
    harness.get_by_label("orders");
}

fn sidebar_over(watched: Vec<Watched>) -> Harness<'static, State> {
    let mut state = State::new();
    state.my_prs = Some(MyPrs {
        watched,
        ..Default::default()
    });
    let mut harness =
        prw_ui::kit_harness::builder(&prw_ui::theme::SPRING_NIGHT, crate::common::setup)
            .with_size(egui::vec2(300.0, 400.0))
            .build_ui_state(
                |ui, state: &mut State| {
                    Sidebar { state }.ui(ui);
                },
                state,
            );
    harness.run();
    harness
}

#[test]
fn the_sidebars_rows_do_not_overlap() {
    let harness = sidebar_over(
        ["api", "web", "orders"]
            .map(|name| watched(name, false, ""))
            .into(),
    );
    let rows = ["All repos", "api", "web", "orders"].map(|name| harness.get_by_label(name).rect());
    for pair in rows.windows(2) {
        assert!(
            pair[0].bottom() <= pair[1].top(),
            "{:?} overlaps {:?}",
            pair[0],
            pair[1]
        );
    }
}

#[test]
fn the_sidebars_head_lines_up_with_its_rows() {
    let harness = sidebar_over(vec![watched("api", false, "")]);
    let all = harness.get_by_label("Auto review, all repos").rect();
    let one = harness.get_by_label("Auto review, api").rect();
    assert_eq!(all.right(), one.right());
    let add = harness.get_by_label("Add repo").rect();
    let dot = harness.get_by_label("Main CI, api").rect();
    assert_eq!(add.center().x, dot.center().x);
}

#[test]
fn a_sidebar_with_no_repo_says_how_to_add_one() {
    let words = "No repos yet. Press + to add one.";
    sidebar_over(Vec::new()).get_by_label(words);
    let one = sidebar_over(vec![watched("api", false, "")]);
    assert!(one.query_by_label(words).is_none());
}
