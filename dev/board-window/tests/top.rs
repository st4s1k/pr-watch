// The board's top and how wide the board gets: two columns from 1,000 pt (Runners and the builds' callout on the
// left, Usage on the right), Notifications, Errors and every card after them full width under both; one column under
// 1,000 pt, in the same order; and from 1,400 pt the cards stop growing and stay in the middle of the window, the rest
// margins on both sides, the header bar full width.
// With BOARD_PICTURES=<folder> each test also saves its picture there, at 144 dpi.
mod common;
use common::saved;
use common::{board, card, drawn_from, fold, picture, settle, tall, WIDE};

use prw_dev::{drawn, Board};
use eframe::egui::{self, Rect};
use egui_kittest::kittest::{NodeT, Queryable};
use egui_kittest::Harness;
use std::collections::HashMap;

/// Where the cards stop growing (lib.rs's WIDEST), in points
const CAP: f32 = 1100.0;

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
    let callout = h.get_by_label("Builds wait for room").rect();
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
        callout.max.x <= usage.min.x,
        "the builds' callout is not in the left column"
    );
    assert!(
        notes.min.y >= callout.max.y.max(usage.max.y),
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
        (chart(&wider) - chart(&h)).abs() <= 20.0, // the cap leaves the window's own side margins out
        "a window wider than the cap grows the chart: {} at {WIDE}, {} at 1300",
        chart(&h),
        chart(&wider)
    );
    assert!(
        (at(&wider, "RUNNERS").width() - runners.width()).abs() <= 0.5,
        "the left column grows past the cap"
    );

    // under 1,000 pt: one column, Runners, the callout, Usage, Notifications, Errors, each as wide as the rest
    let narrow = board(900.0);
    let callout = narrow.get_by_label("Builds wait for room").rect();
    let column = ["RUNNERS", "USAGE", "NOTIFICATIONS", "ERRORS", "WAITING"].map(|k| at(&narrow, k));
    assert!(
        column[1].min.y >= callout.max.y && callout.min.y >= column[0].max.y,
        "under 1,000 pt Usage does not come after Runners and the callout"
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
    // its drawing area: the percent labels at its left make the plot 46 pt more. The margins and the cards' padding got
    // tighter (the maintainer, 2026-10-29: "padding around and inside cards", 8 pt, 6 between): the plot has the 40 pt
    // they gave back, about 850 now, and with its labels about 895
    let chart = at(&h, "WEEK CHART").width();
    assert!(
        (520.0..=600.0).contains(&chart),
        "the week chart is {chart} wide, not near 560"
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

/// A place for the window's settings, as eframe's file is
#[derive(Default)]
struct Mem(HashMap<String, String>);

impl eframe::Storage for Mem {
    fn get_string(&self, key: &str) -> Option<String> {
        self.0.get(key).cloned()
    }
    fn set_string(&mut self, key: &str, value: String) {
        self.0.insert(key.into(), value);
    }
    fn remove_string(&mut self, key: &str) {
        self.0.remove(key);
    }
    fn flush(&mut self) {}
}

/// Drags the border between the columns by `by` points, from the middle of the strip between them
fn drag_border(h: &mut Harness<'static, Board>, by: f32) {
    let (runners, usage) = (at(h, "RUNNERS"), at(h, "USAGE"));
    let from = egui::pos2((runners.max.x + usage.min.x) / 2.0, runners.center().y);
    h.hover_at(from);
    settle(h);
    h.drag_at(from);
    settle(h);
    h.hover_at(from + egui::vec2(by, 0.0));
    settle(h);
    h.drop_at(from + egui::vec2(by, 0.0));
    settle(h);
}

#[test]
fn the_border_between_the_columns_drags_and_its_width_survives_a_restart() {
    // the maintainer, 2026-10-29, "yes to all five and the split": the panels drag wider or narrower; the width of the
    // left column is kept when the window closes
    let mut h = board(WIDE);
    let (runners, usage) = (at(&h, "RUNNERS").width(), at(&h, "USAGE").min.x);
    drag_border(&mut h, 60.0);
    let (wider, moved) = (at(&h, "RUNNERS").width(), at(&h, "USAGE").min.x);
    assert!(
        (wider - runners - 60.0).abs() <= 1.0,
        "Runners is {wider} wide after a drag of 60, was {runners}"
    );
    assert!(
        (moved - usage - 60.0).abs() <= 1.0,
        "Usage starts at {moved} after a drag of 60, was {usage}"
    );

    // a drag far to the left stops at the narrowest Runners can be
    drag_border(&mut h, -300.0);
    let least = at(&h, "RUNNERS").width();
    drag_border(&mut h, -300.0);
    assert!(
        (at(&h, "RUNNERS").width() - least).abs() <= 1.0 && (least - 410.0).abs() <= 1.0,
        "Runners is {least} wide at the narrowest, not a stop"
    );

    // the width is saved and the next board starts with it
    drag_border(&mut h, 100.0);
    let kept = at(&h, "RUNNERS").width();
    let mut mem = Mem::default();
    eframe::App::save(h.state_mut(), &mut mem);
    let mut next = Board::new(saved());
    next.restore(&mem);
    let again = drawn_from(next, WIDE);
    assert!(
        (at(&again, "RUNNERS").width() - kept).abs() <= 1.0,
        "the next board's Runners is {} wide, was {kept}",
        at(&again, "RUNNERS").width()
    );
    assert!(
        !eframe::App::persist_egui_memory(h.state()),
        "eframe keeps more than the width"
    );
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
