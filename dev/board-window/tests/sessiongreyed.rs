// Session is on only while a runner session of its lane runs; else greyed with its reason on hover. Clean up is greyed
// while nothing is idle. A greyed press adds no note and runs nothing.
mod common;
use common::saved;

use common::*;
use eframe::egui::{accesskit::Role, Rect};
use egui_kittest::kittest::{By, NodeT, Queryable};
use egui_kittest::Harness;
use prw_dev::reader::building::{Building, Session};
use prw_dev::reader::flight::{Flight, InFlight};
use prw_dev::reader::items::{Kind, Size};
use prw_dev::reader::runner::State;
use prw_dev::reader::sessions::{Cost, On, RunnerSession, RunsOn, Sessions};
use prw_dev::reader::shipping::{Ship, StageState};
use prw_dev::reader::stages::{self, Stage, StageName};
use prw_dev::Board;
use prw_dev::Recorder;
use serde_json::{from_value, json, Value};
use std::result::Result;

const RUST_ITEM: &str =
    "Rust parity: the pull request list sorts its rows the way the old app does";
/// The Tools lane's item
const TOOLS_ITEM: &str = "The queue runner writes each step to its log with the time it began";

fn rust_session(minutes: u64) -> RunnerSession {
    RunnerSession {
        label: "build".into(),
        pid: "91422".into(),
        minutes,
        lane: "refactor".into(),
        cost: Ok(Cost::Units(0.4)),
        runs_on: Ok(RunsOn {
            on: On::Claude,
            model: "Opus 5.5".into(),
            effort: "high".into(),
            out_till: None,
            review: None,
        }),
        step: String::new(),
        step_words: String::new(),
        step_at: None,
        live: Default::default(),
    }
}

/// The Refactor lane's item in its Check: cargo runs, 46 minutes, no Claude session
fn rust_in_check() -> Flight {
    Flight {
        item: RUST_ITEM.into(),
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
            Stage::waits(StageName::Release, "after the push", 8.0),
        ],
        since: "09:52".into(),
        by: None,
        release_eta: String::new(),
        check_logs: vec![],
        parts: None,
        step: None,
        vip: false,
    }
}

/// The same item in its Build: its session runs, 12 minutes
fn rust_in_build() -> Flight {
    let mut all = vec![stages::building(12, 12 * 60 + 20, 38.0, "10:30")];
    all.extend(stages::to_come(1.0, 8.0));
    Flight {
        item: RUST_ITEM.into(),
        commit: String::new(),
        pushed: None,
        size: Some(Size::M),
        kind: Some(Kind::Behaviour),
        units: Some(0.4),
        usual: Some(1.0),
        stages: all,
        since: "09:52".into(),
        by: None,
        release_eta: "10:40".into(),
        check_logs: vec![],
        parts: None,
        step: None,
        vip: false,
    }
}

fn rust_ship() -> Ship {
    Ship {
        commit: "3fa91c2".into(),
        title: RUST_ITEM.into(),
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
    }
}

/// The saved read with the Refactor runner in its Check: shipping, no session
fn read_rust_in_check() -> Value {
    let mut r = saved();
    common::runner(&mut r, "refactor", |x| {
        x.running = true;
        x.state = State::Shipping;
        x.paused = None;
        x.building = None;
        x.ship = Some(rust_ship());
    });
    common::flight(&mut r, "refactor", |f| *f = InFlight::Item(rust_in_check()));
    r["sessions"]["runner"] = json!([]);
    r
}

/// The saved read with the Refactor runner in its Build: its session runs
fn read_rust_in_build() -> Value {
    let mut r = saved();
    common::runner(&mut r, "refactor", |x| {
        x.running = true;
        x.state = State::Building;
        x.paused = None;
        x.ship = None;
        x.building = Some(Building {
            item: RUST_ITEM.into(),
            minutes: 12,
            seconds: 740,
            ran: 12,
            stage: Session::Build,
            label: "build".into(),
            pid: "91422".into(),
            cost: Ok(Cost::Units(0.4)),
            note: String::new(),
        });
    });
    common::flight(&mut r, "refactor", |f| *f = InFlight::Item(rust_in_build()));
    r["sessions"]["runner"] = json!([rust_session(12)]);
    r
}

