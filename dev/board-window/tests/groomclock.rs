// The Groom job's clock: when its last model sweep began and when the next is due (its When line, then the groom's own rule as text),
// the code check and the weekly sweep in the hover, and the Run now button that starts the model sweep now (greyed "Running"
// while its tmux session lives).
mod common;
use common::{click, running, saved, Tools, WIDE};
use eframe::egui::accesskit::Role;
use egui_kittest::kittest::{By, NodeT, Queryable};
use prw_dev::reader::jobclock::JobClock;
use prw_dev::reader::jobrows::Job;
use prw_dev::reader::moment::local;
use prw_dev::reader::{Kept, Moment};
use prw_dev::Recorder;
use serde_json::{json, Value};

fn secs(t: &str) -> i64 {
    local(t).unwrap().timestamp().as_second()
}

fn state(at: &str, daily: &str, full: &str) -> Value {
    json!({"at": secs(at), "daily": secs(daily), "full": secs(full)})
}

const LINE: &str = "15 12 * * *";

#[test]
fn it_says_when_the_last_sweep_began_and_when_the_next_is_due() {
    let s = state("2026-11-06T02:32:00", "2026-11-06T02:32:00", "2026-11-02T08:00:00");
    let (last, next, _) = JobClock::groom_words(&s, LINE, &local("2026-11-06T02:50:00").unwrap());
    assert_eq!(last, "02:32");
    assert!(next.starts_with("12:15 · "), "{next}");
    assert!(next.ends_with(" · if DECISIONS changed, or a week since the full sweep"), "{next}");
}

#[test]
fn a_time_missed_runs_at_the_watchdogs_next_look() {
    let s = state("2026-11-06T02:32:00", "2026-11-06T02:32:00", "2026-11-02T08:00:00");
    let (last, next, _) = JobClock::groom_words(&s, LINE, &local("2026-11-06T14:00:00").unwrap());
    assert_eq!((last.as_str(), next.as_str()), ("02:32", "at the next look · if DECISIONS changed, or a week since the full sweep"));
}

#[test]
fn no_sweep_yet_says_so() {
    let (last, next, tip) = JobClock::groom_words(&json!({}), LINE, &local("2026-11-06T14:00:00").unwrap());
    assert_eq!((last.as_str(), next.starts_with("at the next look")), ("not yet", true));
    assert!(tip.contains("Last weekly sweep: none yet"), "{tip}");
}

#[test]
fn an_empty_line_says_off_and_no_rule() {
    let (_, next, _) = JobClock::groom_words(&json!({}), "", &local("2026-11-06T14:00:00").unwrap());
    assert_eq!(next, "Off");
}

#[test]
fn the_hover_has_the_code_check_and_the_last_weekly_sweep_and_no_rule() {
    let s = state("2026-11-06T02:32:00", "2026-11-05T21:05:00", "2026-11-02T08:00:00");
    let (_, _, tip) = JobClock::groom_words(&s, LINE, &local("2026-11-06T14:00:00").unwrap());
    assert!(tip.contains("Code check: every hour, and at once when the queue changes."), "{tip}");
    assert!(tip.contains("Last code check: 02:32."), "{tip}");
    assert!(tip.contains("Last weekly sweep: Mon 08:00."), "{tip}");
    assert!(!tip.contains("Next daily") && !tip.contains("Next weekly"), "the Next run says it: {tip}");
}

#[test]
fn a_sweep_session_in_tmux_makes_it_running() {
    let t = Tools::new("clock-running");
    t.file("state/groom-check.json", &state("2026-11-06T02:32:00", "2026-11-06T02:32:00", "2026-11-02T08:00:00").to_string());
    let read = |panes: Vec<(String, String)>| {
        let mut r = json!({});
        let at = Moment { panes, ..Moment::made_up(t.path(), t.path()) };
        at.overlay(&mut Kept::default(), &mut r);
        let jobs: Vec<Job> = serde_json::from_value(r["jobs"].clone()).unwrap();
        jobs.into_iter().find(|j| j.key == "groom").unwrap()
    };
    assert!(!read(vec![("pr-watch-queue".into(), "1".into())]).running);
    let on = read(vec![("pr-watch-groom-sweep".into(), "7".into())]);
    assert!(on.running);
    assert!(!on.last.is_empty(), "{}", on.last);
    let clock = JobClock::groom(&mut Kept::default(), t.path(), &local("2026-11-06T02:50:00").unwrap(), &[("pr-watch-groom-sweep".into(), "7".into())]);
    assert_eq!((clock.last.as_str(), clock.running, clock.why.clone()), ("02:32", true, None));
    assert!(clock.next.starts_with("12:15 · "), "{}", clock.next);
}

