use eframe::egui::{self, Role};
use egui_kittest::{kittest::Queryable, Harness};
use prw_window::accounts::{Access, Accounts};
use prw_window::addrepo::SeenRepo;
use prw_window::app::App;
use prw_window::appmenu::AppMenu;
use prw_window::menuaction::MenuAction;
use prw_window::myprs::MyPrs;
use prw_window::pane::Pane;
use prw_window::prw::{CardAction, Prw};
use prw_window::settings::Section;
#[cfg(feature = "plus")]
use prw_window::welcome::{Go, MissingRow, MissingRowGo};
use prw_window::welcome::{Shown, Welcome, WelcomeState};
use std::collections::{BTreeMap, VecDeque};
use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc::{self, Receiver};
use std::sync::{Arc, Mutex};

const ALL_MISSING: &str = include_str!("worlds/welcome-all-missing.json");
const JIRA_ONLY: &str = include_str!("worlds/welcome-jira-token.json");

type Answer = Result<Welcome, String>;

fn welcome(body: &str) -> Welcome {
    serde_json::from_str(body).expect("valid welcome world fixture")
}

fn nothing() -> Welcome {
    Welcome::default()
}

fn fresh(name: &str) -> PathBuf {
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("welcome");
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join(name);
    let _ = std::fs::remove_file(&file);
    file
}

struct Lacking {
    answers: Mutex<VecDeque<Answer>>,
    last: Mutex<Answer>,
    reads: Arc<AtomicUsize>,
    token_saves: Arc<Mutex<Vec<(String, String)>>>,
    calls: Arc<Mutex<Vec<String>>>,
}

impl Lacking {
    fn new(answers: Vec<Answer>) -> (Self, Arc<AtomicUsize>) {
        let reads = Arc::new(AtomicUsize::new(0));
        let fake = Lacking {
            answers: Mutex::new(answers.into()),
            last: Mutex::new(Ok(nothing())),
            reads: Arc::clone(&reads),
            token_saves: Arc::new(Mutex::new(Vec::new())),
            calls: Arc::new(Mutex::new(Vec::new())),
        };
        (fake, reads)
    }
}

impl Prw for Lacking {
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

    fn welcome(&self) -> Receiver<Answer> {
        self.reads.fetch_add(1, Ordering::SeqCst);
        self.calls.lock().unwrap().push("welcome".into());
        let mut last = self.last.lock().unwrap();
        if let Some(next) = self.answers.lock().unwrap().pop_front() {
            *last = next;
        }
        let (send, receive) = mpsc::channel();
        let _ = send.send(last.clone());
        receive
    }

    fn my_prs(&self) -> Receiver<Result<MyPrs, String>> {
        let (send, receive) = mpsc::channel();
        let _ = send.send(Ok(MyPrs::default()));
        receive
    }

    fn keys(&self) -> Receiver<Result<BTreeMap<String, String>, String>> {
        mpsc::channel().1
    }

    fn keep_keys(&self, _keys: BTreeMap<String, String>) -> Receiver<Result<String, String>> {
        mpsc::channel().1
    }

    fn check_now(&self) -> Receiver<Result<String, String>> {
        mpsc::channel().1
    }

    fn card_action(&self, _action: CardAction) -> Receiver<Result<String, String>> {
        mpsc::channel().1
    }

    fn seen_repos(&self) -> Receiver<Result<Vec<SeenRepo>, String>> {
        mpsc::channel().1
    }

    fn add_repo(&self, _repo: String) -> Receiver<Result<String, String>> {
        mpsc::channel().1
    }

    fn accounts(&self) -> Receiver<Result<Accounts, String>> {
        let (send, receive) = mpsc::channel();
        let _ = send.send(
            serde_json::from_str(include_str!("worlds/settings.json")).map_err(|e| e.to_string()),
        );
        receive
    }

    fn set_setting(&self, key: String, value: String) -> Receiver<Result<String, String>> {
        self.calls
            .lock()
            .unwrap()
            .push(format!("set:{key}={value}"));
        let (send, receive) = mpsc::channel();
        let _ = send.send(Ok("ok".into()));
        receive
    }

