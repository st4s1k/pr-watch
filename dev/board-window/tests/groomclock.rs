use crate::common;
use common::{running, saved, Tools, H, WIDE};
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

const RULE: &str = "after an add · DECISIONS news · weekly";

#[test]
fn next_run_is_the_rule_with_no_clock_time() {
    let s = state(
        "2026-11-06T02:32:00",
        "2026-11-06T02:32:00",
        "2026-11-02T08:00:00",
    );
    let (last, next, _) = JobClock::groom_words(&s, &local("2026-11-06T14:00:00").unwrap());
    assert_eq!((last.as_str(), next.as_str()), ("02:32", RULE));
}

#[test]
fn no_sweep_yet_says_so() {
    let (last, next, tip) =
        JobClock::groom_words(&json!({}), &local("2026-11-06T14:00:00").unwrap());
    assert_eq!((last.as_str(), next.as_str()), ("not yet", RULE));
    assert!(tip.contains("Last weekly sweep: none yet"), "{tip}");
}

#[test]
fn the_hover_has_the_rule_the_code_check_and_the_last_weekly_sweep() {
    let s = state(
        "2026-11-06T02:32:00",
        "2026-11-05T21:05:00",
        "2026-11-02T08:00:00",
    );
    let (_, _, tip) = JobClock::groom_words(&s, &local("2026-11-06T14:00:00").unwrap());
    assert_eq!(tip.lines().next(), Some(RULE), "{tip}");
    assert!(
        tip.contains("Code check: every hour, and at once when the queue changes."),
        "{tip}"
    );
    assert!(tip.contains("Last code check: 02:32."), "{tip}");
    assert!(tip.contains("Last weekly sweep: Mon 08:00."), "{tip}");
}

#[test]
fn a_sweep_session_in_tmux_makes_it_running() {
    let t = Tools::new("clock-running");
    t.file(
        "state/groom-check.json",
        &state(
            "2026-11-06T02:32:00",
            "2026-11-06T02:32:00",
            "2026-11-02T08:00:00",
        )
        .to_string(),
    );
    let read = |panes: Vec<(String, String)>| {
        let mut r = json!({});
        let at = Moment {
            panes: Ok(panes),
            ..Moment::made_up(t.path(), t.path())
        };
        at.overlay(&mut Kept::default(), &mut r);
        let jobs: Vec<Job> = serde_json::from_value(r["jobs"].clone()).unwrap();
        jobs.into_iter().find(|j| j.key == "groom").unwrap()
    };
    assert!(!read(vec![("pr-watch-queue".into(), "1".into())]).running);
    let on = read(vec![("pr-watch-groom-sweep".into(), "7".into())]);
    assert!(on.running);
    assert!(!on.last.is_empty(), "{}", on.last);
    let clock = JobClock::groom(
        &mut Kept::default(),
        t.path(),
        &local("2026-11-06T02:50:00").unwrap(),
        &[("pr-watch-groom-sweep".into(), "7".into())],
    );
    assert_eq!(
        (clock.last.as_str(), clock.running, clock.why.clone()),
        ("02:32", true, None)
    );
    assert_eq!(clock.next, RULE);
}

fn with_clock(running: bool) -> Value {
    let mut r = saved();
    let mut jobs = prw_dev::snapshot::Snapshot::of(&r).jobs.as_ref().clone();
    if let Some(j) = jobs.iter_mut().find(|j| j.key == "groom") {
        j.last = "02:32".into();
        j.next = "≤03:32".into();
        j.tip = "the hover".into();
        j.running = running;
        j.state = if running {
            "Running".into()
        } else {
            "Idle".into()
        };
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
    press_groom_run_now(&mut h);
    common::wait_for(&mut h, &rec, 1);
    assert_eq!(rec.calls(), ["groom-check start"]);
}

fn groom_run_now(h: &H) -> egui_kittest::Node<'_> {
    let groom = common::row(h, "JOBS", "Groom");
    h.query_all(By::new().label("Run now").role(Role::Button))
        .find(|n| groom.contains(n.rect().center()))
        .expect("no Run now in the Groom row")
}

fn press_groom_run_now(h: &mut H) {
    groom_run_now(h).click();
    common::settle(h);
}

#[test]
fn while_a_sweep_runs_the_button_is_greyed_says_running_and_starts_nothing() {
    let rec = Recorder::new();
    let mut h = running(with_clock(true), &rec, WIDE);
    assert!(groom_run_now(&h).accesskit_node().is_disabled());
    let at = groom_run_now(&h).rect().center();
    h.hover_at(at);
    common::settle(&mut h);
    common::settle(&mut h);
    h.get_by_label_contains("A sweep runs now");
    groom_run_now(&h).click();
    h.run();
    assert_eq!(rec.calls(), Vec::<String>::new());
}

