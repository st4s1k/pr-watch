// The tight look (the maintainer, 2026-10-29 and 30, on the live window: "too much spacing in the runner", "a lot of
// unnecessary spacing, I want compact content, but padding around and inside cards", "this devboard is not web UI ...
// it is a technical instrument", "notifications should hide if empty", "share of the week could fill the empty
// space", "for the settings, maybe adaptive?"): a table row and a control are 22 pt high, a figure is the body's size,
// a pill is smaller than its row, Notifications is not drawn with nothing new, the runners' share bar fills its card,
// and Settings is one row for each runner when its card is wide enough for that and two when it is not.
// Then, on the first mock (the maintainer, 2026-10-30, quiz): no framed box inside a card's body, a 26 pt title row so
// a 22 pt button has air above and below, and flat sections, not windows: the cards "look like windows inside some
// environment", so the board is one surface, each card a title row and its body, a thin line between sections.
mod common;
use common::{board, card, click_in, drawn_from, first, fold, quiet, settle, WIDE};

use board_window::{drawn, saved, Board};
use eframe::egui::{vec2, Pos2, Rect, Shape};
use egui_kittest::kittest::Queryable;
use egui_kittest::Harness;

/// A control and a table row, in points (theme.rs CONTROL_HIGH), and the gap a card's body keeps between its rows
const ROW: f32 = 22.0;
const GAP: f32 = 3.0;

#[test]
fn notifications_is_not_drawn_with_nothing_new_and_errors_moves_up() {
    let h = drawn_from(Board::new(quiet()), 1400.0);
    assert!(
        !drawn(&h.ctx).iter().any(|d| d.key == "NOTIFICATIONS"),
        "Notifications is drawn with nothing new"
    );
    assert!(h.query_by_label("fold Notifications").is_none());
    let (usage, errors) = (card(&h, "USAGE").frame, card(&h, "ERRORS").frame);
    // the air over and under the line between them, 13 pt: less than a card in between would take
    assert!(
        errors.min.y - usage.max.y < 16.0,
        "Errors is not right under the top: {} under Usage",
        errors.min.y - usage.max.y
    );
    // with something new it is there, as wide as the cards under both columns
    let h = board(1400.0);
    let notes = card(&h, "NOTIFICATIONS").frame;
    assert!(
        notes.width() > 800.0,
        "Notifications is not drawn with notes"
    );
}

#[test]
fn notifications_goes_when_all_are_seen() {
    let mut h = board(WIDE);
    fold(&mut h, "Notifications"); // starts folded; its action shows open
    click_in(&mut h, "NOTIFICATIONS", "Mark all seen");
    settle(&mut h);
    assert!(
        !drawn(&h.ctx).iter().any(|d| d.key == "NOTIFICATIONS"),
        "Notifications stays with every note seen"
    );
}

#[test]
fn a_table_row_is_one_control_high_and_a_pill_is_smaller_than_its_row() {
    let h = board(WIDE);
    // the runners' rows: the step from one name to the next is a row and the gap
    let (a, b) = (
        h.get_by_label("Bug runner").rect(),
        h.get_by_label("Tests runner").rect(),
    );
    assert!(
        (b.center().y - a.center().y - (ROW + GAP)).abs() <= 0.5,
        "a runner's row is not {ROW} high: {}",
        b.center().y - a.center().y - GAP
    );
    // a queue's rows
    let read = saved();
    let next = read["queue"]["next"].as_array().unwrap();
    let (x, y) = (
        h.get_by_label_contains(&first(&next[0])).rect(),
        h.get_by_label_contains(&first(&next[1])).rect(),
    );
    assert!(
        (y.center().y - x.center().y - (ROW + GAP)).abs() <= 0.5,
        "a queue row is not {ROW} high: {}",
        y.center().y - x.center().y - GAP
    );
    // the size mark in a row
    let marks: Vec<_> = h.query_all_by_label("M").collect();
    assert!(!marks.is_empty(), "no size mark");
    for m in marks {
        assert!(
            m.rect().height() < ROW - 2.0,
            "a size mark is as high as its row: {:?}",
            m.rect()
        );
    }
}