    fn save_github_token(&self, host: String, token: String) -> Receiver<Result<String, String>> {
        self.token_saves.lock().unwrap().push((host, token));
        let (send, receive) = mpsc::channel();
        let _ = send.send(Ok("Signed in as octo on ghe.acme.test".into()));
        receive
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

fn harness_at(layout: PathBuf, prw: Lacking) -> Harness<'static, App> {
    let mut harness =
        prw_ui::kit_harness::builder(&prw_ui::theme::SPRING_NIGHT, crate::common::setup)
            .with_size(egui::vec2(1400.0, 900.0))
            .with_accessibility_check(true)
            .build_eframe(|_cc| App::new(layout, Box::new(prw)));
    harness.run_steps(3);
    harness
}

fn harness(name: &str, answers: Vec<Answer>) -> (Harness<'static, App>, Arc<AtomicUsize>) {
    let (prw, reads) = Lacking::new(answers);
    (harness_at(fresh(name), prw), reads)
}

fn shows_welcome(harness: &Harness<'static, App>) -> bool {
    harness.state().on_screen(Pane::Welcome)
}

#[test]
fn the_worlds_parse_into_their_rows() {
    let keys =
        |world: &Welcome| -> Vec<String> { world.rows.iter().map(|row| row.key.clone()).collect() };
    assert_eq!(
        keys(&welcome(ALL_MISSING)),
        ["git", "gh", "login", "repo", "jira"]
    );
    assert_eq!(keys(&welcome(JIRA_ONLY)), ["jira"]);
    assert_eq!(
        serde_json::from_str::<Welcome>(r#"{"rows": []}"#)
            .unwrap()
            .rows,
        []
    );
}

#[test]
fn something_missing_opens_the_welcome_tab_at_start() {
    let (h, reads) = harness("opens.json", vec![Ok(welcome(ALL_MISSING))]);
    assert!(shows_welcome(&h), "a row is missing: the tab is open");
    assert_eq!(reads.load(Ordering::SeqCst), 1, "one read at start");
    h.get_by_label("Welcome to PR Watch");
    h.get_by_label("No repo is watched");
    h.get_by_role_and_label(Role::Link, "Add repo");
}

#[test]
fn nothing_missing_gives_no_tab() {
    let (h, _) = harness("none.json", vec![Ok(nothing())]);
    assert!(!shows_welcome(&h), "nothing is missing: no tab");
}

#[test]
fn nothing_missing_removes_the_tab_a_kept_layout_holds() {
    let layout = fresh("kept.json");
    let (first, _) = Lacking::new(vec![Ok(welcome(JIRA_ONLY))]);
    let opened = harness_at(layout.clone(), first);
    assert!(shows_welcome(&opened), "the first run opened the tab");
    drop(opened);

    let (second, _) = Lacking::new(vec![Ok(nothing())]);
    let h = harness_at(layout, second);
    assert!(
        !shows_welcome(&h),
        "the kept layout held the tab, and nothing is missing now"
    );
}

#[test]
fn the_tab_closes_once_nothing_is_missing() {
    let (mut h, _) = harness("closes.json", vec![Ok(welcome(JIRA_ONLY)), Ok(nothing())]);
    assert!(shows_welcome(&h), "a row is missing at start");

    h.state_mut().read_my_prs();
    h.run_steps(4);

    assert!(
        !shows_welcome(&h),
        "the next My PRs read finds nothing missing: the tab closes"
    );
}

#[cfg(feature = "plus")]
#[test]
fn a_failed_first_read_is_tried_again_until_an_answer_comes() {
    let (mut h, reads) = harness(
        "first-fails.json",
        vec![
            Err("prw serve is not running".into()),
            Ok(welcome(JIRA_ONLY)),
        ],
    );
    assert!(!shows_welcome(&h), "no answer yet: no tab");

    h.state_mut().read_my_prs();
    h.run_steps(4);

    assert_eq!(
        reads.load(Ordering::SeqCst),
        2,
        "the next My PRs read asks again"
    );
    assert!(
        shows_welcome(&h),
        "the first answer has a row: the tab opens"
    );
    h.get_by_label("Jira: no login saved");
}

#[test]
fn a_first_answer_ends_the_asking_while_the_tab_is_closed() {
    let (mut h, reads) = harness("first-none.json", vec![Ok(nothing())]);
    h.state_mut().read_my_prs();
    h.run_steps(4);
    assert_eq!(
        reads.load(Ordering::SeqCst),
        1,
        "answered at start with nothing missing: the tab is not read again"
    );
}

#[cfg(feature = "plus")]
#[test]
fn the_tab_stays_while_something_is_still_missing() {
    let (mut h, _) = harness(
        "stays.json",
        vec![Ok(welcome(ALL_MISSING)), Ok(welcome(JIRA_ONLY))],
    );
    h.state_mut().read_my_prs();
    h.run_steps(4);
    assert!(shows_welcome(&h));
    h.get_by_label("Jira: no login saved");
    assert!(h.query_by_label("No repo is watched").is_none());
}

#[test]
fn help_welcome_opens_it_again_and_it_stays_with_nothing_missing() {
    let (mut h, reads) = harness("help.json", vec![Ok(nothing())]);
    assert!(!shows_welcome(&h));

    h.state_mut().menu_action(MenuAction::Welcome);
    h.run_steps(4);

    assert!(shows_welcome(&h), "Help › Welcome opens the window");
    assert_eq!(reads.load(Ordering::SeqCst), 2, "and reads it again");
    h.get_by_label("Nothing is missing.");

    h.state_mut().read_my_prs();
    h.run_steps(4);
    assert!(
        shows_welcome(&h),
        "a window opened by hand stays when nothing is missing"
    );
}

#[test]
fn help_welcome_after_a_tab_closed_by_hand_stays_with_nothing_missing() {
    let (mut h, _) = harness(
        "help-after.json",
        vec![Ok(welcome(JIRA_ONLY)), Ok(nothing())],
    );
    assert!(shows_welcome(&h), "a row is missing at start");
    h.state_mut().close_pane(Pane::Welcome);
    h.run_steps(2);

    h.state_mut().menu_action(MenuAction::Welcome);
    h.run_steps(4);

    assert!(
        shows_welcome(&h),
        "the rows went while the window was closed: Help › Welcome still shows it"
    );
    h.get_by_label("Nothing is missing.");
}

#[test]
fn help_welcome_is_not_in_the_view_menu() {
    let (h, _) = harness("view.json", vec![Ok(nothing())]);
    let menu = AppMenu::build(&h.state().frame, false, true);
    assert!(!menu
        .view_panes
        .iter()
        .any(|item| item.action == MenuAction::Show(Pane::Welcome)));
    assert!(menu
        .view_panes
        .iter()
        .any(|item| item.action == MenuAction::Show(Pane::Logs) && item.enabled));
}

#[test]
fn the_welcome_is_read_again_with_each_my_prs_read_only_while_it_shows() {
    let (mut h, reads) = harness(
        "reads.json",
        vec![Ok(welcome(JIRA_ONLY)), Ok(welcome(JIRA_ONLY))],
    );
    assert_eq!(reads.load(Ordering::SeqCst), 1);

    h.state_mut().read_my_prs();
    h.run_steps(4);
    assert_eq!(
        reads.load(Ordering::SeqCst),
        2,
        "a My PRs read while the tab shows reads it again"
    );

    h.state_mut().close_pane(Pane::Welcome);
    h.state_mut().read_my_prs();
    h.run_steps(4);
    assert_eq!(
        reads.load(Ordering::SeqCst),
        2,
        "with the tab closed nothing reads it"
    );
}

#[cfg(feature = "plus")]
#[test]
fn a_failed_read_keeps_the_rows_and_says_why() {
    let (mut h, _) = harness(
        "failed.json",
        vec![
            Ok(welcome(JIRA_ONLY)),
            Err("prw serve is not running".into()),
        ],
    );
    h.state_mut().read_my_prs();
    h.run_steps(4);

    assert!(shows_welcome(&h), "a failed read does not close the tab");
    h.get_by_label("Jira: no login saved");
    h.get_by_label("prw serve is not running");
}

#[test]
fn the_sign_in_button_opens_settings_on_github() {
    let signed_out = r#"{"rows": [
        {"key": "login", "title": "GitHub: not signed in", "say": "Sign in so PR Watch can read your PRs.",
         "button": "Sign in to GitHub", "link": "", "after": ""}
    ]}"#;
    let (mut h, _) = harness("signin.json", vec![Ok(welcome(signed_out))]);
    h.get_by_role_and_label(Role::Link, "Sign in to GitHub")
        .click();
    h.run_steps(4);

