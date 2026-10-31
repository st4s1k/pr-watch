// When builds go on (the maintainer, 2026-10-30: "still unclear from devboard when builds resume"): a lane the usage
// gate pauses says when in its pill, its next item and the Usage card.
mod common;
use board_window::reader::lanes::GatePause;
use board_window::reader::runner::State;
use board_window::Board;
use common::*;
use egui_kittest::kittest::Queryable;
use serde_json::Value;

fn read() -> Value {
    serde_json::from_str(READ).unwrap()
}

fn shows(h: &H, words: &str) -> bool {
    h.query_all_by_label_contains(words).count() > 0
}

fn drawn(r: Value) -> H {
    drawn_from(Board::new(r), WIDE)
}

#[test]
fn the_pill_says_when_the_lane_goes_on() {
    // until
    let h = drawn(read());
    assert!(shows(&h, "Paused for usage · goes on 07:26"), "no until in the Bugs pill");
    // no until: the next look
    let mut r = read();
    runner(&mut r, "bugs", |x| x.paused = Some(GatePause { until: String::new(), next_look: "07:07".into() }));
    assert!(shows(&drawn(r), "Paused for usage · looks again 07:07"));
    // not paused
    let mut r = read();
    runner(&mut r, "bugs", |x| (x.paused, x.state) = (None, State::Waiting));
    assert!(!shows(&drawn(r), "goes on 07:26"));
}

#[test]
fn the_next_item_has_the_hover_and_no_pause_line_is_drawn() {
    let h = drawn(read());
    assert_eq!(h.query_all_by_label_contains("Builds pause here").count(), 0);
    // the mark's own words are the hover: the bugs lane's time, and the features lane's
    assert!(shows(&h, "Builds go on about 07:26"), "no time on the Bugs lane's next item");
    assert!(shows(&h, "Builds go on about 07:30"), "no time on the Features lane's next item");
}

#[test]
fn the_usage_card_says_the_next_build_only_while_a_lane_waits() {
    let h = drawn(read());
    assert!(shows(&h, "Next build about 07:"), "no next build line");
    assert!(!shows(&h, "their share reaches"));
    let mut r = read();
    for lane in ["queue", "bugs", "testfix", "tools", "rust"] {
        runner(&mut r, lane, |x| x.paused = None);
    }
    let h = drawn(r);
    assert!(!shows(&h, "Next build about"));
    assert!(!shows(&h, "their share reaches"));
}
