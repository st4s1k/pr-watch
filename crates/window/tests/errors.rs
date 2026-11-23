// The Errors tab in the new window: Health on top, every error below it, as `prw` keeps them (`GET /api/errors`,
// `GET /api/health`). The types are tested alone (the world's rows, the filter and what Acknowledge sends, what Check
// again says), then the window over a `prw` that records what it was asked: the status bar opens the tab, a
// press goes out once, and the badges say the open count. Drawn headless by egui_kittest; nothing opens a window.
use eframe::egui::{self, OutputCommand};
use egui_kittest::{
    kittest::{NodeT, Queryable},
    Harness,
};
use prw_core::action::Button;
use prw_core::clock;
use prw_window::accounts::{Access, Accounts};
use prw_window::addrepo::SeenRepo;
use prw_window::app::App;
use prw_window::errors::{
    Acknowledge, ErrorRow, ErrorsAnswer, ErrorsAsk, ErrorsState, Filter, Reveal, Severity,
};
use prw_window::health::{Check, Health, HealthState, Moved, Said};
use prw_window::logs::LogName;
use prw_window::myprs::MyPrs;
use prw_window::pane::Pane;
use prw_window::prw::{CardAction, Prw};
use prw_window::state::SidebarView;
use prw_window::welcome::Welcome;
use prw_window::window::Window;
use std::collections::{BTreeMap, VecDeque};
use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver};
use std::sync::{Arc, Mutex};

const WORLD: &str = include_str!("worlds/errors.json");

type Errors = Result<ErrorsAnswer, String>;
type Checks = Result<Health, String>;

fn world() -> ErrorsAnswer {
    ErrorsAnswer::parse(WORLD).expect("valid errors world fixture")
}

fn check(id: &str, level: &str) -> Check {
    Check {
        id: id.into(),
        level: level.into(),
        name: format!("Name {id}"),
        text: "ok".into(),
        fix: if level == "green" {
            String::new()
        } else {
            format!("Fix {id}")
        },
    }
}

/// What a quiet read of `/api/health` gives: the checks, and no word of what changed.
fn health(checks: Vec<Check>) -> Health {
    Health {
        at: "2026-11-23T14:41:00Z".into(),
        when: "14:41".into(),
        checks,
        changed: None,
    }
}

/// What a new run gives (Check again): the checks, and the ones `prw` says moved, by id.
fn health_after(checks: Vec<Check>, moved: &[&str]) -> Health {
    Health {
        changed: Some(moved.iter().map(|id| moved_check(id)).collect()),
        ..health(checks)
    }
}

fn moved_check(id: &str) -> Moved {
    Moved {
        id: id.into(),
        name: format!("Name {id}"),
    }
}

/// What the window asked of its `prw`, kept for a test to read.
#[derive(Default)]
struct Log {
    error_reads: usize,
    health_reads: Vec<bool>,
    acknowledged: Vec<Acknowledge>,
    revealed: Vec<Reveal>,
    /// While true a press is not answered: its answer waits here, with its words, until a test sends it.
    hold: bool,
    held: Vec<(mpsc::Sender<Result<String, String>>, String)>,
}

impl Log {
    /// The answer to a press: at once, or held while `hold` is set.
    fn answer(&mut self, words: &str) -> Receiver<Result<String, String>> {
        let (send, receive) = mpsc::channel();
        if self.hold {
            self.held.push((send, words.into()));
        } else {
            let _ = send.send(Ok(words.into()));
        }
        receive
    }

    /// Answers every press that was held.
    fn release(&mut self) {
        for (send, words) in self.held.drain(..) {
            let _ = send.send(Ok(words));
        }
    }
}

/// A `prw` that answers each read of the errors with the one it holds, each read of Health with the next answer it was
/// given (the last again when they run out), and every press with a few words. My PRs answers empty at once; the rest never
/// answers.
struct Recorder {
    errors: Mutex<Errors>,
    health: Mutex<VecDeque<Checks>>,
    last_health: Mutex<Checks>,
    log: Arc<Mutex<Log>>,
}