    assert!(h.state().on_screen(Pane::Settings));
    assert_eq!(h.state().state.settings.section, Section::Accounts);
}

#[cfg(feature = "plus")]
#[test]
fn welcome_settings_button_leaves_only_settings_open() {
    let (mut h, _) = harness("under.json", vec![Ok(welcome(JIRA_ONLY))]);
    h.get_by_role_and_label(Role::Link, "Open Settings › Jira")
        .click();
    h.run_steps(4);
    assert!(h.state().on_screen(Pane::Settings));
    assert!(!h.state().on_screen(Pane::Welcome));

    h.state_mut().close_pane(Pane::Settings);
    h.run_steps(4);
    assert!(!h.state().on_screen(Pane::Settings));
    assert!(!h.state().on_screen(Pane::Welcome));
}

#[cfg(feature = "plus")]
#[test]
fn the_jira_button_opens_settings_on_jira() {
    let (mut h, _) = harness("jira.json", vec![Ok(welcome(JIRA_ONLY))]);
    h.get_by_role_and_label(Role::Link, "Open Settings › Jira")
        .click();
    h.run_steps(4);

    assert!(h.state().on_screen(Pane::Settings));
    assert_eq!(h.state().state.settings.section, Section::Accounts);
}

#[test]
fn the_repo_button_opens_add_repo() {
    let (mut h, _) = harness("repo.json", vec![Ok(welcome(ALL_MISSING))]);
    assert!(h.state().state.add_repo.is_none());
    h.get_by_role_and_label(Role::Link, "Add repo").click();
    h.run_steps(4);

    assert!(h.state().state.add_repo.is_some(), "Add repo opened");
}

