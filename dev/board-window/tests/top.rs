use crate::common;
use common::{board, card, fold, picture, settle, tall, WIDE};

use eframe::egui::{self, Rect};
use egui_kittest::kittest::Queryable;
use egui_kittest::Harness;
use prw_dev::{drawn, Board};

const CAP: f32 = 1100.0;

fn at(h: &Harness<'static, Board>, key: &str) -> Rect {
    card(h, key).frame
}

#[test]
fn the_top_is_one_column_usage_first() {
    for window in [1700.0, 800.0] {
        let h = board(window);
        let column = ["USAGE", "RUNNERS", "NOTIFICATIONS", "ERRORS", "SESSIONS"].map(|k| at(&h, k));
        assert!(
            h.query_by_label_contains("Waiting on the side").is_none(),
            "the group is gone"
        );
        assert!(
            column[1].min.y >= column[0].max.y && column[2].min.y >= column[1].max.y,
            "at {window} the order is not Usage, Runners, Notifications"
        );
        for pair in column.windows(2) {
            assert!(
                pair[1].min.y >= pair[0].max.y,
                "at {window} the top is not one column"
            );
        }
        for c in column {
            assert!(
                (c.width() - column[4].width()).abs() <= 0.5,
                "at {window} a card is not as wide as the rest"
            );
        }
        if window > 1000.0 {
            let mut h = h;
            picture(&mut h, "one-column", Some(column[0].union(column[2])));
        }
    }
}

#[test]
fn a_wide_window_keeps_the_cards_within_1100_and_in_the_middle_with_notifications_under_usage() {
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
    let chart = at(&h, "WEEK CHART");
    assert!(
        chart.width() > 900.0,
        "the week chart is {} wide, not over 900",
        chart.width()
    );
    assert!(
        usage.contains_rect(chart),
        "the week chart {chart:?} is not inside the Usage card {usage:?}"
    );
    let every = h.get_by_label("follows changes").rect();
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
fn the_header_has_no_update_item_and_keeps_the_other_items_in_order() {
    for width in [WIDE, 640.0] {
        let h = board(width);
        let screen = h.ctx.content_rect();
        assert!(
            h.query_by_label("Update").is_none(),
            "{width}: Update item is still in the header"
        );
        assert!(
            h.query_by_label("Update · manual").is_none(),
            "{width}: Update · manual item is still in the header"
        );
        let status = h.get_by_label("Status").rect();
        let live = h.get_by_label("Live").rect();
        let load = h.get_by_label("Load").rect();
        let mut row = vec![status];
        if let Some(mode) = h
            .query_by_label("normal")
            .or_else(|| h.query_by_label("away"))
        {
            row.push(mode.rect());
        } else {
            assert!(width < WIDE, "mode button missing at WIDE");
        }
        row.push(load);
        row.push(live);
        for rect in &row {
            assert!(
                rect.min.x >= screen.min.x - 0.5 && rect.max.x <= screen.max.x + 0.5,
                "{width}: header item {rect:?} runs past {screen:?}"
            );
            assert!(
                (rect.center().y - live.center().y).abs() <= 2.0,
                "{width}: header item {rect:?} is not on Live's row {live:?}"
            );
        }
        for pair in row.windows(2) {
            assert!(
                pair[0].max.x <= pair[1].min.x + 0.5,
                "{width}: header items out of order: {:?} then {:?}",
                pair[0],
                pair[1]
            );
        }
    }
}
