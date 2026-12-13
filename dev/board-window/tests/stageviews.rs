use crate::common;
use common::*;

use eframe::egui::{
    accesskit::{Role, Toggled},
    Rect,
};
use egui_kittest::kittest::{By, NodeT, Queryable};
use egui_kittest::Harness;
use prw_dev::reader::flight::{Flight, InFlight};
use prw_dev::reader::items::{Kind, Size};
use prw_dev::reader::runner::State;
use prw_dev::reader::runners::Releasing;
use prw_dev::reader::shipping::{Ship, StageState};
use prw_dev::reader::stagelog::Opens;
use prw_dev::reader::stages::{Stage, StageName};
use prw_dev::{Board, Recorder};
use serde_json::{json, Value};
use std::time::{Duration, Instant};

const ITEM: &str = "The oak table is sanded before the elm chairs";
const CARD: &str = "REFACTOR IN FLIGHT";
const CHECKED: &str = "2026-11-24 15:50   3fa91c2 passes cargo tests";

const QUEUE: &str = "\
2026-11-24 09:00   3fa91c2 replayed over main: 0000000
2026-11-24 15:50   3fa91c2 passes cargo tests
2026-11-24 16:00   3fa91c2 replayed over main: 97a105c
2026-11-24 16:01   push failed (GitHub not reachable?): trying again every 1 min
2026-11-24 16:39   waits for the runner's push of 3fa91c2 (since 16:00), then cuts main's head as the next release
2026-11-24 16:45   2bd73ab replayed over main: 54e4549
2026-11-24 17:18   pushed 97a105c to main
2026-11-24 17:24   release suite again on 97a105c: the full suite on main's head
2026-11-24 17:24   waits for the tests runner's cargo tests of a09bd4f (since 17:16), then runs the release suite of 97a105c
";

fn ship(push: StageState, release: StageState, cut: Option<Releasing>) -> Ship {
    Ship {
        commit: "3fa91c2".into(),
        title: ITEM.into(),
        check: StageState::Done,
        push,
        release,
        version: cut.as_ref().map_or(String::new(), |c| c.version.clone()),
        pushed: (push == StageState::Done).then(|| "97a105c".to_string()),
        nothing: false,
        shipped_in: None,
        later: false,
        parked: false,
        checked: CHECKED.into(),
        step: String::new(),
        secs: None,
        cut,
        wait: String::new(),
    }
}

fn cut() -> Releasing {
    Releasing {
        version: "v1.391.0".into(),
        minutes: 7,
        seconds: 7 * 60,
    }
}

fn queue_lines() -> Vec<String> {
    QUEUE.lines().map(String::from).collect()
}

fn flight(push: StageState, release: StageState) -> Flight {
    let cutting = (release == StageState::Running).then(cut);
    let ship = ship(push, release, cutting.clone());
    let push_stage = Stage::new(StageName::Push, push, "17:18", "", "to main", 1.0);
    let release_stage = Stage::new(
        StageName::Release,
        release,
        "7",
        "of ~76 min",
        "v1.391.0 · being cut",
        76.0,
    );
    let (push_stage, release_stage) = (
        if push == StageState::Waits {
            Stage::waits(StageName::Push, "after the check", 1.0)
        } else {
            push_stage.opens(Opens::push(&ship))
        },
        if release == StageState::Waits {
            Stage::waits(StageName::Release, "after the push", 76.0)
        } else {
            release_stage.opens(Opens::release(&ship, &queue_lines()))
        },
    );
    Flight {
        item: ITEM.into(),
        commit: "3fa91c2".into(),
        pushed: ship.pushed.clone(),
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
            )
            .session("sid-build-1"),
            Stage::new(
                StageName::Check,
                StageState::Done,
                "14:20",
                "",
                "checks passed",
                1.0,
            ),
            push_stage,
            release_stage,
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

fn read(push: StageState, release: StageState) -> Value {
    let mut r = saved();
    common::runner(&mut r, "refactor", |x| {
        x.running = true;
        x.state = State::Shipping;
        x.paused = None;
        x.building = None;
        x.ship = Some(ship(
            push,
            release,
            (release == StageState::Running).then(cut),
        ));
    });
    common::flight(&mut r, "refactor", |x| {
        *x = InFlight::Item(Box::new(flight(push, release)));
    });
    r["sessions"]["runner"] = json!([]);
    r
}

fn board_over(tools: &Tools, push: StageState, release: StageState) -> Harness<'static, Board> {
    let mut board = Board::running(read(push, release), std::sync::Arc::new(Recorder::new()));
    board.tools = Some(tools.path().to_path_buf());
    for key in [
        "RUNNERS", "JOBS", "SOURCES", "USAGE", "RELEASED", "FEATURES", "BUGS", "TESTS", "TOOLS",
    ] {
        board.folded.insert(key.to_string());
    }
    drawn_from(board, WIDE)
}

fn tools() -> Tools {
    let t = Tools::new("stageviews");
    t.file("state/queue.log", QUEUE);
    t.file("sessions/cargo-3fa91c2.log", "cargo line 1\n");
    t.file("sessions/suite-97a105c.log", "suite line 1\n");
    t.file("sessions/release-v1.391.0.log", "cut line 1\n");
    t
}

fn is_button(h: &Harness<'static, Board>, name: &str) -> bool {
    let frame: Rect = card(h, CARD).frame;
    h.query_all(By::new().label(name).role(Role::Button))
        .any(|n| frame.contains(n.rect().center()))
}

fn says(h: &Harness<'static, Board>, words: &str) -> bool {
    h.query_all_by_label(words).next().is_some()
}