#[test]
fn a_tool_row_opens_its_download_page_and_the_waiting_sign_in_has_no_button() {
    let rows = r#"{"rows": [
        {"key": "gh", "title": "GitHub CLI is not installed", "say": "PR Watch uses the GitHub CLI.",
         "button": "Install GitHub CLI", "link": "https://cli.github.com", "after": ""},
        {"key": "login", "title": "GitHub: not signed in", "say": "Sign in so PR Watch can read your PRs.",
         "button": "", "link": "", "after": "After the GitHub CLI is installed."}
    ]}"#;
    let (mut h, _) = harness("tool.json", vec![Ok(welcome(rows))]);
    h.get_by_label("After the GitHub CLI is installed.");
    assert!(h
        .query_by_role_and_label(Role::Link, "Sign in to GitHub")
        .is_none());

    h.get_by_role_and_label(Role::Link, "Install GitHub CLI")
        .click();
    h.step();
    let opened: Vec<egui::OpenUrl> = h
        .output()
        .platform_output
        .commands
        .iter()
        .filter_map(|command| match command {
            egui::OutputCommand::OpenUrl(url) => Some(url.clone()),
            _ => None,
        })
        .collect();
    assert_eq!(
        opened,
        vec![egui::OpenUrl::new_tab("https://cli.github.com")]
    );
    assert!(h.state().state.add_repo.is_none(), "a link opens no dialog");
}

