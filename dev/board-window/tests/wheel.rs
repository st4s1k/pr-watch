// Only a selected table takes the wheel (the maintainer, 2026-11-04: "scroll on tables should work only when the table is
// selected, with a highlight of some sort"). The wheel over a table that shows part of its rows moves it a row at a time, as the old terminal board did; `<` and `>`
// still move a whole window of rows, the footer follows, and at the first or last row the wheel scrolls the board
// (the maintainer, 2026-11-03: "whould be nice to scroll through tables when rows is not "all"").
mod common;
use common::{card, settle, texts_and_dots, H};

use board_window::reader::queue::QueueRow;
use board_window::theme::ACCENT;
use board_window::{saved, Board};
use eframe::egui::{self, vec2};
use egui_kittest::kittest::{By, Queryable};
use egui_kittest::Harness;

const KEY: &str = "RUST QUEUE";

fn board(high: f32) -> H {
    let mut r = saved();
    let rows = (1..=19)
        .map(|n| QueueRow { id: format!("r{n}"), title: format!("Row {n:02}"), n, ..QueueRow::default() })
        .collect();
    common::queue(&mut r, "rust", |q| q.rows = rows);
    let mut b = Board::new(r);
    for k in ["RUNNERS", "USAGE", "WAITING", "RELEASED", "FEATURES", "BUGS", "TESTS"] {
        b.folded.insert(k.to_string());
    }
    let mut h = Harness::builder()
        .with_size(vec2(700.0, high))
        .with_pixels_per_point(2.0)
        .with_render_cursor(false)
        .build_ui_state(|ui, b: &mut Board| b.ui(ui), b);
    settle(&mut h);
    h
}

/// The range the table's footer reads, "1–4 of 19"
fn range(h: &H) -> String {
    let frame = card(h, KEY).frame;
    texts_and_dots(h)
        .0
        .into_iter()
        .find(|t| t.words.contains(" of 19") && frame.contains_rect(t.rect))
        .map(|t| t.words)
        .expect("the table's range")
}

fn rows(h: &H) -> Vec<String> {
    let frame = card(h, KEY).frame;
    let mut all: Vec<_> = texts_and_dots(h).0.into_iter().filter(|t| t.words.starts_with("Row ") && frame.contains_rect(t.rect)).collect();
    all.sort_by(|a, b| a.rect.top().total_cmp(&b.rect.top()));
    all.into_iter().map(|t| t.words).collect()
}

fn wheel(h: &mut H, notches: f32) {
    let screen = h.ctx.content_rect();
    let at = texts_and_dots(h).0.into_iter().find(|t| t.words.starts_with("Row ") && screen.contains(t.rect.center())).expect("a row on screen").rect.center();
    h.hover_at(at);
    h.event(egui::Event::MouseWheel {
        unit: egui::MouseWheelUnit::Point,
        delta: vec2(0.0, -22.0 * notches),
        modifiers: egui::Modifiers::NONE,
        phase: egui::TouchPhase::Move,
        source: egui::MouseWheelSource::Wheel,
    });
    for _ in 0..12 {
        settle(h); // the wheel glides over a few frames
    }
}

/// A click on the table's range text: it selects the table and opens no row
fn select(h: &mut H) {
    let frame = card(h, KEY).frame;
    let at = texts_and_dots(h).0.into_iter().find(|t| t.words.contains(" of 19") && frame.contains_rect(t.rect)).expect("range").rect.center();
    h.hover_at(at);
    h.event(egui::Event::PointerButton { pos: at, button: egui::PointerButton::Primary, pressed: true, modifiers: egui::Modifiers::NONE });
    h.event(egui::Event::PointerButton { pos: at, button: egui::PointerButton::Primary, pressed: false, modifiers: egui::Modifiers::NONE });
    settle(h);
}

/// The 1 pt accent borders the last frame painted
fn borders(h: &H) -> usize {
    fn walk(s: &egui::Shape, n: &mut usize) {
        match s {
            egui::Shape::Rect(r) if r.stroke.color == ACCENT && r.stroke.width == 1.0 && r.fill.a() == 0 => *n += 1,
            egui::Shape::Vec(all) => all.iter().for_each(|s| walk(s, n)),
            _ => {}
        }
    }
    let mut n = 0;
    h.output().shapes.iter().for_each(|c| walk(&c.shape, &mut n));
    n
}

fn press(h: &mut H, name: &str) {
    h.query_all(By::new().label(name)).find(|n| card(h, KEY).frame.contains(n.rect().center())).expect("a page button").click();
    settle(h);
}

#[test]
fn the_wheel_moves_the_rows_a_row_at_a_time() {
    let mut h = board(900.0);
    select(&mut h);
    assert_eq!(range(&h), "1–4 of 19");
    let top = card(&h, KEY).frame.min.y;
    wheel(&mut h, 2.0);
    assert_eq!(range(&h), "3–6 of 19");
    assert_eq!(rows(&h), ["Row 03", "Row 04", "Row 05", "Row 06"]);
    assert_eq!(card(&h, KEY).frame.min.y, top, "the board did not scroll");
    wheel(&mut h, -1.0);
    assert_eq!(range(&h), "2–5 of 19");
}

#[test]
fn the_arrows_still_move_a_whole_window() {
    let mut h = board(900.0);
    press(&mut h, "Next page");
    assert_eq!(range(&h), "5–8 of 19");
    select(&mut h);
    wheel(&mut h, 1.0);
    assert_eq!(range(&h), "6–9 of 19");
    press(&mut h, "Previous page");
    assert_eq!(range(&h), "2–5 of 19");
}

#[test]
fn at_the_last_row_the_wheel_scrolls_the_board() {
    let mut h = board(840.0);
    let top = card(&h, KEY).frame.min.y;
    select(&mut h);
    wheel(&mut h, 40.0);
    assert_eq!(range(&h), "16–19 of 19");
    assert!(card(&h, KEY).frame.min.y < top, "the board did not scroll at the last row");
}

#[test]
fn an_unselected_table_leaves_the_wheel_to_the_board() {
    let mut h = board(840.0);
    let top = card(&h, KEY).frame.min.y;
    wheel(&mut h, 4.0);
    assert_eq!(range(&h), "1–4 of 19");
    assert!(card(&h, KEY).frame.min.y < top, "the board did not scroll");
    assert_eq!(borders(&h), 0);
}

#[test]
fn a_click_selects_a_table_and_outside_or_escape_deselects_it() {
    let mut h = board(900.0);
    select(&mut h);
    assert_eq!(borders(&h), 1, "a selected table has a border");
    let frame = card(&h, KEY).frame;
    common::picture(&mut h, "table-selected", Some(frame));
    let at = egui::pos2(10.0, 10.0);
    h.hover_at(at);
    h.event(egui::Event::PointerButton { pos: at, button: egui::PointerButton::Primary, pressed: true, modifiers: egui::Modifiers::NONE });
    h.event(egui::Event::PointerButton { pos: at, button: egui::PointerButton::Primary, pressed: false, modifiers: egui::Modifiers::NONE });
    settle(&mut h);
    assert_eq!(borders(&h), 0, "a click outside deselects");
    select(&mut h);
    h.key_press(egui::Key::Escape);
    settle(&mut h);
    assert_eq!(borders(&h), 0, "Esc deselects");
}
