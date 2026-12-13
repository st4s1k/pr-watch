use crate::common;
use common::saved;
use common::{board, card, click_in, drawn_from, first, fold, painted, quiet, settle, WIDE};

use eframe::egui::{vec2, Rect};
use egui_kittest::kittest::Queryable;
use prw_dev::{drawn, Board};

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
    let (sources, errors) = (card(&h, "SOURCES").frame, card(&h, "ERRORS").frame);
    let callout = common::band_rect(&h).max.y;
    assert!(
        errors.min.y - sources.max.y.max(callout) < 20.0,
        "Errors is not right under the top: {} under Sources",
        errors.min.y - sources.max.y.max(callout)
    );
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
    fold(&mut h, "Notifications");
    click_in(&mut h, "NOTIFICATIONS", "Mark all seen");
    settle(&mut h);
    assert!(
        !drawn(&h.ctx).iter().any(|d| d.key == "NOTIFICATIONS"),
        "Notifications stays with every note seen"
    );
}

#[test]
fn a_table_row_is_one_control_high_and_a_pill_is_smaller_than_its_row() {
    let harness = board(WIDE);
    let runners = card(&harness, "RUNNERS").frame;
    let named = |n: &str| {
        harness
            .query_all_by_label(n)
            .map(|x| x.rect())
            .find(|r| runners.contains(r.center()))
            .unwrap()
    };
    let (first_row, second_row) = (named("App bugs"), named("Tests"));
    assert!(
        (second_row.center().y - first_row.center().y - (ROW + GAP)).abs() <= 0.5,
        "a runner's row is not {ROW} high: {}",
        second_row.center().y - first_row.center().y - GAP
    );
    let read = saved();
    let next = read["queues"]["queue"]["rows"].as_array().unwrap();
    let (row_a, row_b) = (
        harness.get_by_label_contains(&first(&next[0])).rect(),
        harness.get_by_label_contains(&first(&next[1])).rect(),
    );
    assert!(
        (row_b.center().y - row_a.center().y - (ROW + GAP)).abs() <= 0.5,
        "a queue row is not {ROW} high: {}",
        row_b.center().y - row_a.center().y - GAP
    );
    let marks: Vec<_> = harness.query_all_by_label("M").collect();
    assert!(!marks.is_empty(), "no size mark");
    for mark in marks {
        assert!(
            mark.rect().height() < ROW - 2.0,
            "a size mark is as high as its row: {:?}",
            mark.rect()
        );
    }
}

#[test]
fn a_usage_figure_is_the_size_of_the_body() {
    let h = board(WIDE);
    let week = format!("{:.1} %", common::usage_of(&saved()).used().unwrap());
    let figure = h.get_by_label(&week).rect();
    assert!(
        figure.height() < 20.0,
        "a figure is {} high",
        figure.height()
    );
}

#[test]
fn the_share_of_the_week_fills_the_runners_card() {
    let h = board(860.0);
    let card = card(&h, "RUNNERS").frame;
    let ends: Vec<f32> = h
        .query_all_by_label_contains("%")
        .filter(|n| card.contains_rect(n.rect()))
        .map(|n| n.rect().max.x)
        .collect();
    assert!(ends.len() >= 5, "no % beside each runner's bar: {ends:?}");
    let far = ends.iter().copied().fold(f32::MIN, f32::max);
    assert!(
        card.max.x - far < 24.0,
        "the % is {} from the card's edge: the bar does not fill the card",
        card.max.x - far
    );
}

fn settings_step(width: f32) -> f32 {
    let mut h = drawn_from(Board::new(saved()), width);
    fold(&mut h, "Settings");
    settle(&mut h);
    settle(&mut h);
    let (a, b) = (
        h.get_by_label("runner plan model").rect(),
        h.get_by_label("bugs plan model").rect(),
    );
    b.min.y - a.min.y
}

#[test]
fn settings_is_one_row_for_each_runner_when_it_fits_and_two_when_it_does_not() {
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

const TITLE: f32 = 26.0;

#[test]
fn a_title_row_is_26_high_and_its_buttons_have_2_pt_of_air_above_and_below() {
    let h = board(1400.0);
    let runners = card(&h, "RUNNERS").frame;
    let row = Rect::from_min_size(runners.min, vec2(runners.width(), TITLE));
    for name in ["Pause all", "Stop all"] {
        let button = h
            .query_all_by_label(name)
            .map(|n| n.rect())
            .find(|r| row.contains_rect(*r))
            .unwrap_or_else(|| panic!("no {name} button in Runners' title row"));
        assert!(
            (button.min.y - row.min.y - 2.0).abs() <= 0.5
                && (row.max.y - button.max.y - 2.0).abs() <= 0.5,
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
    let all = drawn(&h.ctx);
    for key in [
        "RUNNERS",
        "USAGE",
        "NOTIFICATIONS",
        "ERRORS",
        "SESSIONS",
        "RELEASED",
        "FEATURES",
        "BUGS",
    ] {
        let f = card(&h, key).frame;
        let title = Rect::from_min_size(f.min, vec2(f.width(), TITLE));
        let flight = all
            .iter()
            .find(|d| d.key == format!("{key} IN FLIGHT"))
            .map(|d| d.frame);
        for &(r, filled, outline) in &rects {
            let wide = r.width() >= 0.8 * f.width() && r.width() <= f.width() + 4.0;
            let is_flight_box = flight.is_some_and(|fl| fl.expand(2.0).contains_rect(r));
            assert!(
                !(wide && outline > 0.0 && f.expand(2.0).contains_rect(r) && !is_flight_box),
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
fn a_line_separates_the_sections() {
    let h = board(1400.0);
    let (_, lines) = painted(&h);
    for key in [
        "NOTIFICATIONS",
        "ERRORS",
        "SESSIONS",
        "RELEASED",
        "BUGS",
        "TESTS",
    ] {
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
}

#[test]
fn the_builds_callout_is_a_flat_line_with_no_box() {
    let h = board(1400.0);
    let t = common::band_rect(&h);
    let (rects, _) = painted(&h);
    for &(r, filled, outline) in &rects {
        assert!(
            !((filled || outline > 0.0)
                && r.contains_rect(t)
                && r.width() > t.width() + 20.0
                && r.height() < 60.0),
            "the callout sits in a box, {r:?}"
        );
    }
}

#[test]
fn a_lane_s_in_flight_row_starts_a_little_below_its_title_row() {
    let h = board(1400.0);
    let lane = card(&h, "FEATURES").frame;
    let fl = card(&h, "FEATURES IN FLIGHT").frame;
    let gap = fl.top() - (lane.top() + TITLE);
    assert!(
        (5.0..=8.0).contains(&gap),
        "the in-flight row starts {gap} under the title row"
    );
}