fn with_clock(running: bool) -> Value {
    let mut r = saved();
    let mut jobs = prw_dev::read::jobs(&r);
    if let Some(j) = jobs.iter_mut().find(|j| j.key == "groom") {
        j.last = "02:32".into();
        j.next = "≤03:32".into();
        j.tip = "the hover".into();
        j.running = running;
        j.state = if running { "Running".into() } else { "Idle".into() };
    }
    r["jobs"] = json!(jobs);
    r
}

#[test]
fn the_row_shows_the_clock_and_a_run_button_that_starts_the_sweep() {
    let rec = Recorder::new();
    let mut h = running(with_clock(false), &rec, WIDE);
    h.get_by_label("02:32");
    h.get_by_label("≤03:32");
    click(&mut h, "Run now", 0);
    common::wait_for(&mut h, &rec, 1);
    assert_eq!(rec.calls(), ["groom-check start"]);
}

/// The Groom row's Run now: the board's first
fn groom_run_now<'a>(h: &'a egui_kittest::Harness<'static, prw_dev::Board>) -> egui_kittest::Node<'a> {
    h.query_all(By::new().label("Run now").role(Role::Button)).next().expect("no Run now")
}

#[test]
fn while_a_sweep_runs_the_button_is_greyed_says_running_and_starts_nothing() {
    let rec = Recorder::new();
    let mut h = running(with_clock(true), &rec, WIDE);
    assert_eq!(h.query_all_by_label("Run now").count(), 8, "Run now stays on every row");
    assert!(groom_run_now(&h).accesskit_node().is_disabled());
    let at = groom_run_now(&h).rect().center();
    h.hover_at(at);
    common::settle(&mut h);
    common::settle(&mut h);
    h.get_by_label_contains("A sweep runs now");
    groom_run_now(&h).click();
    h.run();
    assert!(rec.calls().is_empty());
}

#[test]
fn a_press_greys_the_button_at_once_so_it_cannot_start_a_second() {
    let rec = Recorder::new();
    let mut h = running(with_clock(false), &rec, WIDE);
    click(&mut h, "Run now", 0);
    assert!(groom_run_now(&h).accesskit_node().is_disabled());
}

fn log_with(sweep: &str) -> String {
    format!("2026-11-08 12:00 [tools]   groom session: READY groom · 2.42 M units (17 replies) · opus\n{sweep}\n2026-11-08 12:40 [tools] other\n")
}

#[test]
fn the_last_run_is_the_last_sweep() {
    let log = log_with("2026-11-08 12:32 [tools] groom: 0 to later · 0 deleted · 2 folded: a (x); b (y)");
    let got = JobClock::last_sweep(&log, &local("2026-11-08T13:00:00").unwrap());
    assert_eq!(got.as_deref(), Some("12:32 sweep · moved 0 · folded 2 · 2.42 M units"));
}

#[test]
fn moved_adds_later_queued_deleted_cut() {
    let log = log_with("2026-11-08 12:32 [tools] groom: 2 to later · 1 to queued: t (r · 3 deleted) · 4 deleted · 5 cut · 1 folded: a");
    let got = JobClock::last_sweep(&log, &local("2026-11-08T13:00:00").unwrap()).unwrap();
    assert!(got.starts_with("12:32 sweep · moved 12 · "), "{got}");
}

#[test]
fn no_sweep_line_keeps_the_last_sweep_time() {
    assert_eq!(JobClock::last_sweep("2026-11-08 12:32 [tools] groom: 2 added to the tools' queue", &local("2026-11-08T13:00:00").unwrap()), None);
    let t = Tools::new("clock-nosweep");
    t.file("state/groom-check.json", &state("2026-11-08T02:32:00", "2026-11-08T02:32:00", "2026-11-02T08:00:00").to_string());
    let clock = JobClock::groom(&mut Kept::default(), t.path(), &local("2026-11-08T02:50:00").unwrap(), &[]);
    assert_eq!(clock.last, "02:32");
}
