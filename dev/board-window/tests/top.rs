// The board's top and how wide the board gets: one column at every width (Usage, then Runners and the builds'
// callout, then Notifications, Errors and the cards after them), and from 1,400 pt the cards stop growing and stay in the
// middle of the window, the rest margins on both sides, the header bar full width.
// With BOARD_PICTURES=<folder> each test also saves its picture there, at 144 dpi.
mod common;
use common::{board, card, fold, picture, settle, tall, WIDE};

use prw_dev::{drawn, Board};
use eframe::egui::{self, Rect};
use egui_kittest::kittest::{NodeT, Queryable};
use egui_kittest::Harness;

/// Where the cards stop growing (board.rs's WIDEST), in points
const CAP: f32 = 1100.0;

fn at(h: &Harness<'static, Board>, key: &str) -> Rect {
    card(h, key).frame
}

#[test]
fn the_top_is_one_column_usage_first() {
    // the maintainer, 2026-11-08: "I hate the vertical split in two columns, both barely fit, move the usage on top"
    for window in [1700.0, 800.0] {
        let h = board(window);
        let callout = h.get_by_label("Builds wait for room").rect();
        let column = ["USAGE", "RUNNERS", "NOTIFICATIONS", "ERRORS", "SESSIONS"].map(|k| at(&h, k));
        assert!(h.query_by_label_contains("Waiting on the side").is_none(), "the group is gone");
        assert!(
            column[1].min.y >= column[0].max.y && callout.min.y >= column[1].max.y - 0.5 && column[2].min.y >= callout.max.y,
            "at {window} the order is not Usage, Runners, the callout, Notifications"
        );
        for pair in column.windows(2) {
            assert!(pair[1].min.y >= pair[0].max.y, "at {window} the top is not one column");
        }
        for c in column {
            assert!((c.width() - column[4].width()).abs() <= 0.5, "at {window} a card is not as wide as the rest");
        }
        if window > 1000.0 {
            let mut h = h;
            picture(&mut h, "one-column", Some(column[0].union(column[2])));
        }
    }
}

#[test]
fn a_wide_window_keeps_the_cards_within_1100_and_in_the_middle_with_notifications_under_usage() {
    // the maintainer, 2026-10-29, on the built window about 1,700 pt wide, its chart about 1,135 pt and the space under
    // Usage empty with Notifications and Errors open: "I thought chart would not be that wide also all that empty
    // space", then quiz "Rest below, width cap": the board stopped growing at about 1,400 pt (1,100 since 2026-11-04), centred, and the week chart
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
    // the chart is as wide as the Usage card now (no column beside it): wider than 900, inside the card
    let chart = at(&h, "WEEK CHART");
    assert!(chart.width() > 900.0, "the week chart is {} wide, not over 900", chart.width());
    assert!(usage.contains_rect(chart), "the week chart {chart:?} is not inside the Usage card {usage:?}");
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

#[test]
fn restart_to_update_shows_beside_live_only_when_main_is_newer() {
    // the maintainer, 2026-10-30: "can we have a button on it appear saying to restart or update or whatever"
    let mut h = board(WIDE);
    assert!(h.query_by_label("Update").is_none(), "the button shows with nothing newer");
    h.state().restart.newer.store(true, std::sync::atomic::Ordering::Relaxed);
    settle(&mut h);
    let (button, live) = (h.get_by_label("Update").rect(), h.get_by_label("Live").rect());
    assert!(
        (button.center().y - live.center().y).abs() <= 2.0,
        "the button is not on Live's row"
    );
    assert!(button.max.x <= live.min.x, "the button is not left of Live");
}

#[test]
fn update_is_a_flat_item_with_its_tip_on_hover_and_greys_while_it_builds() {
    // the maintainer, 2026-11-05: picked "B flat item" from the three looks of the restart button
    let mut h = board(WIDE);
    h.state().restart.newer.store(true, std::sync::atomic::Ordering::Relaxed);
    settle(&mut h);
    assert!(h.query_by_label("Restart to update").is_none(), "the old words are still on the button");
    let tip = "Restarts the devboard on the newest code, at this size and place.";
    assert!(h.query_by_label(tip).is_none(), "the tip shows without a pointer on the item");
    let update = h.get_by_label("Update").rect();
    let status = h.get_by_label("Status").rect();
    assert!((update.height() - status.height()).abs() <= 1.0, "not sized like Status: {update:?} {status:?}");
    h.hover_at(update.center());
    for _ in 0..6 {
        settle(&mut h);
    }
    h.get_by_label(tip);
    // building: the same place, greyed, and its room is the width the header counts on
    let ctx = h.ctx.clone();
    let fits = prw_dev::restart::width(&ctx, h.state());
    h.state_mut().restart.building = true;
    h.hover_at(egui::pos2(0.0, 400.0));
    settle(&mut h);
    let building = h.get_by_label("Building…");
    assert!(building.accesskit_node().is_disabled(), "the building item is not greyed");
    let room = prw_dev::restart::width(&ctx, h.state());
    assert!((room - fits).abs() <= 1.0, "the room changes with the words: {fits} then {room}");
    assert!((building.rect().width() + 8.0 - room).abs() <= 1.5, "the header counts {room}, the item takes {}", building.rect().width() + 8.0);
}
