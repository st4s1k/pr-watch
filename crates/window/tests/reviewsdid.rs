use crate::common;

use common::watching::{cards_world, window, Seen, Watching};
use eframe::egui::{Key, Role};
use egui_kittest::{kittest::Queryable, Harness};
use prw_types::prkey::{PrKey, PrNumber};
use prw_window::app::App;
use prw_window::did::{DidPanel, DidPicker, DidRun, DidStep, DidView, NOW};
use prw_window::pane::Pane;
use prw_window::prw::Prw;
use std::sync::mpsc::{sync_channel, Receiver, SyncSender};
use std::sync::{Arc, Mutex};

const FIRST_ROW: &str = "Cancel an order once its refund clears, #212, Lena asked you for a review";
const AUTHOR_ROW: &str = "Cap the daily orders per customer, #209, Checks failed · Inês fixes them";
const RUNNING_ROW: &str = "Rework the lock around the review, #81, Reviewing";

fn open(harness: &mut Harness<'static, App>, row: &str) {
    harness.state_mut().focus_pane(Pane::Detail);
    harness.get_by_role_and_label(Role::Button, row).click();
    harness.run_steps(4);
}

fn press(harness: &mut Harness<'static, App>, words: &str) {
    harness.get_by_label(words).click();
    harness.run_steps(6);
}

fn has(harness: &Harness<'static, App>, words: &str) -> bool {
    harness.query_all_by_label(words).next().is_some()
}

fn did_reads(seen: &Arc<Mutex<Seen>>) -> Vec<String> {
    let all = seen.lock().unwrap().tool_reads.clone();
    all.into_iter()
        .filter(|path| path.starts_with("/api/did"))
        .collect()
}

fn window_over(name: &str) -> (Harness<'static, App>, Arc<Mutex<Seen>>) {
    let (prw, seen) = Watching::new();
    let mut harness = window(name, prw.review_answers(vec![Ok(cards_world())]));
    harness.state_mut().close_pane(Pane::List);
    harness.state_mut().close_pane(Pane::Detail);
    harness.state_mut().focus_pane(Pane::Reviews);
    harness.run_steps(6);
    (harness, seen)
}

#[test]
fn detail_has_stages_which_opens_its_map_by_the_review_key() {
    let (mut harness, seen) = window_over("did-stages.json");
    open(&mut harness, FIRST_ROW);
    press(&mut harness, "Stages");
    assert_eq!(
        seen.lock().unwrap().stages,
        ["review:api#212"],
        "the opened row, by its PR"
    );
    assert!(
        has(&harness, "Close Stages"),
        "the dialog of the map is open"
    );
    assert!(
        has(&harness, "web #78 \u{b7} by Ines Ramos"),
        "whose PR it is"
    );
}

#[test]
fn what_it_did_opens_the_pass_with_its_steps_summary_and_result() {
    let (mut harness, seen) = window_over("did-open.json");
    open(&mut harness, AUTHOR_ROW);
    press(&mut harness, "What it did");
    assert!(has(&harness, "What the review did"));
    for step in ["Lock", "Ticket", "Code", "Find"] {
        harness.get_by_role_and_label(Role::Button, step);
    }
    for words in ["3 steps done", "1 skipped", "26 actions", "2 findings"] {
        assert!(has(&harness, words), "{words}");
    }
    assert!(
        has(&harness, "to take the lock"),
        "it opens on the first step with rows"
    );
    assert_eq!(
        did_reads(&seen),
        ["/api/did?repo=api&pr=209"],
        "the PR's runs are read once, for the picker"
    );
}

#[test]
fn a_press_on_a_step_shows_its_rows_and_a_skipped_one_says_why() {
    let (mut harness, _) = window_over("did-steps.json");
    open(&mut harness, AUTHOR_ROW);
    press(&mut harness, "What it did");
    harness.get_by_role_and_label(Role::Button, "Code").click();
    harness.run_steps(3);
    assert!(has(&harness, "to see the new defaults"));
    assert!(
        !has(&harness, "to take the lock"),
        "only the picked step's rows"
    );
    harness
        .get_by_role_and_label(Role::Button, "Ticket")
        .click();
    harness.run_steps(3);
    assert!(has(&harness, "Skipped: it did nothing here."));
}

