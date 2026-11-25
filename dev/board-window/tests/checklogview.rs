// The Check log under In flight (checklog.rs): it sits in an area of a bounded height that scrolls (the wheel moves it once a
// click selected it), and its text can be selected and copied (the maintainer, 2026-11-22: "check is not selectable/scrollable").
mod common;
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
use prw_dev::reader::suitelog::Failure;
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
        vip: false,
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
        *x = InFlight::Item(Box::new(in_check()))
    });
    r["sessions"]["runner"] = json!([]);
    r
}

/// A log of 3 failures of 6 lines each and the last 30 lines, as the reader gives the most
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
        log: (1..=30).map(|i| format!("log line {i}")).collect(),
        cut: 382,
    }
}

/// The board in its Check with `log` opened under it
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

#[test]
fn a_long_log_stays_in_an_area_of_a_bounded_height() {
    let mut h = showing(long_log());
    let frame = card(&h, CARD).frame;
    assert!(
        frame.height() < 420.0,
        "the part took {} high",
        frame.height()
    );
    picture(&mut h, "check-log-bounded", Some(frame));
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
    h.drag_at(at);
    settle(h);
    h.drop_at(at);
    settle(h);
}

#[test]
fn selected_the_wheel_scrolls_the_log() {
    let mut h = showing(long_log());
    let inside = card(&h, CARD).content.center();
    click(&mut h, inside);
    let first = at_line(&h, "fail 1 line 1").min.y;
    wheel(&mut h, inside, -120.0); // down
    assert!(
        at_line(&h, "fail 1 line 1").min.y < first - 40.0,
        "the log did not move"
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
    h.step(); // the copy is in the output of the frame that took the event, and no later one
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