impl Recorder {
    fn new(errors: Errors, health: Vec<Checks>) -> (Self, Arc<Mutex<Log>>) {
        let log = Arc::new(Mutex::new(Log::default()));
        let fake = Recorder {
            errors: Mutex::new(errors),
            health: Mutex::new(health.into()),
            last_health: Mutex::new(Ok(self::health(vec![check("gh", "green")]))),
            log: log.clone(),
        };
        (fake, log)
    }

    fn answered<T>(answer: T) -> Receiver<T> {
        let (send, receive) = mpsc::channel();
        let _ = send.send(answer);
        receive
    }
}

impl Prw for Recorder {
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

    fn errors(&self) -> Receiver<Errors> {
        self.log.lock().unwrap().error_reads += 1;
        Self::answered(self.errors.lock().unwrap().clone())
    }

    fn health(&self, fresh: bool) -> Receiver<Checks> {
        self.log.lock().unwrap().health_reads.push(fresh);
        let mut last = self.last_health.lock().unwrap();
        if let Some(next) = self.health.lock().unwrap().pop_front() {
            *last = next;
        }
        Self::answered(last.clone())
    }

    fn acknowledge_errors(&self, which: Acknowledge) -> Receiver<Result<String, String>> {
        let mut log = self.log.lock().unwrap();
        log.acknowledged.push(which);
        log.answer("Acknowledged 1 error")
    }

    fn reveal(&self, reveal: Reveal) -> Receiver<Result<String, String>> {
        let mut log = self.log.lock().unwrap();
        log.revealed.push(reveal);
        log.answer("Shown in Finder")
    }

    fn my_prs(&self) -> Receiver<Result<MyPrs, String>> {
        Self::answered(Ok(MyPrs::default()))
    }

    fn tickets(
        &self,
        _read: prw_window::tickets::TicketsRead,
    ) -> Receiver<Result<prw_window::tickets::Tickets, String>> {
        mpsc::channel().1
    }

    fn check_now(&self) -> Receiver<String> {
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
        mpsc::channel().1
    }

    fn set_setting(&self, _key: String, _value: String) -> Receiver<Result<String, String>> {
        mpsc::channel().1
    }

    fn sign_in(&self) -> Receiver<Result<String, String>> {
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

    fn keys(&self) -> Receiver<Result<BTreeMap<String, String>, String>> {
        mpsc::channel().1
    }

    fn keep_keys(&self, _keys: BTreeMap<String, String>) -> Receiver<Result<String, String>> {
        mpsc::channel().1
    }

    fn welcome(&self) -> Receiver<Result<Welcome, String>> {
        mpsc::channel().1
    }
}

fn fresh(name: &str) -> PathBuf {
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("errors");
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join(name);
    let _ = std::fs::remove_file(&file);
    file
}

/// The window over `recorder`, with its first reads in.
fn window(name: &str, recorder: Recorder) -> Harness<'static, App> {
    let layout = fresh(name);
    let mut harness = Harness::builder()
        .with_size(egui::vec2(1400.0, 900.0))
        .with_context_setup(Window::setup)
        .with_accessibility_check(true)
        .build_eframe(move |_cc| App::new(layout, Box::new(recorder)));
    harness.run_steps(3);
    harness
}

/// The same window with the Errors tab shown and read.
fn errors_window(name: &str) -> (Harness<'static, App>, Arc<Mutex<Log>>) {
    let (recorder, log) = Recorder::new(Ok(world()), vec![]);
    let mut harness = window(name, recorder);
    harness.state_mut().focus_pane(Pane::Errors);
    harness.run_steps(6);
    (harness, log)
}

fn shown(harness: &Harness<'static, App>) -> bool {
    harness
        .state()
        .tree
        .tiles
        .find_pane(&Pane::Errors)
        .is_some()
}

