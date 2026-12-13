use crate::common;
use common::*;

use eframe::egui::{self, vec2, OutputCommand};
use egui_kittest::kittest::Queryable;
use egui_kittest::Harness;
use prw_dev::checklog::Open;
use prw_dev::reader::checklog::CheckLog;
use prw_dev::reader::flight::{Flight, InFlight};
use prw_dev::reader::items::{Kind, Size};
use prw_dev::reader::runner::State;
use prw_dev::reader::shipping::{Ship, StageState};
use prw_dev::reader::stagelog::Want;
use prw_dev::reader::stages::{Stage, StageName};
use prw_dev::reader::suitelog::{Failure, SuiteLog};
use prw_dev::{Board, Recorder};
use serde_json::{json, Value};

const ITEM: &str = "The oak table is sanded before the elm chairs";
const CARD: &str = "REFACTOR CHECK LOG";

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

fn read_in_check() -> Value {
    let mut r = saved();
    common::runner(&mut r, "refactor", |x| {
        x.running = true;
        x.state = State::Shipping;
        x.paused = None;
        x.building = None;
        x.ship = Some(ship());
    });
    common::flight(&mut r, "refactor", |x| {
        *x = InFlight::Item(Box::new(in_check()));
    });
    r["sessions"]["runner"] = json!([]);
    r
}

fn long_log() -> CheckLog {
    let failed = (1..=3)
        .map(|n| Failure {
            name: format!("prw::tests::the_{n}"),
            lines: (1..=6).map(|i| format!("fail {n} line {i}")).collect(),
        })
        .collect();
    CheckLog {
        steps: vec!["cargo tests".into()],
        step: "cargo tests".into(),
        failed,
        log: (1..=100).map(|i| format!("log line {i}")).collect(),
    }
}

fn showing(log: CheckLog) -> Harness<'static, Board> {
    let mut board = Board::running(read_in_check(), std::sync::Arc::new(Recorder::new()));
    board.check = Some(Open::shown(
        "refactor",
        Want::of(&in_check(), StageName::Check).expect("the check's logs"),
        log,
    ));
    drawn_from(board, WIDE)
}

fn at_line(h: &Harness<'static, Board>, line: &str) -> egui::Rect {
    h.get_by_label(line).rect()
}

fn drag_grip(h: &mut Harness<'static, Board>, label: &str, by: f32) {
    let from = h.get_by_label(label).rect().center();
    h.hover_at(from);
    settle(h);
    h.drag_at(from);
    settle(h);
    h.hover_at(from + vec2(0.0, by));
    settle(h);
    h.drop_at(from + vec2(0.0, by));
    settle(h);
}

#[test]
fn a_long_log_stays_in_an_area_of_a_bounded_height() {
    let mut h = showing(long_log());
    let fail = at_line(&h, "fail 3 line 6");
    let last = at_line(&h, "log line 100");
    let grip = h.get_by_label("Check log height").rect();
    assert!(last.min.y >= fail.max.y, "failures sit above the log box");
    let high = grip.min.y - fail.max.y;
    assert!(
        (400.0..=452.0).contains(&high),
        "the log box is {high} high, expected ~20 rows (440)"
    );
    let frame = card(&h, CARD).frame;
    picture(&mut h, "check-log-bounded", Some(frame));
}

#[test]
fn a_short_log_stays_short() {
    let log = CheckLog {
        steps: vec!["cargo tests".into()],
        step: "cargo tests".into(),
        failed: vec![],
        log: (1..=5).map(|i| format!("log line {i}")).collect(),
    };
    let h = showing(log);
    let first = at_line(&h, "log line 1");
    let grip = h.get_by_label("Check log height").rect();
    let high = grip.min.y - first.min.y;
    assert!(high < 160.0, "a 5-line log box is {high} high");
}

#[test]
fn dragging_the_grip_resizes_and_keeps_the_height() {
    let mut h = showing(long_log());
    let before =
        h.get_by_label("Check log height").rect().min.y - at_line(&h, "fail 3 line 6").max.y;
    drag_grip(&mut h, "Check log height", 80.0);
    let after =
        h.get_by_label("Check log height").rect().min.y - at_line(&h, "fail 3 line 6").max.y;
    assert!(
        (after - before - 80.0).abs() <= 2.0,
        "after drag of 80: {after}, was {before}"
    );
    assert!(
        h.state()
            .log_high
            .get("Check log")
            .is_some_and(|v| (*v - 520.0).abs() <= 2.0),
        "{:?}",
        h.state().log_high
    );
}