#[test]
fn the_arrow_keys_pick_the_step_below_and_above() {
    let (mut harness, _) = window_over("did-arrows.json");
    open(&mut harness, AUTHOR_ROW);
    press(&mut harness, "What it did");
    harness.key_press(Key::ArrowDown);
    harness.run_steps(3);
    assert!(
        has(&harness, "Skipped: it did nothing here."),
        "Ticket is the second step"
    );
    harness.key_press(Key::ArrowUp);
    harness.run_steps(3);
    assert!(has(&harness, "to take the lock"));
}

#[test]
fn the_picker_lists_the_runs_and_a_pick_reads_that_run_and_shows_it() {
    let (mut harness, seen) = window_over("did-picker.json");
    open(&mut harness, AUTHOR_ROW);
    press(&mut harness, "What it did");
    harness
        .get_by_role_and_label(Role::ComboBox, "Pick a run")
        .click();
    harness.run_steps(3);
    harness
        .get_by_label("Sat 09:30 · 41ac0e2 · nothing new")
        .click();
    harness.run_steps(6);
    assert_eq!(
        did_reads(&seen),
        [
            "/api/did?repo=api&pr=209",
            "/api/did?repo=api&pr=209&at=2026-11-21T09:30:00Z"
        ]
    );
    assert!(has(&harness, "nothing new"), "that run's result");
    assert!(has(&harness, "to take the lock"));
}

#[test]
fn a_pass_that_runs_opens_on_its_running_step_and_says_it_is_doing_not_did() {
    let (mut harness, _) = window_over("did-running.json");
    open(&mut harness, RUNNING_ROW);
    press(&mut harness, "What it did");
    assert!(has(&harness, "What the review is doing"));
    assert!(
        has(&harness, "to see how the lock is taken"),
        "it opens on Code, which works"
    );
    harness.get_by_role_and_label(Role::ComboBox, "Pick a run");
}

#[test]
fn close_escape_and_a_press_outside_close_the_panel() {
    let (mut harness, _) = window_over("did-close.json");
    open(&mut harness, AUTHOR_ROW);
    press(&mut harness, "What it did");
    press(&mut harness, "Close What it did");
    assert!(!has(&harness, "What the review did"));
    press(&mut harness, "What it did");
    harness.key_press(Key::Escape);
    harness.run_steps(4);
    assert!(!has(&harness, "What the review did"));
}

const EARLIER: &str = "2026-01-05T10:00:00Z";

#[derive(Default)]
struct Held {
    runs: Mutex<Vec<SyncSender<Result<DidPicker, String>>>>,
    panels: Mutex<Vec<SyncSender<Result<DidPanel, String>>>>,
}

impl Held {
    fn answer(&self, outcome: Result<DidPanel, String>) {
        let sender = self.panels.lock().unwrap().remove(0);
        let _ = sender.send(outcome);
    }

    fn list(&self, picker: DidPicker) {
        let sender = self.runs.lock().unwrap().pop().unwrap();
        let _ = sender.send(Ok(picker));
    }

    fn panels_asked(&self) -> usize {
        self.panels.lock().unwrap().len()
    }
}

impl Prw for Held {
    fn did_runs(&self, _pr: PrKey) -> Receiver<Result<DidPicker, String>> {
        let (send, receive) = sync_channel(1);
        self.runs.lock().unwrap().push(send);
        receive
    }

    fn did_panel(&self, _pr: PrKey, _at: String) -> Receiver<Result<DidPanel, String>> {
        let (send, receive) = sync_channel(1);
        self.panels.lock().unwrap().push(send);
        receive
    }
}

fn running() -> DidPanel {
    DidPanel {
        running: true,
        at: "2026-01-06T08:00:00Z".into(),
        steps: vec![DidStep {
            name: "Code".into(),
            says: "reads the lock".into(),
            ..DidStep::default()
        }],
        ..DidPanel::default()
    }
}

fn earlier() -> DidPanel {
    DidPanel {
        at: EARLIER.into(),
        summary: vec!["nothing new".into()],
        ..DidPanel::default()
    }
}

fn view_over(prw: &Held, panel: DidPanel) -> DidView {
    let pr = PrKey::new("api".parse().unwrap(), PrNumber::new(81));
    DidView::open(prw, &pr, panel)
}

#[test]
fn going_back_to_now_drops_the_earlier_runs_read() {
    let prw = Held::default();
    let mut view = view_over(&prw, running());
    view.choose(&prw, EARLIER);
    view.choose(&prw, NOW);
    prw.answer(Ok(earlier()));
    view.poll(&prw);
    assert_eq!(view.at, NOW, "the last press asked for the running review");
    assert_eq!(view.panel, running(), "the live steps stay shown");
}

