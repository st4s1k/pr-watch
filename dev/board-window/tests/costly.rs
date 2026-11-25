// The costly-build note in Notifications (the maintainer, 2026-10-31, "Build as drawn"): said once per build, when a build's own
// cost is at least twice its usual, in M units ("Tools: <item> has cost 9.0 M, twice a usual build (3.0 M)"), amber, after the
// red notes and before the green. A note wraps, so a long item never cuts its cost off. A dismissal is by the lane and the
// item's part, so a cost that moves on, or a part whose words change while it builds, does not bring the note back.
mod common;
use common::saved;
use common::{card, click, drawn_from, fold, item, quiet, settle, texts_and_dots, H, WIDE};
use egui_kittest::kittest::Queryable;
use prw_dev::Board;
use serde_json::Value;
use std::sync::Arc;

/// The saved read with nothing else to tell and the tools lane's build at `units` M against a usual 3.0 M
fn costly(units: f64, title: &str) -> Value {
    let mut r = quiet();
    item(&mut r, "tools", |f| {
        f.item = title.into();
        f.units = Some(units);
        f.usual = Some(3.0);
    });
    r
}

/// The saved read whose Tests lane build cost 0.32 M against a usual 0.07 M, a long test name its item (the day case's build costs
/// what its session did, no more than twice its usual)
fn tests_costly() -> Value {
    let mut r = saved();
    item(&mut r, "testfix", |f| {
        f.item = "test_mytickets.MyTickets.test_the_flow_at_the_top_turns_its_switches_into_config_json_and_settings_log fails on v1.241.0".into();
        f.units = Some(0.32);
        f.usual = Some(0.07);
    });
    // an app release a minute old: the green note the red and costly ones sit before
    common::released(&mut r, |x| {
        x.rows[0].made = prw_dev::reader::releases::Made::PrWatch;
        x.rows[0].at = jiff::Timestamp::now().as_second() - 60;
    });
    r
}

fn say(h: &mut H, title: &str, units: f64) {
    h.state_mut().read = Arc::new(costly(units, title));
    settle(h);
}

/// A build at twice its usual cost is told in the old toast's words, once per build: dismissed, it stays so while its number
/// moves on and the part's words change; the next build is told again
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
    let mut h = drawn_from(Board::new(tests_costly()), WIDE);
    fold(&mut h, "Notifications");
    h.get_by_label_contains("0.32 M, twice a usual build (0.07 M)"); // the Tests lane's build of `tests_costly`
}

#[test]
fn the_costly_note_sits_after_the_red_notes_and_before_the_green() {
    let mut h = drawn_from(Board::new(tests_costly()), WIDE);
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

/// At 560 wide the Tests lane's long item (a 120-character test name) wraps, its mark and Dismiss on its first line, and the
/// cost at its end stays in view
#[test]
fn a_long_item_wraps_and_its_cost_stays_in_view() {
    let mut h = drawn_from(Board::new(tests_costly()), 560.0);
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
