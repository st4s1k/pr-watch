// The board's top and how wide the board gets: one column at every width (Usage, then Runners and the builds'
// callout, then Notifications, Errors and the cards after them), and from 1,400 pt the cards stop growing and stay in the
// middle of the window, the rest margins on both sides, the header bar full width.
// With BOARD_PICTURES=<folder> each test also saves its picture there, at 144 dpi.
mod common;
use common::{board, card, fold, picture, settle, tall, WIDE};

use eframe::egui::{self, Rect};
use egui_kittest::kittest::{NodeT, Queryable};
use egui_kittest::Harness;
use prw_dev::{drawn, Board};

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
        let callout = common::band_rect(&h);
        let column = ["USAGE", "RUNNERS", "NOTIFICATIONS", "ERRORS", "SESSIONS"].map(|k| at(&h, k));
        assert!(
            h.query_by_label_contains("Waiting on the side").is_none(),
            "the group is gone"
        );
        assert!(
            column[1].min.y >= column[0].max.y
                && callout.min.y >= column[1].max.y - 0.5
                && column[2].min.y >= callout.max.y,
            "at {window} the order is not Usage, Runners, the callout, Notifications"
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
    assert!(
        chart.width() > 900.0,
        "the week chart is {} wide, not over 900",
        chart.width()
    );
    assert!(
        usage.contains_rect(chart),
        "the week chart {chart:?} is not inside the Usage card {usage:?}"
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

#[test]
fn update_is_beside_live_in_every_state() {
    // the maintainer, 2026-10-30: "can we have a button on it appear saying to restart or update or whatever"
    let mut h = board(WIDE);
    for newer in [false, true] {
        h.state().restart.newer.set(newer);
        settle(&mut h);
        let (button, live) = (
            h.get_by_label("Update").rect(),
            h.get_by_label("Live").rect(),
        );
        assert!(
            (button.center().y - live.center().y).abs() <= 2.0,
            "newer {newer}: the button is not on Live's row"
        );
        assert!(
            button.max.x <= live.min.x,
            "newer {newer}: the button is not left of Live"
        );
    }
}

#[test]
fn update_is_a_flat_item_and_greys_while_it_builds() {
    // the maintainer, 2026-11-05: picked "B flat item" from the three looks of the restart button
    let mut h = board(WIDE);
    h.state().restart.newer.set(true);
    settle(&mut h);
    assert!(
        h.query_by_label("Restart to update").is_none(),
        "the old words are still on the button"
    );
    let update = h.get_by_label("Update").rect();
    let status = h.get_by_label("Status").rect();
    assert!(
        (update.height() - status.height()).abs() <= 1.0,
        "not sized like Status: {update:?} {status:?}"
    );
    // building: the same place, greyed, and its room is the width the header counts on, the same in both faces
    let ctx = h.ctx.clone();
    let fits = prw_dev::restart::width(&ctx, h.state());
    assert!(
        update.width() + 8.0 <= fits + 0.5,
        "the room {fits} is less than the face {}",
        update.width() + 8.0
    );
    h.state_mut().restart.building = true;
    settle(&mut h);
    let building = h.get_by_label("Building…");
    assert!(
        building.accesskit_node().is_disabled(),
        "the building item is not greyed"
    );
    let room = prw_dev::restart::width(&ctx, h.state());
    assert!(
        (room - fits).abs() <= 1.0,
        "the room changes with the words: {fits} then {room}"
    );
    assert!(
        building.rect().width() + 8.0 <= room + 0.5,
        "the header counts {room}, the item takes {}",
        building.rect().width() + 8.0
    );
}

#[test]
fn pictures_of_the_update_item() {
    // (newer, Auto-update ticked, last build failed, builds, popup open, hover the button): the seven states of the mockup
    let states = [
        (false, true, false, false, false, false),
        (true, true, false, false, false, false),
        (true, true, false, false, true, true),
        (true, false, false, false, true, false),
        (true, true, true, false, true, false),
        (false, true, false, false, true, false),
        (true, true, false, true, false, false),
    ];
    for (n, (newer, auto, failed, building, open, hover)) in states.into_iter().enumerate() {
        let mut h = board(WIDE);
        h.state_mut().read = serde_json::json!({}).into();
        h.state().restart.newer.set(newer);
        h.state_mut().restart.tried = true; // no restart by itself
        h.state_mut().switches.insert("Auto-update".into(), auto);
        h.state_mut().restart.failed = failed;
        settle(&mut h);
        h.state_mut().restart.building = building;
        if open {
            h.get_by_label_contains("Update").click();
            for _ in 0..4 {
                settle(&mut h);
            }
            let both: Vec<_> = h.query_all_by_label("Update").map(|n| n.rect()).collect();
            let button = both
                .into_iter()
                .max_by(|a, b| a.min.y.total_cmp(&b.min.y))
                .expect("the popup's Update");
            let tick = h.get_by_label("Auto-update").rect();
            assert!(
                button.min.x > tick.max.x,
                "state {}: the Update button is not at the right: {button:?} {tick:?}",
                n + 1
            );
            assert!(
                button.max.x - tick.min.x < 260.0,
                "state {}: the popup is wider than the picture's",
                n + 1
            );
            if hover {
                h.hover_at(button.center());
                for _ in 0..6 {
                    settle(&mut h);
                }
            }
        }
        let top = h.get_by_label_contains("Live").rect();
        picture(
            &mut h,
            &format!("update-{}", n + 1),
            Some(Rect::from_min_max(
                egui::pos2(top.max.x - 330.0, 0.0),
                egui::pos2(top.max.x + 20.0, top.max.y + 160.0),
            )),
        );
    }
}

/// The Auto-update checkbox's box in the open Update popup, as painted: its fill and its edge
fn auto_update_box(auto: bool) -> (egui::Color32, egui::Stroke) {
    use eframe::egui::epaint::Shape;
    let mut h = board(WIDE);
    h.state_mut().read = serde_json::json!({}).into();
    h.state_mut().restart.tried = true; // no restart by itself
    h.state_mut().switches.insert("Auto-update".into(), auto);
    settle(&mut h);
    h.get_by_label_contains("Update").click();
    for _ in 0..4 {
        settle(&mut h);
    }
    let tick = h.get_by_label("Auto-update").rect();
    fn walk(shape: &Shape, tick: Rect, out: &mut Vec<(egui::Color32, egui::Stroke)>) {
        match shape {
            // the box is the small square at the left end of the checkbox
            Shape::Rect(r)
                if tick.contains_rect(r.rect)
                    && r.rect.width() < 20.0
                    && (r.rect.width() - r.rect.height()).abs() < 0.5 =>
            {
                out.push((r.fill, r.stroke))
            }
            Shape::Vec(all) => all.iter().for_each(|s| walk(s, tick, out)),
            _ => {}
        }
    }
    let mut found = vec![];
    for clipped in &h.output().shapes {
        walk(&clipped.shape, tick, &mut found);
    }
    assert_eq!(found.len(), 1, "one box on the checkbox, got {found:?}");
    found[0]
}

#[test]
fn the_auto_update_box_is_drawn_with_an_edge_when_off() {
    // the maintainer, 2026-11-20: "auto update checkbox is not visible, has no frame or background"
    for auto in [false, true] {
        let (fill, edge) = auto_update_box(auto);
        assert_eq!(
            edge,
            egui::Stroke::new(1.0, prw_dev::theme::LINE),
            "the box's edge, Auto-update {auto}"
        );
        assert_eq!(
            fill,
            prw_dev::theme::SURFACE,
            "the box's fill, Auto-update {auto}"
        );
    }
}
