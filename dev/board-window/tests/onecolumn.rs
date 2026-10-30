// The Sessions card is one column (the maintainer, 2026-10-30, "One column"): Runners, your pr-watch sessions, then
// the fold of the other Claude sessions, whose rows end from the right-click menu like every session row.
mod common;
use board_window::Recorder;
use common::*;
use eframe::egui::accesskit::Role;
use egui_kittest::kittest::{By, Queryable};
use serde_json::{json, Value};

fn read() -> Value {
    serde_json::from_str(READ).unwrap()
}

/// The saved read with `n` other Claude sessions
fn with_away(n: usize) -> Value {
    let mut r = read();
    let one = r["sessions"]["away"][0].clone();
    r["sessions"]["away"] = Value::Array(
        (0..n)
            .map(|i| {
                let mut x = one.clone();
                x["name"] = json!(format!("away-{i}"));
                x
            })
            .collect(),
    );
    r
}

#[test]
fn the_three_parts_stand_one_under_the_other() {
    let rec = Recorder::new();
    let mut h = running(with_away(1), &rec, WIDE);
    fold(&mut h, "Sessions");
    tall(&mut h);
    let frame = card(&h, "SESSIONS").frame;
    let y = |words: &str| {
        let hits: Vec<_> = h
            .query_all_by_label_contains(words)
            .filter(|n| frame.contains(n.rect().center()))
            .collect();
        assert_eq!(hits.len(), 1, "{words}");
        hits[0].rect()
    };
    let (runners, yours, other) = (
        y("Runners"),
        y("Your pr-watch sessions"),
        y("other Claude session"),
    );
    assert!(
        runners.max.y <= yours.min.y && yours.max.y <= other.min.y,
        "{runners:?} {yours:?} {other:?}"
    );
    assert!((runners.min.x - yours.min.x).abs() < 1.0 && (yours.min.x - other.min.x).abs() < 20.0);
}

#[test]
fn an_other_session_row_has_no_red_square_and_its_menu_ends_it() {
    let rec = Recorder::new();
    let mut h = running(with_away(1), &rec, WIDE);
    fold(&mut h, "Sessions");
    h.get_by_label_contains("other Claude session").click();
    settle(&mut h);
    let ends = h
        .query_all(By::new().label("End").role(Role::Button))
        .count();
    assert_eq!(ends, 0, "a red End square is drawn");
    right_click(&mut h, "away-0");
    h.get_by_label("End away-0").click();
    settle(&mut h);
    wait_for(&mut h, &rec, 1);
    assert!(
        rec.calls()[0].starts_with("endsession "),
        "{:?}",
        rec.calls()
    );
}

#[test]
fn the_fold_says_session_for_one_and_sessions_for_more() {
    for (n, words) in [
        (1, "1 other Claude session on this Mac"),
        (2, "2 other Claude sessions on this Mac"),
    ] {
        let rec = Recorder::new();
        let mut h = running(with_away(n), &rec, WIDE);
        fold(&mut h, "Sessions");
        assert_eq!(h.query_all_by_label(words).count(), 1, "no {words:?}");
    }
}
