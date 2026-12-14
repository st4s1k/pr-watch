use crate::common::{self, board, card, next, painted, running, saved, settle, tall, WIDE};
use eframe::egui::accesskit::Role;
use eframe::egui::{self, pos2, Rect};
use egui_kittest::kittest::{By, NodeT, Queryable};
use prw_ui::tables::TableParts;
use serde_json::json;

const HEAD_HIGH: f32 = TableParts::HEAD_HIGH;
const MIN_COL: f32 = 30.0;
const MIN_TITLE: f32 = 60.0;

fn splitters_in(h: &common::H, frame: Rect) -> Vec<(String, Rect)> {
    let mut out: Vec<_> = h
        .query_all(By::new().role(Role::Splitter))
        .filter(|n| frame.contains(n.rect().center()))
        .map(|n| {
            let label = n.accesskit_node().label().unwrap_or_default();
            (label, n.rect())
        })
        .collect();
    out.sort_by(|a, b| a.1.min.x.total_cmp(&b.1.min.x));
    out
}

fn splitter_rect(h: &common::H, frame: Rect, name: &str) -> Rect {
    splitters_in(h, frame)
        .into_iter()
        .find(|(label, _)| label == name)
        .unwrap_or_else(|| panic!("no splitter {name} in {frame:?}"))
        .1
}

fn head_rect(h: &common::H, frame: Rect, label: &str) -> Rect {
    h.query_all(By::new().label(label).role(Role::Button))
        .find(|n| frame.contains(n.rect().center()))
        .unwrap_or_else(|| panic!("no header {label}"))
        .rect()
}

fn drag_splitter(h: &mut common::H, from: eframe::egui::Pos2, dx: f32) {
    let to = pos2(from.x + dx, from.y);
    h.drag_at(from);
    h.run_steps(2);
    h.hover_at(to);
    h.run_steps(2);
    h.drop_at(to);
    settle(h);
}

#[test]
fn resize_handles_sit_only_between_header_columns_never_on_outer_edge() {
    let h = board(WIDE);
    let frame = card(&h, "FEATURES QUEUE").frame;
    let splitters = splitters_in(&h, frame);
    let labels: Vec<&str> = splitters.iter().map(|(l, _)| l.as_str()).collect();
    assert_eq!(
        labels,
        [
            "Resize #",
            "Resize Name",
            "Resize Title",
            "Resize Priority",
            "Resize Size",
            "Resize Model",
            "Resize Effort",
            "Resize Est.",
        ],
        "dividers sit only between adjacent columns, never after Kind"
    );
    let first_row = h
        .get_by_label_contains(&common::first(&next(&saved(), "queue", 0)))
        .rect();
    for (label, rect) in &splitters {
        assert!(
            rect.height() <= HEAD_HIGH + 1.0,
            "{label} extends past the header: {rect:?}"
        );
        assert!(
            rect.max.y <= first_row.min.y,
            "{label} overlaps the first data row: {rect:?} vs {first_row:?}"
        );
    }
}

#[test]
fn dragging_dividers_including_title_trades_width_and_stays_inside_card() {
    let mut h = board(WIDE);
    let frame = card(&h, "FEATURES QUEUE").frame;
    let title_div = splitter_rect(&h, frame, "Resize Title");
    let prio_before = head_rect(&h, frame, "Priority");
    let kind_before = head_rect(&h, frame, "Kind");

    drag_splitter(&mut h, title_div.center(), -50.0);
    let frame_after = card(&h, "FEATURES QUEUE").frame;
    let title_div_after = splitter_rect(&h, frame_after, "Resize Title");
    let prio_after = head_rect(&h, frame_after, "Priority");
    let kind_after = head_rect(&h, frame_after, "Kind");

    assert!(
        title_div_after.center().x < title_div.center().x - 30.0,
        "Title border moved left: {title_div_after:?} vs {title_div:?}"
    );
    assert!(
        prio_after.center().x < prio_before.center().x - 10.0,
        "Priority grew into the space traded from Title: {prio_after:?} vs {prio_before:?}"
    );
    assert!(
        (kind_after.max.x - kind_before.max.x).abs() < 2.0,
        "right-hand column did not shift: {kind_after:?} vs {kind_before:?}"
    );
    assert!(
        kind_after.max.x <= frame_after.max.x,
        "Kind stayed inside the card: {kind_after:?} vs {frame_after:?}"
    );

    drag_splitter(&mut h, title_div_after.center(), 900.0);
    let frame_clamped = card(&h, "FEATURES QUEUE").frame;
    let title_div_clamped = splitter_rect(&h, frame_clamped, "Resize Title");
    let prio_div_clamped = splitter_rect(&h, frame_clamped, "Resize Priority");
    let kind_clamped = head_rect(&h, frame_clamped, "Kind");
    assert!(
        prio_div_clamped.center().x - title_div_clamped.center().x >= MIN_COL,
        "Priority clamped at MIN_COL: {title_div_clamped:?} .. {prio_div_clamped:?}"
    );
    assert!(
        kind_clamped.max.x <= frame_clamped.max.x,
        "over-dragging never overflows the card: {kind_clamped:?} vs {frame_clamped:?}"
    );

    drag_splitter(&mut h, title_div_clamped.center(), -900.0);
    let frame_min_title = card(&h, "FEATURES QUEUE").frame;
    let name_div = splitter_rect(&h, frame_min_title, "Resize Name");
    let title_div_min = splitter_rect(&h, frame_min_title, "Resize Title");
    assert!(
        title_div_min.center().x - name_div.center().x >= MIN_TITLE,
        "Title clamped at MIN_TITLE: {name_div:?} .. {title_div_min:?}"
    );
}

