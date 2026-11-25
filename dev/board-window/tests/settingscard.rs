// The Settings card lines up (item jobs-card, step 1): the dropdown faces of a column are one width and end on one x, By
// size stands under the runners' columns, and the Workflows switch starts under the Source text. By node rects, no pixels.
mod common;
use common::{drawn_from, fold, saved, settle, WIDE};
use eframe::egui::{accesskit::Role, Rect};
use egui_kittest::kittest::{By, Queryable};
use egui_kittest::Harness;
use prw_dev::Board;

const RUNNERS: [&str; 5] = ["runner", "bugs", "testfix", "tools", "refactor"];

/// The Settings card open, its faces drawn at their column's width (a face is measured first, then widened: two frames)
fn open(width: f32) -> Harness<'static, Board> {
    let mut h = drawn_from(Board::new(saved()), width);
    fold(&mut h, "Settings");
    for _ in 0..3 {
        settle(&mut h);
    }
    h
}

fn face(h: &Harness<'static, Board>, name: &str) -> Rect {
    h.query_all(By::new().role(Role::ComboBox).label(name))
        .next()
        .unwrap_or_else(|| panic!("no face {name}"))
        .rect()
}

/// The faces called `names` start on one x and end on one x
fn one_column(h: &Harness<'static, Board>, what: &str, names: &[String]) {
    let rects: Vec<Rect> = names.iter().map(|n| face(h, n)).collect();
    let (lo, hi) = (
        rects.iter().map(|r| r.min.x).fold(f32::MAX, f32::min),
        rects.iter().map(|r| r.min.x).fold(f32::MIN, f32::max),
    );
    assert!(hi - lo <= 0.5, "{what}: the faces start at {lo}..{hi}");
    let (lo, hi) = (
        rects.iter().map(|r| r.max.x).fold(f32::MAX, f32::min),
        rects.iter().map(|r| r.max.x).fold(f32::MIN, f32::max),
    );
    assert!(hi - lo <= 0.5, "{what}: the faces end at {lo}..{hi}");
}

fn of_runners(stage: &str, what: &str) -> Vec<String> {
    RUNNERS
        .iter()
        .map(|r| format!("{r} {stage} {what}"))
        .collect()
}

#[test]
fn every_face_of_a_column_ends_on_one_x() {
    let h = open(WIDE);
    for (stage, what) in [
        ("plan", "model"),
        ("plan", "effort"),
        ("build", "model"),
        ("build", "effort"),
    ] {
        one_column(
            &h,
            &format!("{stage} {what}, one line"),
            &of_runners(stage, what),
        );
    }
    let source: Vec<String> = RUNNERS.iter().map(|r| format!("source {r}")).collect();
    one_column(&h, "source, one line", &source);

    let h = open(624.0);
    let (model, effort) = (
        face(&h, "runner plan model"),
        face(&h, "runner plan effort"),
    );
    assert!(
        effort.min.y > model.max.y - 1.0,
        "624 pt is not two lines a runner: {model:?} {effort:?}"
    );
    for stage in ["plan", "build"] {
        let both: Vec<String> = ["model", "effort"]
            .iter()
            .flat_map(|w| of_runners(stage, w))
            .collect();
        one_column(&h, &format!("{stage}, two lines"), &both);
    }
    one_column(&h, "source, two lines", &source);
}

#[test]
fn by_size_stands_under_the_runners_columns() {
    let h = open(WIDE);
    let under = [
        ("s", "plan model"),
        ("m", "plan effort"),
        ("l", "build model"),
        ("xl", "build effort"),
    ];
    for (size, column) in under {
        let above = face(&h, &format!("runner {column}"));
        for stage in ["plan", "build"] {
            let got = face(&h, &format!("by size {stage} {size}"));
            assert!(
                (got.min.x - above.min.x).abs() <= 0.5,
                "{stage} {size} starts at {}, {column} at {}",
                got.min.x,
                above.min.x
            );
            assert!(
                (got.max.x - above.max.x).abs() <= 0.5,
                "{stage} {size} ends at {}, {column} at {}",
                got.max.x,
                above.max.x
            );
        }
    }
}

#[test]
fn by_size_stands_under_the_runners_columns_in_two_lines_too() {
    let h = open(624.0);
    // two lines: S under Plan (model and effort), M under Build, L under Source
    for (size, above) in [
        ("s", "runner plan model"),
        ("m", "runner build model"),
        ("l", "source runner"),
    ] {
        let above = face(&h, above);
        for stage in ["plan", "build"] {
            let got = face(&h, &format!("by size {stage} {size}"));
            assert!(
                (got.min.x - above.min.x).abs() <= 0.5,
                "{stage} {size} starts at {}, its column at {}",
                got.min.x,
                above.min.x
            );
            assert!(
                (got.max.x - above.max.x).abs() <= 0.5,
                "{stage} {size} ends at {}, its column at {}",
                got.max.x,
                above.max.x
            );
        }
    }
}

#[test]
fn a_pick_that_makes_the_widest_face_new_lines_its_column_up_again() {
    let mut h = open(WIDE);
    let before = face(&h, "runner plan model").width();
    common::choose(&mut h, "bugs plan model", "Sonnet 5.5"); // longer words than the Opus 5.5 of its column
    for _ in 0..3 {
        settle(&mut h);
    }
    let after = face(&h, "runner plan model").width();
    assert!(
        after > before,
        "the column did not grow with its widest face: {before} then {after}"
    );
    one_column(&h, "plan model after a pick", &of_runners("plan", "model"));
}

#[test]
fn the_jobs_faces_of_a_column_end_on_one_x() {
    let mut h = drawn_from(Board::new(saved()), WIDE);
    fold(&mut h, "Jobs settings");
    for _ in 0..3 {
        settle(&mut h);
    }
    let jobs = ["groom", "docsweep", "doctor", "triage", "finder"];
    one_column(&h, "model", &jobs.map(|k| format!("{k} model")));
    one_column(&h, "effort", &jobs.map(|k| format!("{k} effort")));
    one_column(&h, "source", &jobs.map(|k| format!("source {k}")));
}

#[test]
fn the_workflows_switch_starts_under_the_source_text() {
    let h = open(624.0);
    let source = face(&h, "source runner");
    let switch = h.get_by_label("workflows runner").rect();
    let pad = 7.0; // the board's button padding (theme.rs)
    assert!(
        (switch.min.x - (source.min.x + pad)).abs() <= 1.0,
        "the switch starts at {}, the Source text at {}",
        switch.min.x,
        source.min.x + pad
    );
}