#[test]
fn a_usage_figure_is_the_size_of_the_body() {
    let h = board(WIDE);
    let week = format!("{:.1} %", saved()["usage"]["week_used"].as_f64().unwrap());
    let figure = h.get_by_label(&week).rect();
    // a 24 pt figure was 29 pt high; the body's 13 pt is about 16
    assert!(
        figure.height() < 20.0,
        "a figure is {} high",
        figure.height()
    );
}

#[test]
fn the_share_of_the_week_fills_the_runners_card() {
    // the maintainer, 2026-10-30, on a window about 860 pt wide: "a lot of unused space, share of the week could fill
    // the empty space": the bar takes what the column leaves, the % at its right end
    let h = board(860.0);
    let card = card(&h, "RUNNERS").frame;
    let ends: Vec<f32> = h
        .query_all_by_label_contains("%")
        .filter(|n| card.contains_rect(n.rect()))
        .map(|n| n.rect().max.x)
        .collect();
    assert!(ends.len() >= 5, "no % beside each runner's bar: {ends:?}");
    let far = ends.iter().cloned().fold(f32::MIN, f32::max);
    assert!(
        card.max.x - far < 24.0,
        "the % is {} from the card's edge: the bar does not fill the card",
        card.max.x - far
    );
}

/// The y of two runners' plan-model dropdowns, and so how many rows a runner's settings take
fn settings_step(width: f32) -> f32 {
    let mut h = drawn_from(Board::new(saved()), width);
    fold(&mut h, "Settings"); // folded at first
    settle(&mut h); // the dropdowns are drawn once, then the row's width is known
    settle(&mut h);
    let (a, b) = (
        h.get_by_label("runner plan model").rect(),
        h.get_by_label("bugs plan model").rect(),
    );
    b.min.y - a.min.y
}

#[test]
fn settings_is_one_row_for_each_runner_when_it_fits_and_two_when_it_does_not() {
    // the maintainer, 2026-10-30: "for the settings, maybe adaptive? one row if it fits, two rows if doesnt?" The width
    // the row needs is measured from the dropdowns, not a fixed breakpoint
    let wide = settings_step(860.0);
    assert!(
        (wide - (ROW + GAP)).abs() <= 0.5,
        "on a wide card a runner's settings are not one {ROW} high row: {wide}"
    );
    let narrow = settings_step(470.0);
    assert!(
        narrow > 2.0 * ROW,
        "on a narrow card a runner's settings are not two rows: {narrow}"
    );
}

/// A section's title row, in points (cards.rs TITLE_HIGH)
const TITLE: f32 = 26.0;

/// What the last frame painted: each rectangle (its place, whether it is filled, the width of its outline) and each
/// straight line (its two ends, its width)
type Painted = (Vec<(Rect, bool, f32)>, Vec<([Pos2; 2], f32)>);

fn painted(h: &Harness<'static, Board>) -> Painted {
    fn walk(shape: &Shape, out: &mut Painted) {
        match shape {
            Shape::Rect(r) => out.0.push((r.rect, r.fill.a() > 0, r.stroke.width)),
            Shape::LineSegment { points, stroke } => out.1.push((*points, stroke.width)),
            Shape::Vec(all) => all.iter().for_each(|s| walk(s, out)),
            _ => {}
        }
    }
    let mut out = (vec![], vec![]);
    for clipped in &h.output().shapes {
        walk(&clipped.shape, &mut out);
    }
    out
}

#[test]
fn a_title_row_is_26_high_and_its_buttons_have_2_pt_of_air_above_and_below() {
    // the maintainer, 2026-10-30: Pause and Stop sat against the edges of the title bar. They are 22 pt high, the row 26
    let h = board(1400.0);
    let runners = card(&h, "RUNNERS").frame;
    let row = Rect::from_min_size(runners.min, vec2(runners.width(), TITLE));
    for name in ["Pause", "Stop"] {
        let button = h
            .query_all_by_label(name)
            .map(|n| n.rect())
            .find(|r| row.contains_rect(*r))
            .unwrap_or_else(|| panic!("no {name} button in Runners' title row"));
        assert!(
            (button.min.y - row.min.y - 2.0).abs() <= 0.5 && (row.max.y - button.max.y - 2.0).abs() <= 0.5,
            "{name} has {} above and {} below it, not 2 pt",
            button.min.y - row.min.y,
            row.max.y - button.max.y
        );
    }
}

