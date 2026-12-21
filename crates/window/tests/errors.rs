use crate::common;

use common::scrolled_click;
use eframe::egui::{self, OutputCommand};
use egui_kittest::{
    kittest::{NodeT, Queryable},
    Harness,
};
use prw_action::action::ButtonWord;
use prw_types::clock;
use prw_window::accounts::Accounts;
use prw_window::app::App;
use prw_window::errors::{
    Acknowledge, ErrorRow, ErrorsAnswer, ErrorsAsk, ErrorsState, Filter, Reveal, Severity, Summary,
};
use prw_window::health::{Check, Health, HealthState, Moved, Said};
use prw_window::logs::LogName;
use prw_window::myprs::MyPrs;
use prw_window::pane::Pane;
use prw_window::prw::Prw;
use std::collections::VecDeque;
use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver};
use std::sync::{Arc, Mutex};

const WORLD: &str = include_str!("worlds/errors.json");

type Errors = Result<ErrorsAnswer, String>;
type Checks = Result<Health, String>;
type Counted = Result<Summary, String>;

fn world() -> ErrorsAnswer {
    serde_json::from_str::<ErrorsAnswer>(WORLD).expect("valid errors world fixture")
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
        ..Default::default()
    }
}

fn health(checks: Vec<Check>) -> Health {
    Health {
        at: "2026-11-23T14:41:00Z".into(),
        when: "14:41".into(),
        checks,
        changed: None,
    }
}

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

#[derive(Default)]
struct Log {
    error_reads: usize,
    summary_reads: usize,
    health_reads: Vec<bool>,
    acknowledged: Vec<Acknowledge>,
    revealed: Vec<Reveal>,
    sign_ins: Vec<String>,
    hold: bool,
    held: Vec<(mpsc::Sender<Result<String, String>>, String)>,
}

impl Log {
    fn answer(&mut self, words: &str) -> Receiver<Result<String, String>> {
        let (send, receive) = mpsc::channel();
        if self.hold {
            self.held.push((send, words.into()));
        } else {
            let _ = send.send(Ok(words.into()));
        }
        receive
    }

    fn release(&mut self) {
        for (send, words) in self.held.drain(..) {
            let _ = send.send(Ok(words));
        }
    }
}

struct Recorder {
    errors: Mutex<Errors>,
    summary: Mutex<Counted>,
    health: Mutex<VecDeque<Checks>>,
    last_health: Mutex<Checks>,
    log: Arc<Mutex<Log>>,
}

impl Recorder {
    fn new(errors: Errors, health: Vec<Checks>) -> (Self, Arc<Mutex<Log>>) {
        let log = Arc::new(Mutex::new(Log::default()));
        let summary = errors.clone().map(|answer| answer.summary);
        let fake = Recorder {
            errors: Mutex::new(errors),
            summary: Mutex::new(summary),
            health: Mutex::new(health.into()),
            last_health: Mutex::new(Ok(self::health(vec![check("gh", "green")]))),
            log: Arc::clone(&log),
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
    fn errors(&self) -> Receiver<Errors> {
        self.log.lock().unwrap().error_reads += 1;
        Self::answered(self.errors.lock().unwrap().clone())
    }

    fn errors_summary(&self) -> Receiver<Counted> {
        self.log.lock().unwrap().summary_reads += 1;
        Self::answered(self.summary.lock().unwrap().clone())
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

    fn accounts(&self) -> Receiver<Result<Accounts, String>> {
        let (send, receive) = mpsc::channel();
        let _ = send.send(
            serde_json::from_str(include_str!("worlds/settings.json")).map_err(|e| e.to_string()),
        );
        receive
    }

    fn sign_in_target(&self, target: String) -> Receiver<Result<String, String>> {
        let mut log = self.log.lock().unwrap();
        log.sign_ins.push(target);
        log.answer("")
    }
}

fn fresh(name: &str) -> PathBuf {
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("errors");
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join(name);
    let _ = std::fs::remove_file(&file);
    file
}

fn window(name: &str, recorder: Recorder) -> Harness<'static, App> {
    let layout = fresh(name);
    let mut harness =
        prw_ui::kit_harness::builder(&prw_ui::theme::SPRING_NIGHT, crate::common::setup)
            .with_size(egui::vec2(1400.0, 900.0))
            .with_accessibility_check(true)
            .build_eframe(move |_cc| App::new(layout, Box::new(recorder)));
    harness.run_steps(3);
    harness
}

fn errors_window(name: &str) -> (Harness<'static, App>, Arc<Mutex<Log>>) {
    let (recorder, log) = Recorder::new(Ok(world()), vec![]);
    let mut harness = window(name, recorder);
    harness.state_mut().focus_pane(Pane::Errors);
    harness.run_steps(6);
    (harness, log)
}

fn shown(harness: &Harness<'static, App>) -> bool {
    harness.state().on_screen(Pane::Errors)
}

fn counted(open: usize, worst: &str) -> Summary {
    Summary {
        open,
        worst: Some(worst.into()),
    }
}

fn reads(log: &Arc<Mutex<Log>>) -> (usize, usize) {
    let log = log.lock().unwrap();
    (log.error_reads, log.summary_reads)
}

fn ids<'a>(rows: &[&'a ErrorRow]) -> Vec<&'a str> {
    rows.iter().map(|row| row.id.as_str()).collect()
}