#[test]
fn suite_log_uses_the_same_scrollable_resizable_box() {
    let mut board = Board::new(saved());
    board.suite = Some(Ok(SuiteLog {
        tag: "v1.2.3".into(),
        failed: vec![Failure {
            name: "test_a.Built.test_x".into(),
            lines: vec!["suite fail 1".into()],
        }],
        log: (1..=100).map(|i| format!("suite line {i}")).collect(),
    }));
    let mut h = drawn_from(board, WIDE);
    let fail = at_line(&h, "suite fail 1");
    let first = at_line(&h, "suite line 1");
    let grip = h.get_by_label("Suite log height").rect();
    assert!(first.min.y >= fail.max.y, "failures sit above the log box");
    let high = grip.min.y - first.min.y;
    assert!(
        (400.0..=448.0).contains(&high),
        "the suite log box is {high} high"
    );
    drag_grip(&mut h, "Suite log height", 60.0);
    assert!(
        h.state()
            .log_high
            .get("Suite log")
            .is_some_and(|v| (*v - 500.0).abs() <= 2.0),
        "{:?}",
        h.state().log_high
    );

    let mut short = Board::new(saved());
    short.suite = Some(Ok(SuiteLog {
        tag: "v1.2.3".into(),
        failed: vec![],
        log: (1..=5).map(|i| format!("suite line {i}")).collect(),
    }));
    let h = drawn_from(short, WIDE);
    let high = h.get_by_label("Suite log height").rect().min.y - at_line(&h, "suite line 1").min.y;
    assert!(high < 160.0, "a 5-line suite log box is {high} high");
}

#[test]
fn a_long_line_does_not_widen_the_part() {
    let mut log = long_log();
    log.log[0] = "x".repeat(3000);
    let h = showing(log);
    let frame = card(&h, CARD).frame;
    assert!(frame.width() <= WIDE, "the part is {} wide", frame.width());
}

fn wheel(h: &mut Harness<'static, Board>, over: egui::Pos2, by: f32) {
    h.hover_at(over);
    settle(h);
    h.event(egui::Event::MouseWheel {
        unit: egui::MouseWheelUnit::Point,
        delta: vec2(0.0, by),
        modifiers: egui::Modifiers::NONE,
        phase: egui::TouchPhase::Move,
        source: egui::MouseWheelSource::Wheel,
    });
    for _ in 0..12 {
        settle(h);
    }
}

fn click(h: &mut Harness<'static, Board>, at: egui::Pos2) {
    h.hover_at(at);
    settle(h);
    h.event(egui::Event::PointerButton {
        pos: at,
        button: egui::PointerButton::Primary,
        pressed: true,
        modifiers: egui::Modifiers::NONE,
    });
    h.event(egui::Event::PointerButton {
        pos: at,
        button: egui::PointerButton::Primary,
        pressed: false,
        modifiers: egui::Modifiers::NONE,
    });
    settle(h);
}

#[test]
fn selected_the_wheel_scrolls_the_log() {
    let mut h = showing(long_log());
    let inside = at_line(&h, "log line 90").center();
    let outside = at_line(&h, "fail 1 line 1").center();
    click(&mut h, inside);
    assert_eq!(
        h.state().selected.as_deref(),
        Some("Check log"),
        "inside={inside:?} grip={:?} fail={:?}",
        h.get_by_label("Check log height").rect(),
        at_line(&h, "fail 3 line 6")
    );
    let fail_y = at_line(&h, "fail 1 line 1").min.y;
    let line_y = at_line(&h, "log line 90").min.y;
    wheel(&mut h, outside, 120.0);
    assert!(
        ((at_line(&h, "log line 90").min.y - at_line(&h, "fail 1 line 1").min.y)
            - (line_y - fail_y))
            .abs()
            < 1.0,
        "wheel outside the box moved the log"
    );
    let fail_before = at_line(&h, "fail 1 line 1").min.y;
    let line_before = at_line(&h, "log line 90").min.y;
    wheel(&mut h, inside, 120.0);
    assert!(
        (at_line(&h, "fail 1 line 1").min.y - fail_before).abs() < 1.0,
        "the failure line moved"
    );
    let line_after = at_line(&h, "log line 90").min.y;
    assert!(
        line_after > line_before + 40.0,
        "the log did not move: selected={:?} before={line_before} after={line_after}",
        h.state().selected
    );
}

#[test]
fn its_text_is_selected_by_a_drag_and_copied() {
    let mut h = showing(long_log());
    let line = at_line(&h, "fail 1 line 2");
    h.hover_at(line.left_center() + vec2(1.0, 0.0));
    settle(&mut h);
    h.drag_at(line.left_center() + vec2(1.0, 0.0));
    settle(&mut h);
    h.hover_at(line.right_center() - vec2(1.0, 0.0));
    settle(&mut h);
    h.drop_at(line.right_center() - vec2(1.0, 0.0));
    settle(&mut h);
    h.event(egui::Event::Copy);
    h.step();
    let copied = h
        .output()
        .platform_output
        .commands
        .iter()
        .find_map(|c| match c {
            OutputCommand::CopyText(t) => Some(t.clone()),
            _ => None,
        });
    assert_eq!(copied.as_deref(), Some("fail 1 line 2"));
}

#[test]
fn a_click_below_a_short_log_does_not_select_it() {
    let mut log = long_log();
    log.log.truncate(7);
    let mut h = showing(log);
    let line = at_line(&h, "log line 7").center();
    let below = h.get_by_label("Check log height").rect().center() + vec2(0.0, 60.0);
    click(&mut h, below);
    assert_ne!(
        h.state().selected.as_deref(),
        Some("Check log"),
        "a click at {below:?}"
    );
    click(&mut h, line);
    assert_eq!(h.state().selected.as_deref(), Some("Check log"));
}