#[cfg(feature = "plus")]
fn row(key: &str) -> MissingRow {
    MissingRow {
        key: key.into(),
        ..MissingRow::default()
    }
}

#[cfg(feature = "plus")]
#[test]
fn each_row_leads_to_its_place() {
    assert_eq!(row("login").go(), Some(Go::Settings(Section::Accounts)));
    assert_eq!(row("jira").go(), Some(Go::Settings(Section::Accounts)));
    assert_eq!(row("repo").go(), Some(Go::AddRepo));
    assert_eq!(row("git").go(), None, "a download page has no place here");
    assert_eq!(row("gh").go(), None);
}

#[test]
fn the_first_answer_decides_the_tab_and_later_ones_close_it_only_from_some_to_none() {
    let answer = |world: Welcome| -> Shown {
        let (prw, _) = Lacking::new(vec![Ok(world)]);
        let mut state = WelcomeState::new();
        state.read(&prw);
        state.poll()
    };
    assert_eq!(answer(welcome(JIRA_ONLY)), Shown::Open);
    assert_eq!(answer(nothing()), Shown::Close, "even from a kept layout");

    let (prw, _) = Lacking::new(vec![
        Ok(nothing()),
        Ok(nothing()),
        Ok(welcome(JIRA_ONLY)),
        Ok(nothing()),
    ]);
    let mut state = WelcomeState::new();
    let mut shown = Vec::new();
    for _ in 0..4 {
        state.read(&prw);
        shown.push(state.poll());
    }
    assert_eq!(
        shown,
        [Shown::Close, Shown::Keep, Shown::Keep, Shown::Close],
        "none at first, then rows appear and go"
    );
}

#[test]
fn closing_the_window_that_drew_add_repo_drops_it() {
    let (mut h, _) = harness("repo-closed.json", vec![Ok(welcome(ALL_MISSING))]);
    h.get_by_role_and_label(Role::Link, "Add repo").click();
    h.run_steps(4);
    assert!(h.state().state.add_repo.is_some());

    h.state_mut().close_pane(Pane::Welcome);
    h.run_steps(2);
    assert!(
        h.state().state.add_repo.is_none(),
        "it went with its window"
    );
}

#[test]
fn an_add_on_its_way_outlives_the_window_that_drew_it() {
    let (mut h, _) = harness("repo-adding.json", vec![Ok(welcome(ALL_MISSING))]);
    h.get_by_role_and_label(Role::Link, "Add repo").click();
    h.run_steps(4);
    let (prw, _) = Lacking::new(vec![]);
    h.state_mut()
        .state
        .add_repo
        .as_mut()
        .expect("the dialog is open")
        .add("acme/orders".into(), &prw);

    h.state_mut().close_pane(Pane::Welcome);
    assert!(
        h.state().state.add_repo.is_some(),
        "its answer still has a place to land"
    );
}

#[test]
fn reset_layout_closes_the_window_that_drew_add_repo_and_drops_it() {
    let (mut h, _) = harness("repo-reset.json", vec![Ok(welcome(ALL_MISSING))]);
    h.get_by_role_and_label(Role::Link, "Add repo").click();
    h.run_steps(4);
    assert!(h.state().state.add_repo.is_some());

    h.state_mut().reset_layout();
    h.run_steps(2);
    assert!(!h.state().on_screen(Pane::Welcome));
    assert!(h.state().state.add_repo.is_none());
}

#[test]
fn the_welcome_token_row_saves_the_pasted_token_for_its_host() {
    let body = r#"{"rows": [
        {"key": "login", "title": "GitHub: not signed in", "say": "Paste a token so PR Watch can read your PRs.",
         "button": "", "link": "", "after": "",
         "token": "ghe.acme.test", "tokenPage": "https://ghe.acme.test/settings/tokens/new"}
    ]}"#;
    let (prw, _) = Lacking::new(vec![Ok(welcome(body))]);
    let saves = Arc::clone(&prw.token_saves);
    let mut h = harness_at(fresh("welcome-token.json"), prw);
    h.get_by_label("Create a token ↗");

    let token = h.get_by_label("Token");
    token.focus();
    token.type_text("ghp_pasted");
    h.run_steps(2);
    h.get_by_label("Save").click();
    h.run_steps(4);

    assert_eq!(
        *saves.lock().unwrap(),
        vec![("ghe.acme.test".to_string(), "ghp_pasted".to_string())]
    );
}