#[test]
fn a_section_has_no_frame_no_title_bar_fill_and_no_framed_box_in_its_body() {
    let h = board(1400.0);
    let (rects, _) = painted(&h);
    for key in [
        "RUNNERS", "USAGE", "NOTIFICATIONS", "ERRORS", "WAITING", "SESSIONS", "RELEASED", "FEATURES", "BUGS",
    ] {
        let f = card(&h, key).frame;
        let title = Rect::from_min_size(f.min, vec2(f.width(), TITLE));
        for &(r, filled, outline) in &rects {
            // as wide as the section: its frame, a box round Usage's chart, a fill under its title. A button or a
            // dropdown is narrower; the window's own fill is wider
            let wide = r.width() >= 0.8 * f.width() && r.width() <= f.width() + 4.0;
            assert!(
                !(wide && outline > 0.0 && f.expand(2.0).contains_rect(r)),
                "{key}: a framed box, {r:?}, in or round it"
            );
            assert!(
                !(wide && filled && r.intersect(title).height() > 4.0),
                "{key}: a fill under its title row, {r:?}"
            );
        }
    }
}

#[test]
fn a_line_separates_the_sections_and_the_two_columns_are_split_by_one() {
    let h = board(1400.0);
    let (_, lines) = painted(&h);
    for key in ["NOTIFICATIONS", "ERRORS", "WAITING", "SESSIONS", "RELEASED", "BUGS", "TESTS"] {
        let f = card(&h, key).frame;
        let over = lines.iter().any(|(ends, width)| {
            let (a, b) = (ends[0], ends[1]);
            *width > 0.0
                && (a.y - b.y).abs() < 0.1
                && (f.top() - 12.0..f.top()).contains(&a.y)
                && a.x.min(b.x) <= f.left()
                && a.x.max(b.x) >= f.right()
        });
        assert!(over, "no line over {key}");
    }
    // Runners and Usage sit side by side: the gap between them has one line down it, as high as both
    let (runners, usage) = (card(&h, "RUNNERS").frame, card(&h, "USAGE").frame);
    let between = lines.iter().any(|(ends, width)| {
        let (a, b) = (ends[0], ends[1]);
        *width > 0.0
            && (a.x - b.x).abs() < 0.1
            && a.x > runners.max.x
            && a.x < usage.min.x
            && (a.y - b.y).abs() >= runners.height().max(usage.height())
    });
    assert!(between, "no line between the two columns");
}

#[test]
fn the_builds_callout_is_a_flat_amber_line_with_no_box() {
    // the maintainer, 2026-10-30, on the redrawn sheets: the callout is a line in its tone, not a boxed wash
    let h = board(1400.0);
    let t = h.get_by_label("Builds wait for room").rect();
    let (rects, _) = painted(&h);
    // a box round the line is a few points higher than it; the window's own surface is not it
    for &(r, filled, outline) in &rects {
        assert!(
            !((filled || outline > 0.0) && r.contains_rect(t) && r.width() > t.width() + 20.0 && r.height() < 60.0),
            "the callout sits in a box, {r:?}"
        );
    }
}

#[test]
fn a_lane_s_in_flight_row_starts_a_little_below_its_title_row() {
    // the maintainer, 2026-10-30: the gap between a lane's cards, not flush against the title row
    let h = board(1400.0);
    let lane = card(&h, "FEATURES").frame;
    let fl = card(&h, "FEATURES IN FLIGHT").frame;
    let gap = fl.top() - (lane.top() + TITLE);
    assert!((5.0..=8.0).contains(&gap), "the in-flight row starts {gap} under the title row");
}