#[test]
fn a_failed_earlier_read_after_going_back_to_now_says_nothing() {
    let prw = Held::default();
    let mut view = view_over(&prw, running());
    view.choose(&prw, EARLIER);
    view.choose(&prw, NOW);
    prw.answer(Err("no such run".into()));
    view.poll(&prw);
    assert_eq!(view.failed, None, "a read nobody waits for says nothing");
    assert_eq!(view.at, NOW);
}

#[test]
fn a_pick_of_an_earlier_run_still_shows_it() {
    let prw = Held::default();
    let mut view = view_over(&prw, running());
    view.choose(&prw, EARLIER);
    prw.answer(Ok(earlier()));
    view.poll(&prw);
    assert_eq!(view.at, EARLIER);
    assert_eq!(view.panel, earlier());
}

const ENDED: &str = "2026-01-06T08:09:00Z";
const WITH_FINDINGS: &str = "2026-01-04T10:00:00Z";

fn ended() -> DidPanel {
    DidPanel {
        at: ENDED.into(),
        summary: vec!["read the lock".into()],
        ..DidPanel::default()
    }
}

fn with_findings() -> DidPanel {
    DidPanel {
        at: WITH_FINDINGS.into(),
        summary: vec!["2 findings".into()],
        ..DidPanel::default()
    }
}

fn three_runs() -> DidPicker {
    let run = |at: &str, findings| DidRun {
        at: at.into(),
        findings,
        ..DidRun::default()
    };
    DidPicker {
        runs: vec![run(ENDED, 0), run(EARLIER, 0), run(WITH_FINDINGS, 2)],
        pick: Some(WITH_FINDINGS.into()),
    }
}

#[test]
fn the_earlier_run_you_read_stays_when_the_running_review_ends() {
    let prw = Held::default();
    let mut view = view_over(&prw, running());
    view.choose(&prw, EARLIER);
    prw.answer(Ok(earlier()));
    view.poll(&prw);
    view.follow(&prw, Some(&ended()));
    prw.list(three_runs());
    view.poll(&prw);
    assert_eq!(view.at, EARLIER, "no press asked for another run");
    assert_eq!(view.panel, earlier());
    assert_eq!(
        view.runs,
        three_runs().runs,
        "the picker names the ended run"
    );
    assert_eq!(prw.panels_asked(), 0, "no other run is read");
}

#[test]
fn the_review_you_watch_stays_when_it_ends_with_no_findings() {
    let prw = Held::default();
    let mut view = view_over(&prw, running());
    view.follow(&prw, Some(&ended()));
    prw.list(three_runs());
    view.poll(&prw);
    assert_eq!(prw.panels_asked(), 0, "no older run is read");
    assert_eq!(view.at, ENDED);
    assert_eq!(view.panel, ended());
}

#[test]
fn a_pick_made_just_before_the_review_ends_is_shown() {
    let prw = Held::default();
    let mut view = view_over(&prw, running());
    view.choose(&prw, EARLIER);
    view.follow(&prw, Some(&ended()));
    prw.list(three_runs());
    view.poll(&prw);
    prw.answer(Ok(earlier()));
    view.poll(&prw);
    assert_eq!(view.at, EARLIER, "the press still counts");
    assert_eq!(view.panel, earlier());
}

#[test]
fn a_pick_made_just_after_the_running_review_is_gone_is_shown() {
    let prw = Held::default();
    let mut view = view_over(&prw, running());
    view.follow(&prw, None);
    view.choose(&prw, EARLIER);
    prw.list(three_runs());
    view.poll(&prw);
    prw.answer(Ok(earlier()));
    view.poll(&prw);
    assert_eq!(view.at, EARLIER, "the press still counts");
    assert_eq!(view.panel, earlier());
}

#[test]
fn a_running_review_that_is_gone_gives_way_to_the_proposed_run() {
    let prw = Held::default();
    let mut view = view_over(&prw, running());
    view.follow(&prw, None);
    prw.list(three_runs());
    view.poll(&prw);
    prw.answer(Ok(with_findings()));
    view.poll(&prw);
    assert_eq!(view.at, WITH_FINDINGS, "nothing was left to stay on");
    assert_eq!(view.panel, with_findings());
}

#[test]
fn a_finished_review_opens_on_the_proposed_run() {
    let prw = Held::default();
    let mut view = view_over(&prw, ended());
    prw.list(three_runs());
    view.poll(&prw);
    prw.answer(Ok(with_findings()));
    view.poll(&prw);
    assert_eq!(view.at, WITH_FINDINGS);
    assert_eq!(view.panel, with_findings());
}
