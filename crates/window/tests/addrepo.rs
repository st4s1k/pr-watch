use crate::common::watching::{window, Seen as Recorder, Watching};
use eframe::egui;
use egui_kittest::kittest::NodeT;
use egui_kittest::{kittest::Queryable, Harness};
use prw_window::accounts::{Access, Accounts};
use prw_window::addrepo::{AddRepo, Picked, SeenError, SeenRepo};
use prw_window::app::App;
use prw_window::longlist::LongList;
use prw_window::myprs::{MyPrs, Watched};
use prw_window::pane::Pane;
use prw_window::prw::{CardAction, Prw};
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
    harness.get_by_label("Add reference…").scroll_to_me();
    harness.run_steps(3);
    harness.get_by_label("Add reference…").click();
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

    fn check_now(&self) -> Receiver<Result<String, String>> {
        mpsc::channel().1
    }

    fn my_prs(&self) -> Receiver<Result<MyPrs, String>> {
        mpsc::channel().1
    }

    fn card_action(&self, _action: CardAction) -> Receiver<Result<String, String>> {
        mpsc::channel().1
    }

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

    fn accounts(&self) -> Receiver<Result<Accounts, String>> {
        mpsc::channel().1
    }

    fn set_setting(&self, _key: String, _value: String) -> Receiver<Result<String, String>> {
        mpsc::channel().1
    }

    fn check_access(&self) -> Receiver<Result<Access, String>> {
        mpsc::channel().1
    }

    fn test_jira(
        &self,
        _site: String,
        _email: String,
        _token: String,
    ) -> Receiver<Result<String, String>> {
        mpsc::channel().1
    }

    fn save_jira_login(&self, _email: String, _token: String) -> Receiver<Result<String, String>> {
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

struct World {
    slot: Option<AddRepo>,
    prw: Fake,
    said: Vec<String>,
}

fn dialog<'a>(prw: Fake, filter: &str) -> Harness<'a, World> {
    let mut open = AddRepo::new();
    open.filter = filter.into();
    let world = World {
        slot: Some(open),
        prw,
        said: Vec::new(),
    };
    let mut harness =
        prw_ui::kit_harness::builder(&prw_ui::theme::SPRING_NIGHT, crate::common::setup)
            .with_size(egui::vec2(900.0, 600.0))
            .build_ui_state(
                |ui, world: &mut World| {
                    if let Some(Picked::Watched(words)) =
                        AddRepo::show(ui.ctx(), &mut world.slot, &world.prw)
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
    assert_eq!(
        SeenRepo::parse(body).expect("parses"),
        vec![
            repo("acme/orders-api", false, false),
            repo("acme/ledger", true, true)
        ]
    );
}

#[test]
fn a_seen_answer_that_is_not_ok_gives_its_words() {
    let body = r#"{"ok": false, "message": "gh is not signed in"}"#;
    let err = SeenRepo::parse(body).unwrap_err();
    assert!(matches!(err, SeenError::Refused(_)));
    assert_eq!(err.to_string(), "gh is not signed in");

    let empty = SeenRepo::parse(r#"{"ok": false}"#).unwrap_err();
    assert!(matches!(empty, SeenError::Failed));
    assert_eq!(empty.to_string(), "prw could not read your repos");

    let bad = SeenRepo::parse("not json").unwrap_err();
    assert!(matches!(bad, SeenError::Json(_)));
    assert!(bad
        .to_string()
        .starts_with("could not read the repos answer: "));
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
    let many = (0..200)
        .map(|at| repo(&format!("acme/repo-{at}"), false, false))
        .collect();
    let (prw, _) = Fake::new(vec![Ok(many)], None);
    let harness = dialog(prw, "");
    let tally = LongList::tally(&harness.ctx);
    assert_eq!(tally.rows, 200, "the list holds every repo: {tally:?}");
    assert!(
        0 < tally.drawn && tally.drawn < tally.rows,
        "only the rows in view are drawn: {tally:?}"
    );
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
    let read = MyPrs::parse(body).expect("parses");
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
    let old = MyPrs::parse(r#"{"band": {}}"#).expect("an older prw serve says no repos");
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

    fn check_now(&self) -> Receiver<Result<String, String>> {
        mpsc::channel().1
    }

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

    fn card_action(&self, _action: CardAction) -> Receiver<Result<String, String>> {
        mpsc::channel().1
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

    fn accounts(&self) -> Receiver<Result<Accounts, String>> {
        mpsc::channel().1
    }

    fn set_setting(&self, _key: String, _value: String) -> Receiver<Result<String, String>> {
        mpsc::channel().1
    }

    fn check_access(&self) -> Receiver<Result<Access, String>> {
        mpsc::channel().1
    }

    fn test_jira(
        &self,
        _site: String,
        _email: String,
        _token: String,
    ) -> Receiver<Result<String, String>> {
        mpsc::channel().1
    }

    fn save_jira_login(&self, _email: String, _token: String) -> Receiver<Result<String, String>> {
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