fn when(stamp: &str) -> String {
    clock::when(clock::parse(stamp).unwrap(), clock::now())
}

#[test]
fn errors_world_parses() {
    let answer = world();
    assert_eq!(answer.summary.open, 2);
    assert_eq!(answer.summary.worst(), Some(Severity::Critical));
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
    let empty = serde_json::from_str::<ErrorsAnswer>(
        r#"{"ok": true, "summary": {"open": 0, "worst": null}}"#,
    )
    .expect("an answer with no errors reads");
    assert_eq!(empty.errors, []);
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
    let answer = serde_json::from_str::<ErrorsAnswer>(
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
        serde_json::from_str::<Health>(r#"{"ok": true, "at": "2026-11-23T14:41:00Z"}"#).is_err(),
        "an answer without its checks is none"
    );
    let none = serde_json::from_str::<Health>(
        r#"{"ok": true, "at": "2026-11-23T14:41:00Z", "checks": []}"#,
    )
    .expect("an empty list is an answer");
    assert_eq!(none.checks, []);
}

#[test]
fn health_carries_what_prw_says_changed() {
    let body = |changed: &str| {
        format!(r#"{{"ok": true, "at": "2026-11-23T14:41:00Z", "checks": []{changed}}}"#)
    };
    let said =
        serde_json::from_str::<Health>(&body(r#", "changed": [{"id": "b", "name": "Name b"}]"#))
            .unwrap();
    assert_eq!(said.changed, Some(vec![moved_check("b")]));
    let none = serde_json::from_str::<Health>(&body(r#", "changed": []"#)).unwrap();
    assert_eq!(
        none.changed,
        Some(vec![]),
        "nothing moved is not the same as no word"
    );
    let quiet = serde_json::from_str::<Health>(&body("")).unwrap();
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
    assert_eq!(state.answer().map(|a| a.errors.len()), Some(4));
    *recorder.errors.lock().unwrap() = Err("prw serve is not running".into());
    state.read(&recorder);
    state.poll(&recorder, 2.0);
    assert_eq!(state.failed(), Some("prw serve is not running"));
    assert_eq!(
        state.answer().map(|a| a.errors.len()),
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
        state.poll(&recorder, 1.0),
        Some(Ok("Acknowledged 1 error".into()))
    );
    state.ask(&recorder, ErrorsAsk::Reveal(Reveal::Logs));
    assert_eq!(log.lock().unwrap().revealed, [Reveal::Logs]);
}

#[test]
fn status_bar_errors_opens_the_pane() {
    let (recorder, _) = Recorder::new(Ok(world()), vec![]);
    let mut harness = window("status-opens.json", recorder);
    assert!(!shown(&harness), "the default layout has no Errors tab");
    harness.get_by_label("Errors: 2 open").click();
    harness.run_steps(4);
    assert!(shown(&harness), "the click shows the Errors tab");
}

#[test]
fn the_status_bar_shows_the_open_count() {
    let (recorder, _) = Recorder::new(Ok(world()), vec![]);
    let harness = window("count.json", recorder);
    assert_eq!(
        harness.query_all_by_label("Errors: 2 open").count(),
        1,
        "the status bar's item alone"
    );
    let calm = serde_json::from_str::<ErrorsAnswer>(
        r#"{"summary": {"open": 0, "worst": null}, "errors": []}"#,
    )
    .unwrap();
    let (recorder, _) = Recorder::new(Ok(calm), vec![]);
    let harness = window("count-none.json", recorder);
    assert_eq!(
        harness.query_all_by_label_contains("Errors: ").count(),
        0,
        "none open: no count"
    );
    assert!(
        harness.query_all_by_label("Errors").count() >= 1,
        "just the name"
    );
}

#[test]
fn with_the_pane_closed_six_rounds_read_the_summary_alone() {
    let (recorder, log) = Recorder::new(Ok(world()), vec![]);
    let mut state = ErrorsState::default();
    for round in 0..6 {
        state.read_round(&recorder, false);
        state.poll(&recorder, f64::from(round));
    }
    assert_eq!(
        reads(&log),
        (0, 6),
        "no full read, one summary read a round"
    );
    assert_eq!(state.open(), 2);
    assert_eq!(state.worst(), Some(Severity::Critical));
    assert!(state.answer().is_none(), "no rows were read");
}

#[test]
fn the_status_bar_counts_from_the_summary_with_the_pane_closed() {
    let (recorder, log) = Recorder::new(Ok(world()), vec![]);
    *recorder.summary.lock().unwrap() = Ok(counted(3, "error"));
    let harness = window("summary-count.json", recorder);
    assert!(!shown(&harness));
    assert_eq!(reads(&log).0, 0, "no full read while the pane is closed");
    assert!(reads(&log).1 >= 1);
    assert_eq!(harness.query_all_by_label("Errors: 3 open").count(), 1);
}

#[test]
fn a_new_summary_moves_the_count_and_keeps_the_rows_and_the_filter() {
    let (recorder, _) = Recorder::new(Ok(world()), vec![]);
    let mut state = ErrorsState::default();
    state.opened(&recorder, true);
    state.poll(&recorder, 1.0);
    state.opened(&recorder, false);
    state.filter.source = Some("updates".into());
    let rows = state.answer().unwrap().errors.clone();
    *recorder.summary.lock().unwrap() = Ok(counted(3, "warning"));
    state.read_round(&recorder, false);
    state.poll(&recorder, 2.0);
    assert_eq!(state.open(), 3);
    assert_eq!(state.worst(), Some(Severity::Warning));
    assert_eq!(
        state.answer().unwrap().errors,
        rows,
        "the rows stay as read"
    );
    assert_eq!(state.filter.source.as_deref(), Some("updates"));
}

#[test]
fn opening_the_pane_reads_in_full_at_once() {
    let (recorder, log) = Recorder::new(Ok(world()), vec![]);
    let mut state = ErrorsState::default();
    state.read_round(&recorder, false);
    state.poll(&recorder, 1.0);
    assert_eq!(reads(&log), (0, 1));
    state.opened(&recorder, true);
    assert_eq!(reads(&log), (1, 1), "the pane opens with a full read");
    state.poll(&recorder, 2.0);
    assert_eq!(state.answer().map(|answer| answer.errors.len()), Some(4));
    assert_eq!(reads(&log).1, 1, "no summary read while it is shown");
}

#[test]
fn the_count_that_landed_last_wins() {
    let (recorder, _) = Recorder::new(Ok(world()), vec![]);
    let mut state = ErrorsState::default();
    state.read(&recorder);
    state.poll(&recorder, 1.0);
    assert_eq!(state.open(), 2);
    *recorder.summary.lock().unwrap() = Ok(counted(3, "warning"));
    state.read_round(&recorder, false);
    state.poll(&recorder, 2.0);
    state.poll(&recorder, 3.0);
    assert_eq!(state.open(), 3, "the older full answer does not come back");
    assert_eq!(state.worst(), Some(Severity::Warning));
    *recorder.errors.lock().unwrap() = Ok(ErrorsAnswer {
        summary: counted(1, "info"),
        errors: world().errors,
    });
    state.read(&recorder);
    state.poll(&recorder, 4.0);
    state.poll(&recorder, 5.0);
    assert_eq!(state.open(), 1, "the older summary does not come back");
    assert_eq!(state.worst(), Some(Severity::Info));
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
        harness.query_by_label("Name gh").is_none(),
        "all-green Health starts folded"
    );
    scrolled_click(&mut harness, "Health");
    harness.run_steps(3);
    assert!(
        harness.query_by_label("Name gh").is_some(),
        "its row is drawn after opening Health"
    );
}

#[test]
fn acknowledge_posts_once_then_reads_again() {
    let (mut harness, log) = errors_window("acknowledge.json");
    let reads = log.lock().unwrap().error_reads;
    scrolled_click(&mut harness, "Acknowledge: GitHub rejected the token");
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
    assert_eq!(
        harness.state().said.words(),
        None,
        "a press that works says nothing"
    );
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
    scrolled_click(&mut harness, "Check again");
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
    assert_eq!(harness.state().said.words(), None);
}

#[test]
fn reveal_words_match_known_button_words() {
    for (reveal, word) in [
        (Reveal::Logs, ButtonWord::RevealLogs),
        (Reveal::SupportBundle, ButtonWord::SupportBundle),
        (Reveal::Log(LogName::Events), ButtonWord::RevealLog),
        (Reveal::Log(LogName::Errors), ButtonWord::RevealLog),
    ] {
        assert_eq!(
            ButtonWord::parse(reveal.word()),
            Some(word),
            "{reveal:?}: the reveal word maps to a known button word"
        );
    }
}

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
    assert_eq!(harness.state().said.words(), None);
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
    scrolled_click(&mut harness, "Copy details: GitHub rejected the token");
    harness.step();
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
    assert_eq!(harness.state().said.words(), None, "a copy says nothing");
}

#[test]
fn copy_details_says_copied_in_its_own_place() {
    let (mut harness, _) = errors_window("copied.json");
    scrolled_click(&mut harness, "Copy details: GitHub rejected the token");
    harness.step();
    harness.step();
    assert!(
        harness
            .query_by_label("Copied: GitHub rejected the token")
            .is_some(),
        "the link says Copied where it was pressed"
    );
    assert_eq!(
        harness.state().said.words(),
        None,
        "the status bar stays quiet"
    );
}

#[test]
fn health_sign_in_opens_tab_and_starts_flow() {
    let problem = Check {
        id: "background".into(),
        level: "red".into(),
        name: "Background reviews".into(),
        text: "Claude Code cannot be used".into(),
        fix: "Run claude auth login in a terminal.".into(),
        sign_in: "claude".into(),
        command: "claude auth login".into(),
    };
    let (fake, log) = Recorder::new(
        Ok(world()),
        vec![Ok(health(vec![check("gh", "green"), problem]))],
    );
    let mut harness = window("health-sign-in.json", fake);
    harness.state_mut().focus_pane(Pane::Errors);
    harness.run_steps(6);
    harness.get_by_label("Or run claude auth login in a terminal.");

    scrolled_click(&mut harness, "Sign in…");
    harness.run_steps(4);

    assert!(harness.state().on_screen(Pane::Settings));
    assert_eq!(
        harness.state().state.settings.section,
        prw_window::settings::Section::Claude
    );
    assert_eq!(log.lock().unwrap().sign_ins, vec!["claude".to_string()]);
}

#[test]
fn errors_draws_fewer_rows_than_it_holds() {
    crate::screen::Screen::named("Errors").draws_fewer_rows_than_it_holds();
}

#[test]
fn bug_report_url_formats_version_and_os_without_private_fields() {
    for os in ["macOS", "Windows", "Linux"] {
        let url = prw_window::helplinks::HelpLinks::bug_report_url("1.2.3", os);
        assert_eq!(
            url,
            format!(
                "https://github.com/st4s1k/pr-watch/issues/new?template=bug_report.yml&version=1.2.3&os={os}"
            )
        );
        assert!(!url.contains("user="));
        assert!(!url.contains("repo="));
    }
}

#[test]
fn report_a_bug_renders_beside_support_bundle_and_opens_bug_report_url() {
    let (mut harness, _) = errors_window("report-bug.json");
    let bundle = harness
        .get_by_role_and_label(egui::Role::Link, "Support bundle")
        .rect();
    let report = harness
        .get_by_role_and_label(egui::Role::Link, "Report a bug")
        .rect();
    assert!(
        report.min.x >= bundle.max.x,
        "Report a bug should sit right beside Support bundle"
    );
    assert!(
        (report.center().y - bundle.center().y).abs() < 4.0,
        "Report a bug and Support bundle should share a row"
    );

    harness
        .get_by_role_and_label(egui::Role::Link, "Report a bug")
        .click();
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
    assert_eq!(
        opened,
        vec![prw_window::helplinks::HelpLinks::current_bug_report_url()]
    );
}

#[test]
fn help_menu_actions_round_trip_and_return_expected_urls() {
    use prw_window::menuaction::MenuAction;

    assert_eq!(
        MenuAction::from_id(MenuAction::Documentation.id()),
        Some(MenuAction::Documentation)
    );
    assert_eq!(
        MenuAction::from_id(MenuAction::ReportBug.id()),
        Some(MenuAction::ReportBug)
    );

    let (mut harness, _) = errors_window("help-menu.json");
    assert_eq!(
        harness
            .state_mut()
            .menu_action(MenuAction::Documentation)
            .as_deref(),
        Some(prw_window::helplinks::HelpLinks::DOCS_URL)
    );
    assert_eq!(
        harness.state_mut().menu_action(MenuAction::ReportBug),
        Some(prw_window::helplinks::HelpLinks::current_bug_report_url())
    );
}

#[test]
fn support_bundle_hover_names_contents_and_asks_to_read_first() {
    let (mut harness, _) = errors_window("bundle-hover.json");
    harness.get_by_label("Support bundle").hover();
    harness.run_steps(40);
    let hover = prw_core::support::SupportBundle::hover();
    assert!(!hover.contains("attach it"), "{hover}");
    assert!(
        harness.query_by_label(&hover).is_some(),
        "Support bundle tooltip should show {hover:?}"
    );
}

#[test]
fn health_no_answer_picture() {
    let Some(folder) = std::env::var_os("PRW_PICTURES") else {
        return;
    };
    std::fs::create_dir_all(&folder).unwrap();
    let background = |cli: &str, level: &str, text: &str, fix: &str| Check {
        id: format!("background:{cli}"),
        level: level.into(),
        name: format!("Background reviews ({cli})"),
        text: text.into(),
        fix: fix.into(),
        ..Default::default()
    };
    let checks = vec![
        check("config", "green"),
        background(
            "Claude Code",
            "amber",
            "no answer since 11:39: Claude Code did not answer in 30 s",
            "PR Watch looks again at its next check. Check again looks now.",
        ),
        background("Antigravity", "green", "ok", ""),
    ];
    for (palette, shade) in [
        (&prw_ui::theme::SPRING_NIGHT, "dark"),
        (&prw_ui::themes::LIGHT, "light"),
    ] {
        let calm = serde_json::from_str::<ErrorsAnswer>(
            r#"{"summary": {"open": 0, "worst": null}, "errors": []}"#,
        )
        .unwrap();
        let (recorder, _) = Recorder::new(Ok(calm), vec![Ok(health(checks.clone()))]);
        let layout = fresh(&format!("no-answer-picture-{shade}.json"));
        let mut harness = prw_ui::kit_harness::builder(palette, crate::common::setup)
            .with_size(egui::vec2(980.0, 470.0))
            .build_eframe(move |_cc| App::new(layout, Box::new(recorder)));
        harness.run_steps(3);
        harness.state_mut().focus_pane(Pane::Errors);
        harness.run_steps(6);
        harness
            .render()
            .expect("draw Health")
            .save(std::path::Path::new(&folder).join(format!("health-background-{shade}.png")))
            .unwrap();
    }
}

#[test]
fn quiet_health_load_updates_time_and_drops_changed_tail_even_when_checks_match() {
    let first = Health {
        at: "2026-11-23T14:41:00Z".into(),
        when: "14:41".into(),
        checks: vec![check("a", "green")],
        changed: Some(vec![moved_check("a")]),
    };
    let newer = Health {
        at: "2026-11-23T14:46:00Z".into(),
        when: "14:46".into(),
        checks: vec![check("a", "green")],
        changed: None,
    };
    let (recorder, _) = Recorder::new(Ok(world()), vec![Ok(first), Ok(newer)]);
    let mut state = HealthState::default();
    state.read(&recorder, true);
    assert!(state.poll(10.0));
    assert_eq!(state.said.text(), "Checked 14:41 · 1 changed: Name a");

    state.read(&recorder, false);
    assert!(!state.poll(20.0), "equal checks do not re-read Errors");
    assert_eq!(
        state.answer.as_ref().map(|h| h.at.as_str()),
        Some("2026-11-23T14:46:00Z")
    );
    assert_eq!(state.said.text(), "Checked 14:46");
    assert!(!state.is_lit("a", 20.0));
}

#[test]
fn foot_and_row_links_keep_wide_gap() {
    let (harness, _) = errors_window("errors-link-gaps.json");
    let logs = harness
        .get_by_role_and_label(egui::Role::Link, "Logs folder")
        .rect();
    let bundle = harness
        .get_by_role_and_label(egui::Role::Link, "Support bundle")
        .rect();
    let foot_gap = bundle.left() - logs.right();
    assert!(
        foot_gap >= prw_ui::theme::WIDE_GAP - 0.5,
        "foot link gap {foot_gap} < WIDE_GAP {}",
        prw_ui::theme::WIDE_GAP
    );

    let copy = harness
        .get_by_role_and_label(egui::Role::Link, "Copy details: GitHub rejected the token")
        .rect();
    let ack = harness
        .get_by_role_and_label(egui::Role::Link, "Acknowledge: GitHub rejected the token")
        .rect();
    let row_gap = ack.left() - copy.right();
    assert!(
        row_gap >= prw_ui::theme::WIDE_GAP - 0.5,
        "row link gap {row_gap} < WIDE_GAP {}",
        prw_ui::theme::WIDE_GAP
    );
}

#[test]
fn errors_appear_above_folded_green_health_and_red_check_auto_opens() {
    let (recorder, _) = Recorder::new(Ok(world()), vec![Ok(health(vec![check("gh", "green")]))]);
    let mut harness = window("errors-health-order-green.json", recorder);
    harness.state_mut().focus_pane(Pane::Errors);
    harness.run_steps(6);

    let err_row = harness.get_by_label("GitHub rejected the token").rect();
    let health_head = harness.get_by_label("Health").rect();
    assert!(
        err_row.top() < health_head.top(),
        "open error row ({err_row:?}) must appear above Health ({health_head:?})"
    );
    assert!(
        harness.query_by_label("Name gh").is_none(),
        "all-green Health must start folded"
    );

    scrolled_click(&mut harness, "Health");
    harness.run_steps(3);
    assert!(
        harness.query_by_label("Name gh").is_some(),
        "clicking Health opens check rows"
    );
    harness.run_steps(3);
    assert!(
        harness.query_by_label("Name gh").is_some(),
        "user toggle persists across frames"
    );

    let (recorder_red, _) = Recorder::new(
        Ok(world()),
        vec![Ok(health(vec![check("gh", "green"), check("disk", "red")]))],
    );
    let mut red_h = window("errors-health-red.json", recorder_red);
    red_h.state_mut().focus_pane(Pane::Errors);
    red_h.run_steps(6);
    assert!(
        red_h.query_by_label("Name disk").is_some(),
        "red check must auto-open Health"
    );
}