fn ids<'a>(rows: &[&'a ErrorRow]) -> Vec<&'a str> {
    rows.iter().map(|row| row.id.as_str()).collect()
}

/// The words `clock::when` gives a stamp, as the times line says it.
fn when(stamp: &str) -> String {
    clock::when(clock::parse(stamp).unwrap(), clock::now())
}

#[test]
fn errors_world_parses() {
    let answer = world();
    assert_eq!(answer.summary.open, 2);
    assert_eq!(answer.summary.worst(), Some(Severity::Critical));
    assert_eq!(answer.path, "/home/user/.pr-watch/pr-watch.db");
    let severities: Vec<Severity> = answer.errors.iter().map(ErrorRow::severity).collect();
    assert_eq!(
        severities,
        [
            Severity::Critical,
            Severity::Warning,
            Severity::Error,
            Severity::Info
        ]
    );
    let first = &answer.errors[0];
    assert_eq!(first.source, "loop");
    assert_eq!(first.message, "GitHub rejected the token");
    assert_eq!(first.times, "3 times · first Fri 08:30 · last 14:41");
    let resolved: Vec<bool> = answer.errors.iter().map(|row| row.resolved).collect();
    assert_eq!(resolved, [false, false, true, true]);
    assert_eq!(
        first.fix_hint.as_deref(),
        Some("Sign in again in Settings, GitHub.")
    );
    assert_eq!(
        first.link.as_deref(),
        Some("https://github.com/settings/tokens/")
    );
    assert_eq!(
        first.text,
        "loop critical GitHub rejected the token\nHTTP 401"
    );
    assert!(answer.errors[1].link.is_none() && answer.errors[1].fix_hint.is_none());
}

#[test]
fn an_unknown_severity_reads_as_an_error_and_an_answer_with_none_is_empty() {
    assert_eq!(Severity::of("catastrophic"), Severity::Error);
    let empty = ErrorsAnswer::parse(r#"{"ok": true, "summary": {"open": 0, "worst": null}}"#)
        .expect("an answer with no errors reads");
    assert!(empty.errors.is_empty());
    assert_eq!(empty.summary.worst(), None);
}

#[test]
fn resolved_rows_fold_apart() {
    let answer = world();
    let (open, resolved) = Filter::default().shown(&answer.errors);
    assert_eq!(ids(&open), ["e1", "e2"], "the open ones stay in order");
    assert_eq!(
        ids(&resolved),
        ["e3", "e4"],
        "acknowledged (e3) and works again (e4)"
    );
}

#[test]
fn acknowledge_sends_all_or_only_the_shown_open_ids() {
    let answer = world();
    assert_eq!(
        Filter::default().acknowledge(&answer.errors),
        Acknowledge::All,
        "no filter: every open one"
    );
    let from_loop = Filter {
        source: Some("loop".into()),
        ..Filter::default()
    };
    assert_eq!(
        from_loop.acknowledge(&answer.errors),
        Acknowledge::These(vec!["e1".into()]),
        "e3 is from loop too, but acknowledged already"
    );
    let warnings = Filter {
        severity: Some(Severity::Warning),
        ..Filter::default()
    };
    assert_eq!(
        warnings.acknowledge(&answer.errors),
        Acknowledge::These(vec!["e2".into()]),
        "never the rows a filter hides"
    );
    let nothing = Filter {
        severity: Some(Severity::Info),
        ..Filter::default()
    };
    assert_eq!(
        nothing.acknowledge(&answer.errors),
        Acknowledge::These(vec![]),
        "the only info is resolved: nothing to send"
    );
}

#[test]
fn a_picked_source_that_is_gone_goes_back_to_all() {
    let answer = world();
    assert_eq!(answer.sources(), ["loop", "reviews", "updates"]);
    let mut filter = Filter {
        source: Some("updates".into()),
        ..Filter::default()
    };
    filter.forget_gone_source(&answer.errors);
    assert_eq!(filter.source.as_deref(), Some("updates"), "still there");
    filter.forget_gone_source(&answer.errors[..2]);
    assert_eq!(filter.source, None, "no row of updates is left");
}

#[test]
fn a_row_is_resolved_when_prw_says_so_whatever_its_stamps() {
    let answer = ErrorsAnswer::parse(
        r#"{"errors": [
            {"id": "kept", "acknowledged": true, "acknowledgedAt": "2026-11-23T10:00:00Z",
             "recoveredAt": "2026-11-23T09:00:00Z", "resolved": false},
            {"id": "done", "resolved": true}
        ]}"#,
    )
    .expect("a valid answer");
    let (open, resolved) = Filter::default().shown(&answer.errors);
    assert_eq!(ids(&open), ["kept"], "its stamps do not decide, prw does");
    assert_eq!(ids(&resolved), ["done"]);
}

