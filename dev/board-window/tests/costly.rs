use crate::common;
use common::saved;
use common::{card, click, drawn_from, fold, item, quiet, settle, texts_and_dots, H, WIDE};
use egui_kittest::kittest::Queryable;
use prw_dev::Board;
use serde_json::Value;
use std::sync::Arc;

fn costly(units: f64, title: &str) -> Value {
    let mut r = quiet();
    item(&mut r, "tools", |f| {
        f.item = title.into();
        f.units = Some(units);
        f.usual = Some(3.0);
    });
    r
}

fn long_costly() -> Value {
    let mut r = saved();
    item(&mut r, "tools", |f| {
        f.item = "test_mytickets.MyTickets.test_the_flow_at_the_top_turns_its_switches_into_config_json_and_settings_log fails on v1.241.0".into();
        f.units = Some(0.32);
        f.usual = Some(0.07);
    });
    common::released(&mut r, |x| {
        x.rows[0].made = prw_dev::reader::releases::Made::PrWatch;
        x.rows[0].at = jiff::Timestamp::now().as_second() - 60;
    });
    r
}

fn say(h: &mut H, title: &str, units: f64) {
    h.state_mut().snap = Arc::new(prw_dev::snapshot::Snapshot::of(&costly(units, title)));
    settle(h);
}

#[test]
fn a_costly_build_is_told_once_per_build() {
    let words = |item: &str, units: &str| {
        format!("Tools: {item} has cost {units} M, twice a usual build (3.0 M)")
    };
    let title = "The devboard reads every lane's Done itself in Rust";
    let h = drawn_from(Board::new(costly(5.9, title)), WIDE);
    assert!(
        h.query_by_label("fold Notifications").is_none(),
        "5.9 M against 3.0 M is not twice"
    );
    let mut h = drawn_from(Board::new(costly(9.0, title)), WIDE);
    fold(&mut h, "Notifications");
    h.get_by_label(&words(title, "9.0"));
    click(&mut h, "Dismiss", 0);
    assert!(
        h.query_by_label("fold Notifications").is_none(),
        "dismissed"
    );
    say(&mut h, title, 9.4);
    assert!(
        h.query_by_label("fold Notifications").is_none(),
        "its number moved on: still dismissed"
    );
    let part = "One look across the app, part 2 of 5";
    say(&mut h, &format!("{part}: each section one surface"), 7.0);
    h.get_by_label(&words(&format!("{part}: each section one surface"), "7.0"));
    click(&mut h, "Dismiss", 0);
    say(
        &mut h,
        &format!("{part}: the words changed while it builds"),
        7.5,
    );
    assert!(
        h.query_by_label("fold Notifications").is_none(),
        "the same part under other words: still dismissed"
    );
    say(
        &mut h,
        "One look across the app, part 3 of 5: its next part",
        6.5,
    );
    h.get_by_label_contains("One look across the app, part 3 of 5");
}

#[test]
fn under_one_m_it_writes_two_decimals_so_twice_reads_as_twice() {
    let mut h = drawn_from(Board::new(long_costly()), WIDE);
    fold(&mut h, "Notifications");
    h.get_by_label_contains("0.32 M, twice a usual build (0.07 M)");
}

#[test]
fn the_costly_note_sits_after_the_red_notes_and_before_the_green() {
    let mut h = drawn_from(Board::new(long_costly()), WIDE);
    fold(&mut h, "Notifications");
    let top = |h: &H, words: &str| {
        h.query_all_by_label_contains(words)
            .map(|n| n.rect().min.y)
            .fold(f32::INFINITY, f32::min)
    };
    let (red, costly, green) = (
        top(&h, "The tests job failed"),
        top(&h, "twice a usual build"),
        top(&h, "Released "),
    );
    assert!(
        red < costly && costly < green,
        "red {red}, costly {costly}, green {green}"
    );
}

#[test]
fn a_long_item_wraps_and_its_cost_stays_in_view() {
    let mut h = drawn_from(Board::new(long_costly()), 560.0);
    fold(&mut h, "Notifications");
    let notes = card(&h, "NOTIFICATIONS").frame;
    let painted = texts_and_dots(&h).0;
    let note = painted
        .iter()
        .find(|t| t.words.contains("0.32 M"))
        .expect("the costly note is not painted");
    assert!(
        note.words.ends_with("twice a usual build (0.07 M)"),
        "cut: {}",
        note.words
    );
    assert!(
        note.rect.max.x <= notes.max.x && notes.max.x <= 560.0,
        "{:?} runs past the window",
        note.rect
    );
    assert!(
        note.rect.height() > 25.0,
        "a note that long takes more than a line"
    );
}
