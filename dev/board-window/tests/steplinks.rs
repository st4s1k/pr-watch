use crate::common;
use common::*;

use eframe::egui::accesskit::Role;
use egui_kittest::kittest::{By, Queryable};
use egui_kittest::Harness;
use prw_dev::reader::flight::{Flight, InFlight};
use prw_dev::reader::items::{Kind, Size};
use prw_dev::reader::runner::State;
use prw_dev::reader::shipping::{Ship, StageState};
use prw_dev::reader::stages::{Stage, StageName};
use prw_dev::Recorder;
use serde_json::{json, Value};

const ITEM: &str = "The oak table is sanded before the elm chairs";
const PUSH_HOVER: &str = "Pushes the commit to main when the check passes. Nothing to open.";
const LIVE_HOVER: &str = "Done when the runners restart on the new build. Nothing to open.";

fn in_check() -> Flight {
    Flight {
        item: ITEM.into(),
        commit: "3fa91c2".into(),
        pushed: None,
        size: Some(Size::M),
        kind: Some(Kind::Behaviour),
        units: Some(1.1),
        usual: Some(1.0),
        stages: vec![
            Stage::new(
                StageName::Build,
                StageState::Done,
                "38",
                "min",
                "09:52 – 10:30 · ready",
                38.0,
            ),
            Stage::new(
                StageName::Check,
                StageState::Running,
                "46",
                "min",
                "cargo runs · since 10:31",
                1.0,
            )
            .fraction(0.5)
            .step("cargo"),
            Stage::waits(StageName::Push, "after the check", 1.0),
            Stage::waits(StageName::Release, "next patch", 1.0),
        ],
        since: String::new(),
        by: None,
        release_eta: String::new(),
        check_logs: vec![("cargo tests".into(), "sessions/cargo-3fa91c2.log".into())],
        parts: None,
        step: None,
        priority: prw_dev::reader::items::Priority::Medium,
        earlier: String::new(),
        source: None,
        estimate: None,
    }
}

fn ship() -> Ship {
    Ship {
        commit: "3fa91c2".into(),
        title: ITEM.into(),
        check: StageState::Running,
        push: StageState::Waits,
        release: StageState::Waits,
        version: String::new(),
        pushed: None,
        nothing: false,
        shipped_in: None,
        later: false,
        parked: false,
        checked: String::new(),
        step: "cargo".into(),
        secs: Some(46 * 60),
        cut: None,
        wait: String::new(),
    }
}

fn read_in_check(f: Flight) -> Value {
    let mut r = saved();
    common::runner(&mut r, "refactor", |x| {
        x.running = true;
        x.state = State::Shipping;
        x.paused = None;
        x.building = None;
        x.ship = Some(ship());
    });
    common::flight(&mut r, "refactor", |x| *x = InFlight::Item(Box::new(f)));
    r["sessions"]["runner"] = json!([]);
    r
}

fn says(h: &Harness<'static, prw_dev::Board>, words: &str) -> bool {
    h.query_all_by_label(words).next().is_some()
}

fn is_button(h: &Harness<'static, prw_dev::Board>, name: &str) -> bool {
    let frame = card(h, "REFACTOR IN FLIGHT").frame;
    h.query_all(By::new().label(name).role(Role::Button))
        .any(|n| frame.contains(n.rect().center()))
}

#[test]
fn check_is_a_link_and_push_and_live_are_not() {
    let h = running(read_in_check(in_check()), &Recorder::new(), WIDE);
    assert!(is_button(&h, "Check"));
    assert!(!is_button(&h, "Push") && !is_button(&h, "Release") && !is_button(&h, "Live"));
}

#[test]
fn a_check_with_no_log_to_open_is_not_a_link() {
    let mut f = in_check();
    f.check_logs = vec![];
    let h = running(read_in_check(f), &Recorder::new(), WIDE);
    assert!(!is_button(&h, "Check"));
}

#[test]
fn a_press_on_check_opens_its_log_and_close_log_shuts_it() {
    let rec = Recorder::new();
    let mut h = running(read_in_check(in_check()), &rec, WIDE);
    click_in(&mut h, "REFACTOR IN FLIGHT", "Check");
    for _ in 0..50 {
        settle(&mut h);
        if says(&h, "log removed") {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    assert!(says(&h, "Check log"));
    assert!(says(&h, "log removed"), "no tools folder: its file is gone");
    assert!(rec.calls().is_empty(), "opening a log runs no command");
    h.query_all(By::new().label("Close log").role(Role::Button))
        .next()
        .expect("Close log")
        .click();
    settle(&mut h);
    assert!(!says(&h, "Check log"));
}

#[test]
fn push_and_live_say_on_hover_that_they_open_nothing() {
    let mut f = in_check();
    f.stages[3] = Stage::waits(StageName::Live, "after the restart", 1.0);
    let mut h = running(read_in_check(f), &Recorder::new(), WIDE);
    for (name, words) in [("Push", PUSH_HOVER), ("Live", LIVE_HOVER)] {
        let frame = card(&h, "REFACTOR IN FLIGHT").frame;
        let at = h
            .query_all_by_label(name)
            .map(|n| n.rect())
            .find(|r| frame.contains(r.center()))
            .expect(name)
            .center();
        h.hover_at(at);
        settle(&mut h);
        settle(&mut h);
        assert!(says(&h, words), "{name}'s hover");
    }
}

#[test]
fn a_second_press_on_check_shuts_the_log() {
    let mut h = running(read_in_check(in_check()), &Recorder::new(), WIDE);
    click_in(&mut h, "REFACTOR IN FLIGHT", "Check");
    assert!(h.state().stage_open("refactor", StageName::Check));
    click_in(&mut h, "REFACTOR IN FLIGHT", "Check");
    assert!(!h.state().stage_open("refactor", StageName::Check));
}

fn with_plan(plan: Stage) -> Value {
    let mut f = in_check();
    f.stages.insert(0, plan);
    read_in_check(f)
}

#[test]
fn a_press_on_plan_opens_its_session_and_a_reused_plan_is_no_link() {
    let done = Stage::new(
        StageName::Plan,
        StageState::Done,
        "12",
        "min",
        "09:40 – 09:52",
        12.0,
    )
    .session("sid-plan");
    let mut h = running(with_plan(done), &Recorder::new(), WIDE);
    assert!(is_button(&h, "Plan"));
    click_in(&mut h, "REFACTOR IN FLIGHT", "Plan");
    assert!(h.state().stage_open("refactor", StageName::Plan));
    let reused = Stage::new(
        StageName::Plan,
        StageState::Done,
        "✓",
        "",
        "reused the plan",
        1.0,
    );
    let h = running(with_plan(reused), &Recorder::new(), WIDE);
    assert!(!is_button(&h, "Plan"));
}