fn double_click_at(h: &mut common::H, at: egui::Pos2) {
    h.hover_at(at);
    h.step();
    for _ in 0..2 {
        for pressed in [true, false] {
            h.input_mut().events.push(egui::Event::PointerButton {
                pos: at,
                button: egui::PointerButton::Primary,
                pressed,
                modifiers: egui::Modifiers::NONE,
            });
        }
    }
    h.step();
}

#[test]
fn double_clicking_a_divider_auto_fits_the_column_inside_card() {
    let mut h = board(WIDE);
    let frame = card(&h, "FEATURES QUEUE").frame;
    let name_div0 = splitter_rect(&h, frame, "Resize Name");

    drag_splitter(&mut h, name_div0.center(), -60.0);
    let frame = card(&h, "FEATURES QUEUE").frame;
    let name_div_narrow = splitter_rect(&h, frame, "Resize Name");
    assert!(
        name_div_narrow.center().x < name_div0.center().x - 30.0,
        "Name narrowed before double-click: {name_div_narrow:?} vs {name_div0:?}"
    );

    double_click_at(&mut h, name_div_narrow.center());
    settle(&mut h);

    let frame_after = card(&h, "FEATURES QUEUE").frame;
    let name_div_fit = splitter_rect(&h, frame_after, "Resize Name");
    let kind_after = head_rect(&h, frame_after, "Kind");
    assert!(
        name_div_fit.center().x > name_div_narrow.center().x + 20.0,
        "double-click widened Name back to fit: {name_div_fit:?} vs {name_div_narrow:?}"
    );
    assert!(
        kind_after.max.x <= frame_after.max.x,
        "auto-fit stays inside the card: {kind_after:?} vs {frame_after:?}"
    );
}

#[test]
fn expanded_drawer_renders_below_row_with_zero_vertical_dividers_crossing_it() {
    let long = "A long done title that wraps cleanly across the full width of the drawer panel directly below its data row without any vertical column dividers slicing through it";
    let body = "Why: table dividers should never cross expanded row text or hijack hover cursors.";
    let mut read = saved();
    read["done"]["queue"] = json!({"Ok": [
        {"day": "10-29 12:00", "title": long, "sonar": "clean", "sha": "abc1234", "md": body},
    ]});
    let mut h = running(read, &prw_dev::Recorder::new(), WIDE);
    tall(&mut h);
    h.state_mut().selected = Some("FEATURES DONE".into());
    let row_title_before = h.get_by_label_contains(long).rect();
    h.get_by_label_contains(long).click();
    settle(&mut h);

    let frame = card(&h, "FEATURES DONE").frame;
    let title_rects: Vec<Rect> = h
        .query_all_by_label_contains(long)
        .map(|n| n.rect())
        .collect();
    assert_eq!(title_rects.len(), 2, "row strip + drawer title");
    let row_title = title_rects
        .iter()
        .copied()
        .min_by(|a, b| a.min.y.total_cmp(&b.min.y))
        .unwrap();
    let drawer_title = title_rects
        .iter()
        .copied()
        .max_by(|a, b| a.min.y.total_cmp(&b.min.y))
        .unwrap();
    let body_rect = h.get_by_label_contains(body).rect();

    assert!(
        (row_title.height() - row_title_before.height()).abs() < 1.0,
        "data row stays uniform height: {row_title:?} vs {row_title_before:?}"
    );
    assert!(
        drawer_title.min.y > row_title.max.y,
        "drawer renders below the row: {drawer_title:?} vs {row_title:?}"
    );
    assert!(
        body_rect.min.y >= drawer_title.max.y,
        "markdown body renders below the drawer title: {body_rect:?} vs {drawer_title:?}"
    );

    let drawer_band = drawer_title.min.y..=body_rect.max.y;
    for (label, rect) in splitters_in(&h, frame) {
        assert!(
            rect.max.y < row_title.min.y,
            "splitter {label} enters data rows or drawer: {rect:?}"
        );
    }
    let (_, lines) = painted(&h);
    let crossing: Vec<_> = lines
        .into_iter()
        .filter(|(ends, width)| {
            let (a, b) = (ends[0], ends[1]);
            let vertical = (a.x - b.x).abs() < 0.5 && (a.y - b.y).abs() > 2.0;
            let inside_x = a.x > drawer_title.min.x - 10.0 && a.x < frame.right() - 4.0;
            let lo = a.y.min(b.y);
            let hi = a.y.max(b.y);
            let hits_drawer = hi >= *drawer_band.start() && lo <= *drawer_band.end();
            *width > 0.0 && vertical && inside_x && hits_drawer
        })
        .collect();
    assert!(
        crossing.is_empty(),
        "vertical column dividers cross the expanded drawer: {crossing:?}"
    );
}
