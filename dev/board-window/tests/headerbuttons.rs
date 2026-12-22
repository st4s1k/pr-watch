use crate::common;
use common::{click_in, saved};

use eframe::egui::accesskit::Role;
use eframe::egui::Rect;
use egui_kittest::kittest::{By, Queryable};
use prw_dev::{drawn, Board};
use serde_json::json;

const BAND_HIGH: f32 = 26.0;
const MIN_MARGIN: f32 = 1.5;

fn band_for(h: &common::H, key: &str) -> Rect {
    let d = drawn(&h.ctx)
        .into_iter()
        .find(|d| d.key == key)
        .unwrap_or_else(|| panic!("missing fold {key}"));
    Rect::from_min_max(
        d.frame.min,
        eframe::egui::pos2(d.frame.max.x, d.frame.min.y + BAND_HIGH),
    )
}

fn button_in_band(h: &common::H, label: &str, band: Rect) {
    let mut matches: Vec<Rect> = h
        .query_all(By::new().role(Role::Button).label(label))
        .map(|n| n.rect())
        .filter(|r| r.center().y >= band.min.y && r.center().y <= band.max.y)
        .collect();
    assert_eq!(
        matches.len(),
        1,
        "expected 1 {label:?} button in band {band:?}, got {matches:?}"
    );
    let r = matches.pop().unwrap();
    assert!(
        r.min.y >= band.min.y + MIN_MARGIN && r.max.y <= band.max.y - MIN_MARGIN,
        "{label:?} rect {r:?} does not fit strictly inside band {band:?} with {MIN_MARGIN}px vertical margin"
    );
}

#[test]
fn pause_runner_and_pause_job_fit_inside_fold_headers_and_open_dialog() {
    let mut r = saved();
    r["holds"]["lanes"] = json!({});
    r["tests_job"] = json!({"state": "running", "tag": "t1"});
    let mut b = Board::new(r);
    b.folded.clear();
    let mut h = common::drawn_with_boxes(b, 1000.0);

    let tools_band = band_for(&h, "TOOLS IN FLIGHT");
    button_in_band(&h, "Pause runner", tools_band);

    let tests_band = band_for(&h, "TESTS TEST RUNS");
    button_in_band(&h, "Pause job", tests_band);

    click_in(&mut h, "TOOLS IN FLIGHT", "Pause runner");
    assert!(
        h.query_by_label("Why pause runner?").is_some(),
        "clicking Pause runner should open the pause-reason dialog"
    );
    let end = |words: &str| {
        h.get(By::new().label(words).role(Role::Button))
            .rect()
            .right()
    };
    assert!((end("Save") - end("usage")).abs() < 1.0);
}

#[test]
fn resume_runner_and_resume_job_fit_inside_fold_headers_and_are_clickable() {
    let mut r = saved();
    r["holds"]["lanes"] = json!({"tools": {"Ok": ""}, "tests": {"Ok": ""}});
    r["tests_job"] = json!({"state": "running", "tag": "t1"});
    let mut b = Board::new(r);
    b.folded.clear();
    let mut h = common::drawn_with_boxes(b, 1000.0);

    let tools_band = band_for(&h, "TOOLS IN FLIGHT");
    button_in_band(&h, "Resume runner", tools_band);

    let tests_band = band_for(&h, "TESTS TEST RUNS");
    button_in_band(&h, "Resume job", tests_band);

    click_in(&mut h, "TOOLS IN FLIGHT", "Resume runner");
    click_in(&mut h, "TESTS TEST RUNS", "Resume job");
}