#[test]
fn the_pane_draws_the_times_line_prw_gave() {
    let (harness, _) = errors_window("times.json");
    assert!(
        harness
            .query_by_label("3 times · first Fri 08:30 · last 14:41")
            .is_some(),
        "an open row says what prw said of it"
    );
    assert!(harness.query_by_label("once · 13:02").is_some());
}

#[test]
fn health_without_checks_is_no_answer() {
    assert!(
        Health::parse(r#"{"ok": true, "at": "2026-11-23T14:41:00Z"}"#).is_err(),
        "an answer without its checks is none"
    );
    let none = Health::parse(r#"{"ok": true, "at": "2026-11-23T14:41:00Z", "checks": []}"#)
        .expect("an empty list is an answer");
    assert!(none.checks.is_empty());
}

#[test]
fn health_carries_what_prw_says_changed() {
    let body = |changed: &str| {
        format!(r#"{{"ok": true, "at": "2026-11-23T14:41:00Z", "checks": []{changed}}}"#)
    };
    let said = Health::parse(&body(r#", "changed": [{"id": "b", "name": "Name b"}]"#)).unwrap();
    assert_eq!(said.changed, Some(vec![moved_check("b")]));
    let none = Health::parse(&body(r#", "changed": []"#)).unwrap();
    assert_eq!(
        none.changed,
        Some(vec![]),
        "nothing moved is not the same as no word"
    );
    let quiet = Health::parse(&body("")).unwrap();
    assert_eq!(
        quiet.changed, None,
        "a quiet read has nothing to compare with"
    );
}

#[test]
fn check_again_says_what_changed() {
    let at = when("2026-11-23T14:41:00Z");
    assert_eq!(
        Said::of(&at, Some(&[moved_check("b")])).text(),
        format!("Checked {at} · 1 changed: Name b")
    );
    assert_eq!(
        Said::of(&at, Some(&[])).text(),
        format!("Checked {at} · nothing changed")
    );
    assert_eq!(
        Said::of(&at, None).text(),
        format!("Checked {at}"),
        "prw had nothing to compare with"
    );
}

#[test]
fn check_again_names_only_what_prw_says_changed() {
    // The shown b is green and the new b is red, yet prw says nothing moved: the window compares nothing itself.
    let (recorder, _) = Recorder::new(
        Ok(world()),
        vec![
            Ok(health(vec![check("a", "green"), check("b", "green")])),
            Ok(health_after(
                vec![check("a", "green"), check("b", "red")],
                &[],
            )),
        ],
    );
    let mut state = HealthState::default();
    state.read(&recorder, false);
    state.poll(10.0);
    state.read(&recorder, true);
    state.poll(10.0);
    assert!(
        state.said.text().ends_with("nothing changed"),
        "{}",
        state.said.text()
    );
    assert!(!state.is_lit("b", 10.0), "nothing is lit: prw named none");
    assert_eq!(
        state
            .answer
            .as_ref()
            .map(|health| health.checks[1].level.as_str()),
        Some("red"),
        "the rows are the new ones all the same"
    );
}

#[test]
fn a_failed_check_again_says_why_and_keeps_the_rows() {
    let (recorder, _) = Recorder::new(
        Ok(world()),
        vec![
            Ok(health(vec![check("a", "green")])),
            Err("prw serve answered HTTP 500".into()),
        ],
    );
    let mut state = HealthState::default();
    state.read(&recorder, false);
    state.poll(1.0);
    state.read(&recorder, true);
    state.poll(2.0);
    assert_eq!(
        state.said.text(),
        "Check failed: prw serve answered HTTP 500"
    );
    assert!(matches!(state.said, Said::Failed(_)));
    assert_eq!(
        state.answer.as_ref().map(|h| h.checks.len()),
        Some(1),
        "the rows stay"
    );
}

#[test]
fn a_moved_check_is_lit_four_seconds() {
    let (recorder, _) = Recorder::new(
        Ok(world()),
        vec![
            Ok(health(vec![check("a", "green"), check("b", "green")])),
            Ok(health_after(
                vec![check("a", "green"), check("b", "red")],
                &["b"],
            )),
        ],
    );
    let mut state = HealthState::default();
    state.read(&recorder, false);
    state.poll(10.0);
    assert!(!state.is_lit("b", 10.0), "the first look lights nothing");
    state.read(&recorder, true);
    assert!(state.poll(10.0), "a fresh answer asks for the errors again");
    assert!(state.is_lit("b", 10.0));
    assert!(state.is_lit("b", 13.9));
    assert!(!state.is_lit("b", 14.1), "dark after four seconds");
    assert!(!state.is_lit("a", 10.0), "a did not move");
}

#[test]
fn a_failed_read_keeps_the_last_rows_and_says_why() {
    let (recorder, _) = Recorder::new(Ok(world()), vec![]);
    let mut state = ErrorsState::default();
    state.read(&recorder);
    state.poll(&recorder, 1.0);
    assert_eq!(state.answer.as_ref().map(|a| a.errors.len()), Some(4));
    *recorder.errors.lock().unwrap() = Err("prw serve is not running".into());
    state.read(&recorder);
    state.poll(&recorder, 2.0);
    assert_eq!(state.failed.as_deref(), Some("prw serve is not running"));
    assert_eq!(
        state.answer.as_ref().map(|a| a.errors.len()),
        Some(4),
        "the last rows stay"
    );
}

#[test]
fn a_press_runs_alone_until_prw_answers() {
    let (recorder, log) = Recorder::new(Ok(world()), vec![]);
    let mut state = ErrorsState::default();
    state.ask(&recorder, ErrorsAsk::Acknowledge(Acknowledge::All));
    state.ask(&recorder, ErrorsAsk::Reveal(Reveal::Logs));
    assert_eq!(log.lock().unwrap().acknowledged.len(), 1);
    assert!(
        log.lock().unwrap().revealed.is_empty(),
        "the second waits out the first: one at a time"
    );
    assert_eq!(
        state.poll(&recorder, 1.0).as_deref(),
        Some("Acknowledged 1 error")
    );
    state.ask(&recorder, ErrorsAsk::Reveal(Reveal::Logs));
    assert_eq!(log.lock().unwrap().revealed, [Reveal::Logs]);
}

#[test]
fn status_bar_errors_opens_the_pane() {
    let (recorder, _) = Recorder::new(Ok(world()), vec![]);
    let mut harness = window("status-opens.json", recorder);
    assert!(!shown(&harness), "the default layout has no Errors tab");
    // the status bar's item, not the icon bar's button: only that one says whether it is picked
    harness
        .query_all_by_label("Errors: 2 open")
        .find(|node| node.accesskit_node().toggled().is_none())
        .expect("the status bar's Errors item")
        .click();
    harness.run_steps(4);
    assert!(shown(&harness), "the click shows the Errors tab");
}

#[test]
fn icon_bar_and_status_bar_show_the_open_count() {
    let (recorder, _) = Recorder::new(Ok(world()), vec![]);
    let harness = window("count.json", recorder);
    assert_eq!(
        harness.query_all_by_label("Errors: 2 open").count(),
        2,
        "the status bar's item and the icon bar's button"
    );
    let calm =
        ErrorsAnswer::parse(r#"{"summary": {"open": 0, "worst": null}, "errors": []}"#).unwrap();
    let (recorder, _) = Recorder::new(Ok(calm), vec![]);
    let harness = window("count-none.json", recorder);
    assert_eq!(
        harness.query_all_by_label_contains("Errors: ").count(),
        0,
        "none open: no count"
    );
    assert!(
        harness.query_all_by_label("Errors").count() >= 2,
        "just the name"
    );
}

#[test]
fn the_sidebars_errors_view_lists_the_open_messages_and_opens_the_tab() {
    let (recorder, _) = Recorder::new(Ok(world()), vec![]);
    let mut harness = window("sidebar-errors.json", recorder);
    harness.state_mut().state.sidebar = SidebarView::Errors;
    harness.run_steps(3);
    assert!(
        harness.query_by_label("A check ran out of time").is_none(),
        "an acknowledged error is not listed"
    );
    harness.get_by_label("A review could not start").click();
    harness.run_steps(4);
    assert!(shown(&harness), "a click on a message shows the tab");
    assert!(
        harness.query_by_label("Check again").is_some(),
        "the tab is drawn"
    );
}

#[test]
fn the_tab_reads_health_when_it_opens() {
    let (recorder, log) = Recorder::new(Ok(world()), vec![]);
    let mut harness = window("opens.json", recorder);
    assert!(
        log.lock().unwrap().health_reads.is_empty(),
        "no tab, no read of Health"
    );
    harness.state_mut().focus_pane(Pane::Errors);
    harness.run_steps(6);
    assert_eq!(log.lock().unwrap().health_reads, [false]);
    assert!(
        harness.query_by_label("Name gh").is_some(),
        "its row is drawn"
    );
}

#[test]
fn acknowledge_posts_once_then_reads_again() {
    let (mut harness, log) = errors_window("acknowledge.json");
    let reads = log.lock().unwrap().error_reads;
    harness
        .get_by_label("Acknowledge: GitHub rejected the token")
        .click();
    harness.run_steps(6);
    assert_eq!(
        log.lock().unwrap().acknowledged,
        [Acknowledge::These(vec!["e1".into()])]
    );
    assert_eq!(
        log.lock().unwrap().error_reads,
        reads + 1,
        "the list is read again once"
    );
    assert_eq!(harness.state().said, "Acknowledged 1 error");
}

#[test]
fn acknowledge_all_posts_all_and_a_filter_posts_the_shown_ones() {
    let (mut harness, log) = errors_window("acknowledge-all.json");
    harness.get_by_label("Acknowledge all").click();
    harness.run_steps(6);
    assert_eq!(log.lock().unwrap().acknowledged, [Acknowledge::All]);

    harness.state_mut().state.errors.filter.source = Some("reviews".into());
    harness.run_steps(3);
    harness.get_by_label("Acknowledge shown").click();
    harness.run_steps(6);
    assert_eq!(
        log.lock().unwrap().acknowledged[1],
        Acknowledge::These(vec!["e2".into()])
    );
}

#[test]
fn check_again_reads_health_fresh_once() {
    let (mut harness, log) = errors_window("check-again.json");
    let reads = log.lock().unwrap().error_reads;
    harness.get_by_label("Check again").click();
    harness.run_steps(6);
    let asked = log.lock().unwrap().health_reads.clone();
    assert_eq!(
        asked.iter().filter(|fresh| **fresh).count(),
        1,
        "asked fresh once: {asked:?}"
    );
    assert_eq!(
        log.lock().unwrap().error_reads,
        reads + 1,
        "what it recorded shows in the list below"
    );
    assert!(
        harness
            .state()
            .state
            .errors
            .health
            .said
            .text()
            .starts_with("Checked "),
        "the line says what came of it"
    );
}

#[test]
fn logs_folder_and_support_bundle_post_their_word_once() {
    let (mut harness, log) = errors_window("reveal.json");
    harness.get_by_label("Logs folder").click();
    harness.run_steps(6);
    assert_eq!(log.lock().unwrap().revealed, [Reveal::Logs]);
    harness.get_by_label("Support bundle").click();
    harness.run_steps(6);
    assert_eq!(
        log.lock().unwrap().revealed,
        [Reveal::Logs, Reveal::SupportBundle]
    );
    assert_eq!(harness.state().said, "Shown in Finder");
}

#[test]
fn reveal_words_are_the_words_prw_parses_to_the_same_buttons() {
    for (reveal, button) in [
        (Reveal::Logs, Button::RevealLogs),
        (Reveal::SupportBundle, Button::SupportBundle),
        (Reveal::Log(LogName::Events), Button::RevealLog("events")),
        (Reveal::Log(LogName::Errors), Button::RevealLog("errors")),
    ] {
        let request = reveal.body();
        assert_eq!(
            Button::parse(&request),
            Some(button),
            "{reveal:?}: the word the window sends is one prw reads as its button"
        );
    }
}

/// The buttons that press something of `prw`, by the name a screen reader gives them: the two links in the head, Acknowledge
/// on the list's bar and on a row.
const PRESSES: [&str; 4] = [
    "Logs folder",
    "Support bundle",
    "Acknowledge all",
    "Acknowledge: GitHub rejected the token",
];

#[test]
fn the_buttons_wait_while_a_press_runs() {
    let (mut harness, log) = errors_window("pressing.json");
    log.lock().unwrap().hold = true;
    let off = |harness: &Harness<'static, App>, label: &str| {
        harness.get_by_label(label).accesskit_node().is_disabled()
    };
    for label in PRESSES {
        assert!(!off(&harness, label), "{label} can be pressed at rest");
    }

    harness.get_by_label("Support bundle").click();
    harness.run_steps(4);
    assert_eq!(log.lock().unwrap().revealed, [Reveal::SupportBundle]);
    for label in PRESSES {
        assert!(
            off(&harness, label),
            "{label} waits for the press that runs"
        );
    }
    harness.get_by_label("Acknowledge all").click();
    harness.run_steps(4);
    assert!(
        log.lock().unwrap().acknowledged.is_empty(),
        "a button that waits sends nothing"
    );
    assert!(
        !off(&harness, "Copy details: GitHub rejected the token"),
        "Copy details presses nothing of prw: it stays"
    );

    log.lock().unwrap().release();
    harness.run_steps(4);
    assert_eq!(harness.state().said, "Shown in Finder");
    for label in PRESSES {
        assert!(!off(&harness, label), "{label} can be pressed again");
    }
    harness.get_by_label("Acknowledge all").click();
    harness.run_steps(4);
    assert_eq!(
        log.lock().unwrap().acknowledged,
        [Acknowledge::All],
        "the press that was refused goes out when it is pressed again"
    );
}

#[test]
fn copy_details_copies_the_row_text() {
    let (mut harness, _) = errors_window("copy.json");
    harness
        .get_by_label("Copy details: GitHub rejected the token")
        .click();
    harness.step(); // the click is the last of its three frames: its output holds the copy
    let copied: Vec<&str> = harness
        .output()
        .platform_output
        .commands
        .iter()
        .filter_map(|command| match command {
            OutputCommand::CopyText(text) => Some(text.as_str()),
            _ => None,
        })
        .collect();
    assert_eq!(
        copied,
        ["loop critical GitHub rejected the token\nHTTP 401"]
    );
    assert_eq!(harness.state().said, "Copied the details");
}
