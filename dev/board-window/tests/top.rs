// The board's top and how wide the board gets: two columns from 1,000 pt (Runners, the builds' callout and Stuck on the
// left, Usage on the right), Notifications, Errors and every card after them full width under both; one column under
// 1,000 pt, in the same order; and from 1,400 pt the cards stop growing and stay in the middle of the window, the rest
// margins on both sides, the header bar full width.
// With BOARD_PICTURES=<folder> each test also saves its picture there, at 144 dpi.
mod common;
use common::{board, card, fold, picture, settle, tall, WIDE};

use board_window::{drawn, Board};
use eframe::egui::{self, Rect};
use egui_kittest::kittest::Queryable;
use egui_kittest::Harness;

/// Where the cards stop growing (lib.rs's WIDEST), in points
const CAP: f32 = 1400.0;

fn at(h: &Harness<'static, Board>, key: &str) -> Rect {
    card(h, key).frame
}

#[test]
fn the_top_is_two_columns_on_a_wide_window_and_one_on_a_narrow_one() {
    // the maintainer, 2026-10-29, on round 3's live window: "we can fit the usage card in the right side", quiz "Two
    // columns", then "maybe adaptive?": the left column only as wide as Runners needs, Usage takes the rest. Then, on
    // the built window, quiz "Rest below, width cap": Notifications and Errors leave the left column and run full
    // width under both columns
    let mut h = board(WIDE);
    let (runners, usage) = (at(&h, "RUNNERS"), at(&h, "USAGE"));
    let (notes, errors) = (at(&h, "NOTIFICATIONS"), at(&h, "ERRORS"));
    let (callout, stuck) = (
        h.get_by_label("Builds wait for room").rect(),
        h.get_by_label("Nothing stuck").rect(),
    );
    assert!(
        (usage.min.y - runners.min.y).abs() <= 0.5,
        "Usage does not start beside Runners"
    );
    assert!(usage.min.x > runners.max.x, "Usage is not right of Runners");
    assert!(
        runners.width() <= 480.0,
        "the left column is {} wide, more than Runners needs",
        runners.width()
    );
    assert!(
        callout.max.x <= usage.min.x && stuck.max.x <= usage.min.x,
        "the builds' callout and Stuck are not in the left column"
    );
    assert!(
        notes.min.y >= stuck.max.y.max(usage.max.y),
        "Notifications starts before both columns end"
    );
    assert!(
        (notes.min.x - runners.min.x).abs() <= 0.5 && (errors.max.x - usage.max.x).abs() <= 0.5,
        "Notifications and Errors do not run full width under both columns"
    );
    assert!(
        at(&h, "WAITING").min.y > errors.max.y,
        "the cards under the top start before Errors ends"
    );
    picture(
        &mut h,
        "two-columns",
        Some(runners.union(usage).union(errors)),
    );
    let wider = board(1300.0);
    let chart = |h: &Harness<'static, Board>| at(h, "WEEK CHART").width();
    assert!(
        chart(&wider) - chart(&h) > 190.0,
        "a wider window does not grow the chart: {} at {WIDE}, {} at 1300",
        chart(&h),
        chart(&wider)
    );
    assert!(
        (at(&wider, "RUNNERS").width() - runners.width()).abs() <= 0.5,
        "the left column grows with the window"
    );

    // under 1,000 pt: one column, Runners, the callout, Stuck, Usage, Notifications, Errors, each as wide as the rest
    let narrow = board(900.0);
    let stuck = narrow.get_by_label("Nothing stuck").rect();
    let column = ["RUNNERS", "USAGE", "NOTIFICATIONS", "ERRORS", "WAITING"].map(|k| at(&narrow, k));
    assert!(
        column[1].min.y >= stuck.max.y && stuck.min.y >= column[0].max.y,
        "under 1,000 pt Usage does not come after Runners and Stuck"
    );
    for pair in column.windows(2) {
        assert!(
            pair[1].min.y >= pair[0].max.y,
            "under 1,000 pt the top is not one column: Runners, Usage, Notifications, Errors"
        );
    }
    for c in column {
        assert!(
            (c.width() - column[4].width()).abs() <= 0.5,
            "under 1,000 pt a card is not as wide as the rest"
        );
    }
}

#[test]
fn a_wide_window_keeps_the_cards_within_1400_and_in_the_middle_with_notifications_under_usage() {
    // the maintainer, 2026-10-29, on the built window about 1,700 pt wide, its chart about 1,135 pt and the space under
    // Usage empty with Notifications and Errors open: "I thought chart would not be that wide also all that empty
    // space", then quiz "Rest below, width cap": the board stops growing at about 1,400 pt, centred, and the week chart
    // tops out near 850 pt
    let window = 1700.0;
    let mut h = board(window);
    for title in ["Notifications", "Errors"] {
        fold(&mut h, title);
    }
    tall(&mut h);
    let (usage, notes, errors) = (at(&h, "USAGE"), at(&h, "NOTIFICATIONS"), at(&h, "ERRORS"));
    assert!(
        notes.min.y >= usage.max.y
            && notes.min.x <= usage.min.x
            && notes.max.x >= usage.max.x - 0.5,
        "Notifications is beside Usage, not under all its width"
    );
    assert!(
        errors.min.y >= notes.max.y,
        "Errors is not under Notifications"
    );
    let cards = drawn(&h.ctx)
        .iter()
        .fold(Rect::NOTHING, |r, d| r.union(d.frame));
    assert!(
        cards.width() <= CAP,
        "the cards are {} wide, past {CAP}",
        cards.width()
    );
    let (left, right) = (cards.min.x, window - cards.max.x);
    assert!(
        (left - right).abs() <= 0.5,
        "the cards are not in the middle: {left} left of them, {right} right"
    );
    // its drawing area: the percent labels at its left make the plot 46 pt more, near 850
    let chart = at(&h, "WEEK CHART").width();
    assert!(
        (780.0..=830.0).contains(&chart),
        "the week chart is {chart} wide, not near 850 with its labels"
    );
    let every = h.get_by_label("follows changes").rect(); // the header bar's last words
    assert!(
        every.max.x > window - 40.0,
        "the header bar does not reach the window's right edge"
    );
    h.remove_cursor();
    settle(&mut h);
    let top = Rect::from_min_max(egui::Pos2::ZERO, egui::pos2(window, errors.max.y));
    picture(&mut h, "wide-capped", Some(top));
}
