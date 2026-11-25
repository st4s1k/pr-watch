// The board scrolls by key (the item, 2026-10-30; the terminal board's input.ts did): Up and Down a row, PageUp and
// PageDown a window less a row, Home and End to the ends. Nothing scrolls while a box has the keyboard.
mod common;
use common::saved;
use common::{card, drawn_from, running, settle, H};
use eframe::egui::{self, accesskit::Role, Key};
use egui_kittest::kittest::{By, Queryable};
use prw_dev::{Board, Recorder};

const HIGH: f32 = 600.0;

fn window() -> H {
    let mut h = drawn_from(Board::new(saved()), 1100.0);
    h.set_size(egui::vec2(1100.0, HIGH));
    settle(&mut h);
    h
}

/// Where the top card's top is: it moves up as the board scrolls down
fn top(h: &H) -> f32 {
    card(h, "RUNNERS").frame.min.y
}

#[test]
fn down_moves_a_row_and_page_down_a_window_less_a_row() {
    let mut h = window();
    let start = top(&h);
    h.key_press(Key::ArrowDown);
    settle(&mut h);
    assert!(
        (start - top(&h) - 22.0).abs() < 0.5,
        "a row: {}",
        start - top(&h)
    );
    let was = top(&h);
    h.key_press(Key::PageDown);
    settle(&mut h);
    let moved = was - top(&h);
    assert!(
        moved > HIGH / 2.0 && moved < HIGH,
        "a window less a row: {moved}"
    );
    h.key_press(Key::ArrowUp);
    settle(&mut h);
    assert!((was - moved + 22.0 - top(&h)).abs() < 0.5);
}

#[test]
fn home_and_end_go_to_the_ends() {
    let mut h = window();
    let start = top(&h);
    h.key_press(Key::End);
    settle(&mut h);
    assert!(top(&h) < start - 1000.0, "the end is far down");
    h.key_press(Key::Home);
    settle(&mut h);
    assert!((top(&h) - start).abs() < 0.5, "back at the top");
}

#[test]
fn no_key_scrolls_while_a_box_has_the_keyboard() {
    let mut r = saved();
    common::usage(&mut r, |u| {
        u.gate.mode = prw_dev::reader::gaterule::Mode::Auto
    });
    let mut h = running(r, &Recorder::new(), 1100.0);
    h.set_size(egui::vec2(1100.0, HIGH));
    settle(&mut h);
    let start = top(&h);
    h.query_all(By::new().role(Role::SpinButton))
        .next()
        .expect("a number box")
        .click();
    settle(&mut h);
    h.key_press(Key::PageDown);
    h.key_press(Key::End);
    settle(&mut h);
    assert!(
        (top(&h) - start).abs() < 0.5,
        "the board stayed: {}",
        start - top(&h)
    );
}