fn until(h: &mut Harness<'static, Board>, words: &str, secs: u64) -> bool {
    let end = Instant::now() + Duration::from_secs(secs);
    while Instant::now() < end {
        settle(h);
        if says(h, words) {
            return true;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    false
}

fn shot(h: &mut Harness<'static, Board>, name: &str) {
    let both = card(h, CARD)
        .frame
        .union(card(h, "REFACTOR CHECK LOG").frame);
    picture(h, name, Some(both));
}

fn shows(h: &Harness<'static, Board>) -> Option<(String, StageName)> {
    h.state().stage.clone()
}

#[test]
fn a_pushed_item_opens_the_lines_that_name_its_commit() {
    let t = tools();
    let mut h = board_over(&t, StageState::Done, StageState::Waits);
    assert!(is_button(&h, "Push"));
    click_in(&mut h, CARD, "Push");
    assert!(
        until(
            &mut h,
            "2026-11-24 16:00   3fa91c2 replayed over main: 97a105c",
            5
        ),
        "the replay line"
    );
    for line in [
        "2026-11-24 16:01   push failed (GitHub not reachable?): trying again every 1 min",
        "2026-11-24 16:39   waits for the runner's push of 3fa91c2 (since 16:00), then cuts main's head as the next release",
        "2026-11-24 17:18   pushed 97a105c to main",
    ] {
        assert!(says(&h, line), "{line}");
    }
    assert!(
        !says(&h, "2026-11-24 16:45   2bd73ab replayed over main: 54e4549"),
        "another item's line"
    );
    assert!(
        !says(&h, "2026-11-24 09:00   3fa91c2 replayed over main: 0000000"),
        "a line from before its check"
    );
    assert!(
        !says(
            &h,
            "2026-11-24 17:24   release suite again on 97a105c: the full suite on main's head"
        ),
        "a release line"
    );
    shot(&mut h, "stage-push-log");
}

#[test]
fn a_release_being_cut_opens_its_cut_log_and_reads_it_again_while_it_runs() {
    let t = tools();
    let mut h = board_over(&t, StageState::Done, StageState::Running);
    assert!(is_button(&h, "Release"));
    click_in(&mut h, CARD, "Release");
    assert!(until(&mut h, "cut line 1", 5), "the cut log");
    assert!(says(&h, "live"), "a running release says it is read again");
    shot(&mut h, "stage-release-log");
    t.file("sessions/release-v1.391.0.log", "cut line 1\ncut line 2\n");
    assert!(
        until(&mut h, "cut line 2", 6),
        "the next line comes by itself"
    );
}

#[test]
fn the_release_log_offers_the_suite_and_the_queue_lines() {
    let t = tools();
    let mut h = board_over(&t, StageState::Done, StageState::Running);
    click_in(&mut h, CARD, "Release");
    assert!(until(&mut h, "cut line 1", 5));
    choose(&mut h, "Release log step", "release suite");
    assert!(until(&mut h, "suite line 1", 5), "the suite's own lines");
    choose(&mut h, "Release log step", "queue");
    assert!(until(
        &mut h,
        "2026-11-24 17:24   release suite again on 97a105c: the full suite on main's head",
        5
    ));
    assert!(says(&h, "2026-11-24 17:24   waits for the tests runner's cargo tests of a09bd4f (since 17:16), then runs the release suite of 97a105c"));
}

#[test]
fn a_stage_with_nothing_to_show_stays_a_plain_label() {
    let t = tools();
    let h = board_over(&t, StageState::Waits, StageState::Waits);
    assert!(!is_button(&h, "Push"));
    assert!(!is_button(&h, "Release"));
}

#[test]
fn a_press_on_another_stage_swaps_the_view_and_a_second_press_closes_it() {
    let t = tools();
    let mut h = board_over(&t, StageState::Done, StageState::Running);
    click_in(&mut h, CARD, "Build");
    assert_eq!(shows(&h), Some(("refactor".to_string(), StageName::Build)));
    assert!(h.state().session.is_some() && h.state().check.is_none());
    click_in(&mut h, CARD, "Check");
    assert_eq!(shows(&h), Some(("refactor".to_string(), StageName::Check)));
    assert!(h.state().session.is_none(), "Build's view is gone");
    assert!(h.state().check.is_some());
    click_in(&mut h, CARD, "Push");
    assert_eq!(shows(&h), Some(("refactor".to_string(), StageName::Push)));
    assert!(
        h.state().session.is_none() && h.state().check.is_some(),
        "one view at a time"
    );
    click_in(&mut h, CARD, "Release");
    assert_eq!(
        shows(&h),
        Some(("refactor".to_string(), StageName::Release))
    );
    click_in(&mut h, CARD, "Release");
    assert_eq!(shows(&h), None);
    assert!(
        h.state().session.is_none() && h.state().check.is_none(),
        "a second press closes it"
    );
}

#[test]
fn the_open_stage_looks_pressed() {
    let t = tools();
    let mut h = board_over(&t, StageState::Done, StageState::Running);
    let pressed = |h: &Harness<'static, Board>, name: &str| {
        let frame = card(h, CARD).frame;
        h.query_all(By::new().label(name).role(Role::Button))
            .find(|n| frame.contains(n.rect().center()))
            .map(|n| n.accesskit_node().toggled() == Some(Toggled::True))
            .expect("the stage")
    };
    assert!(!pressed(&h, "Push"));
    click_in(&mut h, CARD, "Push");
    assert!(pressed(&h, "Push"));
    assert!(!pressed(&h, "Check"));
    click_in(&mut h, CARD, "Check");
    assert!(pressed(&h, "Check") && !pressed(&h, "Push"));
    click_in(&mut h, CARD, "Check");
    assert!(!pressed(&h, "Check"));
}