/// The pointer on `at`, until its tooltip is open
fn point_at(h: &mut Harness<'static, Board>, at: eframe::egui::Pos2) {
    h.hover_at(at);
    settle(h);
    settle(h);
}

fn says(h: &Harness<'static, Board>, words: &str) -> bool {
    h.query_all_by_label(words).next().is_some()
}

/// Whether the card has a button named `name`
fn has_in(h: &Harness<'static, Board>, frame: Rect, name: &str) -> bool {
    h.query_all(By::new().label(name).role(Role::Button))
        .any(|n| frame.contains(n.rect().center()))
}

#[test]
fn in_check_the_build_stage_is_a_plain_label() {
    let rec = Recorder::new();
    let h = running(read_rust_in_check(), &rec, WIDE);
    let frame = card(&h, "REFACTOR IN FLIGHT").frame;
    assert!(
        !has_in(&h, frame, "Build"),
        "no session runs in Check: nothing to open"
    );
    assert!(
        !has_in(&h, frame, "Session"),
        "the title has no Session button: the Build stage is it"
    );
    assert!(has_in(&h, frame, "Pause runner"));
}

/// The Check read, whose finished Build names its session
fn read_rust_in_check_with_build_session() -> Value {
    let mut r = read_rust_in_check();
    common::flight(&mut r, "refactor", |f| {
        if let InFlight::Item(f) = f {
            f.stages[0] = f.stages[0].clone().session("sid-build-1");
        }
    });
    r
}

#[test]
fn in_check_a_finished_build_that_names_its_session_opens_its_steps() {
    let rec = Recorder::new();
    let mut h = running(read_rust_in_check_with_build_session(), &rec, WIDE);
    let frame = card(&h, "REFACTOR IN FLIGHT").frame;
    assert!(has_in(&h, frame, "Build"), "the build left steps to read");
    click_in(&mut h, "REFACTOR IN FLIGHT", "Build");
    assert!(rec.calls().is_empty(), "Build runs no command");
    let session = h
        .state()
        .session
        .as_ref()
        .map(|s| (s.at.clone(), s.label.clone()));
    assert_eq!(session, Some(("refactor".to_string(), "build".to_string())));
}

#[test]
fn in_check_the_review_session_that_runs_is_not_what_build_opens() {
    let mut r = read_rust_in_check_with_build_session();
    r["sessions"]["runner"] = json!([RunnerSession {
        label: "review".into(),
        ..rust_session(3)
    }]);
    let mut h = running(r, &Recorder::new(), WIDE);
    click_in(&mut h, "REFACTOR IN FLIGHT", "Build");
    let session = h.state().session.as_ref().map(|s| s.label.clone());
    assert_eq!(
        session,
        Some("build".to_string()),
        "the finished build's steps, not the review's"
    );
}

#[test]
fn in_build_the_build_stage_opens_the_session_steps() {
    let rec = Recorder::new();
    let mut h = running(read_rust_in_build(), &rec, WIDE);
    let frame = card(&h, "REFACTOR IN FLIGHT").frame;
    assert!(
        !has_in(&h, frame, "Session"),
        "the title has no Session button: the Build stage is it"
    );
    click_in(&mut h, "REFACTOR IN FLIGHT", "Build");
    assert!(rec.calls().is_empty(), "Build runs no command");
    let session = h
        .state()
        .session
        .as_ref()
        .map(|s| (s.at.clone(), s.label.clone()));
    assert_eq!(session, Some(("refactor".to_string(), "build".to_string())));
}

