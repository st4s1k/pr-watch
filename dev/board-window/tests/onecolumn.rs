// The Sessions card is one column (the maintainer, 2026-10-30, "One column"): Runners, your pr-watch sessions, then
// the fold of the other Claude sessions, whose rows end from the right-click menu like every session row.
mod common;
use common::saved;
use common::*;
use eframe::egui::accesskit::Role;
use egui_kittest::kittest::{By, NodeT, Queryable};
use prw_dev::theme::TEXT2;
use prw_dev::Recorder;
use serde_json::{json, Value};

fn read() -> Value {
    saved()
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
        // the words, not the chevron's name ("fold <words>")
        let hits: Vec<_> = h
            .query_all_by_label_contains(words)
            .filter(|n| {
                frame.contains(n.rect().center()) && n.accesskit_node().role() == Role::Label
            })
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
    // the fold's words follow its chevron's box (16 pt) and gap (4 pt)
    assert!((runners.min.x - yours.min.x).abs() < 1.0 && (yours.min.x - other.min.x).abs() < 21.0);
}

#[test]
fn an_other_session_row_has_no_red_square_and_its_menu_ends_it() {
    let rec = Recorder::new();
    let mut h = running(with_away(1), &rec, WIDE);
    fold(&mut h, "Sessions");
    fold(&mut h, "1 other Claude session on this Mac");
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

/// The maintainer, 2026-10-31, "inconsistent spoiler, plz use a chevron and not white text": the fold has the card
/// headers' chevron, its words are the subheadings' grey, closed and open
#[test]
fn the_fold_has_the_cards_chevron_and_the_subheadings_grey() {
    let rec = Recorder::new();
    let mut h = running(with_away(1), &rec, WIDE);
    fold(&mut h, "Sessions");
    let words = "1 other Claude session on this Mac";
    let colour = |h: &H| {
        let (texts, _) = texts_and_dots(h);
        texts
            .iter()
            .rev()
            .find(|t| t.words == words)
            .expect("the fold's words")
            .colour
    };
    assert_eq!(colour(&h), TEXT2, "closed");
    assert!(h.query_by_label("away-0").is_none());
    fold(&mut h, words);
    assert_eq!(colour(&h), TEXT2, "open");
    assert!(
        h.query_by_label("away-0").is_some(),
        "its session shows once pressed"
    );
}

/// The whole fold row opens and shuts it: its words as well as its chevron
#[test]
fn the_fold_opens_on_its_words_and_shuts_on_a_second_press() {
    let rec = Recorder::new();
    let mut h = running(with_away(1), &rec, WIDE);
    fold(&mut h, "Sessions");
    let words = "1 other Claude session on this Mac";
    let press_words = |h: &mut H| {
        let hit = h
            .query_all_by_label_contains(words)
            .find(|n| n.accesskit_node().role() == Role::Label)
            .expect("the fold's words");
        hit.click();
        settle(h);
    };
    press_words(&mut h);
    assert!(h.query_by_label("away-0").is_some(), "opens on its words");
    press_words(&mut h);
    assert!(
        h.query_by_label("away-0").is_none(),
        "shuts on a second press"
    );
    fold(&mut h, words);
    assert!(h.query_by_label("away-0").is_some(), "opens on its chevron");
}