#[test]
fn the_welcome_token_row_shows_scope_hint_only_with_a_token_page() {
    let hint =
        "The link pre-ticks the scopes PR Watch needs; pick an expiration and generate the token.";

    let with_page = r#"{"rows": [
        {"key": "login", "title": "GitHub: not signed in", "say": "Paste a token so PR Watch can read your PRs.",
         "button": "", "link": "", "after": "",
         "token": "ghe.acme.test", "tokenPage": "https://ghe.acme.test/settings/tokens/new"}
    ]}"#;
    let (h_shown, _) = harness(
        "welcome-token-hint-shown.json",
        vec![Ok(welcome(with_page))],
    );
    h_shown.get_by_label(hint);

    let without_page = r#"{"rows": [
        {"key": "login", "title": "GitHub: not signed in", "say": "Paste a token so PR Watch can read your PRs.",
         "button": "", "link": "", "after": "",
         "token": "ghe.acme.test", "tokenPage": ""}
    ]}"#;
    let (h_hidden, _) = harness(
        "welcome-token-hint-hidden.json",
        vec![Ok(welcome(without_page))],
    );
    assert!(h_hidden.query_by_label(hint).is_none());
}

#[test]
fn picking_a_provider_writes_the_setting_before_rereading_welcome() {
    let body = r#"{"rows": [
        {"key": "provider", "title": "Choose AI provider", "say": "Pick one.",
         "button": "", "link": "", "after": "",
         "choices": [{"value": "claude", "label": "Claude Code"}]}
    ]}"#;
    let (prw, _) = Lacking::new(vec![Ok(welcome(body)), Ok(nothing())]);
    let calls = Arc::clone(&prw.calls);
    let mut h = harness_at(fresh("welcome-provider-order.json"), prw);
    h.get_by_role_and_label(Role::Link, "Claude Code").click();
    h.run_steps(4);

    assert_eq!(
        *calls.lock().unwrap(),
        vec![
            "welcome".to_string(),
            "set:sessions.cli=claude".to_string(),
            "welcome".to_string(),
        ]
    );
}

#[test]
fn welcome_token_step_keeps_stacked_label_and_main_fill_save() {
    fn has_fill(shape: &egui::Shape, at: egui::Rect, colour: egui::Color32) -> bool {
        match shape {
            egui::Shape::Rect(r) => r.fill == colour && r.rect.intersects(at),
            egui::Shape::Vec(list) => list.iter().any(|s| has_fill(s, at, colour)),
            _ => false,
        }
    }
    let body = r#"{"rows": [
        {"key": "login", "title": "GitHub: not signed in", "say": "Paste a token.",
         "button": "", "link": "", "after": "",
         "token": "github.com", "tokenPage": "https://github.com/settings/tokens/new"}
    ]}"#;
    let (h, _) = harness("welcome-token-main.json", vec![Ok(welcome(body))]);
    let label = h.get_by_role_and_label(Role::Label, "Token").rect();
    let field = h.get_by_role_and_label(Role::PasswordInput, "Token").rect();
    assert!(
        field.top() >= label.bottom(),
        "welcome Token field ({field:?}) stays stacked under label ({label:?})"
    );
    let save = h.get_by_role_and_label(Role::Button, "Save").rect();
    let main_fill = prw_ui::theme::tokens(&h.ctx).main_fill;
    assert!(
        h.output()
            .shapes
            .iter()
            .any(|c| has_fill(&c.shape, save, main_fill)),
        "welcome Save must keep main_fill"
    );
}