#[test]
fn tools_row_in_check_is_greyed() {
    let mut r = saved();
    common::item(&mut r, "tools", |f| {
        f.stages = vec![
            Stage::new(
                StageName::Build,
                StageState::Done,
                "14",
                "min",
                "built",
                6.0,
            ),
            Stage::new(
                StageName::Check,
                StageState::Running,
                "9",
                "min",
                "tests",
                2.0,
            )
            .fraction(0.5),
            Stage::waits(StageName::Merge, "onto main", 1.0),
            Stage::waits(StageName::Live, "after the restart", 1.0),
        ];
    });
    common::runner(&mut r, "tools", |x| {
        x.running = true;
        x.state = State::Building;
        x.paused = None;
    });
    r["sessions"]["runner"] = json!([]);
    let mut h = running(r, &Recorder::new(), WIDE);
    let frame = card(&h, "RUNNERS").frame;
    let rect = h
        .query_all(By::new().label("Session").role(Role::Button))
        .filter(|n| frame.contains(n.rect().center()))
        .nth(3)
        .map(|n| (n.rect(), n.accesskit_node().is_disabled()))
        .expect("the Tools row's Session");
    assert!(rect.1);
    point_at(&mut h, rect.0.center());
    assert!(says(&h, "No session runs in Check."));
}

#[test]
fn clean_up_is_greyed_while_nothing_is_idle() {
    let rec = Recorder::new();
    let mut h = running(saved(), &rec, WIDE);
    fold(&mut h, "Sessions");
    let n = h.get_by_label("Clean up");
    assert!(n.accesskit_node().is_disabled());
    let at = n.rect().center();
    point_at(&mut h, at);
    assert!(says(&h, "No idle session to clean up."));
    h.get_by_label("Clean up").click();
    settle(&mut h);
    assert!(rec.calls().is_empty());
    assert!(h.state().failed.is_empty());
}

#[test]
fn a_failed_ps_says_its_error() {
    let mut r = saved();
    r["sessions"] = json!(Sessions {
        ps: Some("ps: exit 1".into()),
        bad: vec!["Sessions: ps: exit 1".into()],
        ..Sessions::default()
    });
    for lane in ["queue", "bugs", "testfix", "tools", "refactor"] {
        r["runners"][lane] = json!(Err::<prw_dev::reader::runner::Runner, String>(
            "ps: exit 1".into()
        ));
    }
    let mut h = running(r, &Recorder::new(), WIDE);
    let runners = card(&h, "RUNNERS").frame;
    let row = h
        .query_all(By::new().label("Session").role(Role::Button))
        .filter(|n| runners.contains(n.rect().center()))
        .nth(3)
        .map(|n| (n.rect(), n.accesskit_node().is_disabled()))
        .expect("the Tools row's Session");
    assert!(row.1);
    point_at(&mut h, row.0.center());
    assert!(says(&h, "ps: exit 1"));
    assert!(!h
        .query_all_by_label_contains("No session runs")
        .next()
        .is_some());
}

/// The Refactor runner's build session runs on Antigravity
fn read_rust_in_build_on_antigravity() -> Value {
    let mut r = read_rust_in_build();
    let mut agy = rust_session(12);
    agy.runs_on = Ok(RunsOn {
        on: On::Antigravity,
        model: "Gemini 4 Neon".into(),
        effort: String::new(),
        out_till: None,
        review: None,
    });
    r["sessions"]["runner"] = json!([agy]);
    r
}

#[test]
fn an_antigravity_build_opens_its_steps_from_the_build_stage() {
    let rec = Recorder::new();
    let mut h = running(read_rust_in_build_on_antigravity(), &rec, WIDE);
    let frame = card(&h, "REFACTOR IN FLIGHT").frame;
    assert!(
        has_in(&h, frame, "Build"),
        "the Build stage is a button while an Antigravity session builds"
    );
    click_in(&mut h, "REFACTOR IN FLIGHT", "Build");
    assert!(rec.calls().is_empty(), "Build runs no command");
    let session = h
        .state()
        .session
        .as_ref()
        .map(|s| (s.at.clone(), s.label.clone()));
    assert_eq!(session, Some(("refactor".to_string(), "build".to_string())));
}

#[test]
fn an_antigravity_session_has_its_runner_row_session_button_on() {
    let mut h = running(read_rust_in_build_on_antigravity(), &Recorder::new(), WIDE);
    let runners = card(&h, "RUNNERS").frame;
    let off = h
        .query_all(By::new().label("Session").role(Role::Button))
        .filter(|n| runners.contains(n.rect().center()))
        .nth(4)
        .map(|n| n.accesskit_node().is_disabled())
        .expect("the Refactor row's Session");
    assert!(!off, "an Antigravity session shows its steps too");
}