#[test]
fn a_press_greys_the_button_at_once_so_it_cannot_start_a_second() {
    let rec = Recorder::new();
    let mut h = running(with_clock(false), &rec, WIDE);
    press_groom_run_now(&mut h);
    assert!(groom_run_now(&h).accesskit_node().is_disabled());
}

fn log_with(sweep: &str) -> String {
    format!("2026-11-08 12:00 [tools]   groom session: READY groom · 2.42 M units (17 replies) · opus\n{sweep}\n2026-11-08 12:40 [tools] other\n")
}

#[test]
fn the_last_run_is_the_last_sweep() {
    let log =
        log_with("2026-11-08 12:32 [tools] groom: 0 to later · 0 deleted · 2 folded: a (x); b (y)");
    let got = JobClock::last_sweep(&log, &local("2026-11-08T13:00:00").unwrap());
    assert_eq!(
        got,
        Some((
            secs("2026-11-08T12:32:00"),
            "12:32 sweep · moved 0 · folded 2 · 2.42 M units".to_string()
        ))
    );
}

#[test]
fn moved_adds_later_queued_deleted_cut() {
    let log = log_with("2026-11-08 12:32 [tools] groom: 2 to later · 1 to queued: t (r · 3 deleted) · 4 deleted · 5 cut · 1 folded: a");
    let (_, got) = JobClock::last_sweep(&log, &local("2026-11-08T13:00:00").unwrap()).unwrap();
    assert!(got.starts_with("12:32 sweep · moved 12 · "), "{got}");
}

#[test]
fn no_sweep_line_keeps_the_last_sweep_time() {
    assert_eq!(
        JobClock::last_sweep(
            "2026-11-08 12:32 [tools] groom: 2 added to the tools' queue",
            &local("2026-11-08T13:00:00").unwrap()
        ),
        None
    );
    let t = Tools::new("clock-nosweep");
    t.file(
        "state/groom-check.json",
        &state(
            "2026-11-08T02:32:00",
            "2026-11-08T02:32:00",
            "2026-11-02T08:00:00",
        )
        .to_string(),
    );
    let clock = JobClock::groom(
        &mut Kept::default(),
        t.path(),
        &local("2026-11-08T02:50:00").unwrap(),
        &[],
    );
    assert_eq!(clock.last, "02:32");
}

fn clock_with_last(last: Value, sweep: &str, name: &str) -> JobClock {
    let t = Tools::new(name);
    let mut record = state(
        "2026-11-08T12:00:00",
        "2026-11-08T12:00:00",
        "2026-11-02T08:00:00",
    );
    record["last"] = last;
    t.file("state/groom-check.json", &record.to_string());
    t.file("state/queue.log", &format!("{sweep}\n"));
    JobClock::groom(
        &mut Kept::default(),
        t.path(),
        &local("2026-11-08T19:00:00").unwrap(),
        &[],
    )
}

fn last_at(at: &str, line: &str) -> Value {
    json!({"at": secs(at), "line": line})
}

#[test]
fn the_groom_row_shows_its_last_move() {
    use prw_dev::reader::jobclock::LastTone;
    let moved = clock_with_last(
        last_at("2026-11-08T18:40:00", "groom moved: A: later → queued"),
        "",
        "clock-last-moved",
    );
    assert_eq!(moved.last, "Moved A: later → queued · 18:40");
    assert_eq!(moved.last_tone, LastTone::Plain);
    let started = clock_with_last(
        last_at(
            "2026-11-08T18:52:00",
            "groom started: tmux-x: its lane holds 5 items",
        ),
        "",
        "clock-last-started",
    );
    assert_eq!(
        started.last,
        "Started tmux-x: its lane holds 5 items · 18:52"
    );
    let failed = clock_with_last(
        last_at(
            "2026-11-08T18:52:00",
            "groom could not: start-tools: stopped",
        ),
        "",
        "clock-last-failed",
    );
    assert_eq!(failed.last, "Could not: start-tools: stopped · 18:52");
    assert_eq!(failed.last_tone, LastTone::Bad);
    assert_eq!(failed.next, "at the next look");
}

#[test]
fn a_newer_sweep_wins_over_an_older_last_move() {
    let log = "2026-11-08 18:50 [tools] groom: 2 to later · 0 deleted";
    let clock = clock_with_last(
        last_at("2026-11-08T18:40:00", "groom moved: A: later → queued"),
        log,
        "clock-last-newer",
    );
    assert!(clock.last.starts_with("18:50 sweep"), "{}", clock.last);
}
