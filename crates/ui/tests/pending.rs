use egui::{vec2, Button, Label, Rect};
use egui_kittest::kittest::Queryable;
use egui_kittest::Harness;
use prw_ui::theme;
use prw_ui::widgets::pending;
use std::cell::Cell;
use std::rc::Rc;

#[test]
fn a_waiting_part_in_a_full_wrapped_row_starts_the_next_row_inside_it() {
    let room = Rc::new(Cell::new(Rect::NOTHING));
    let kept = Rc::clone(&room);
    let mut h = Harness::builder()
        .with_size(vec2(400.0, 200.0))
        .build_ui(move |ui| {
            ui.allocate_ui(vec2(200.0, 120.0), |ui| {
                ui.set_max_width(200.0);
                kept.set(ui.max_rect());
                ui.horizontal_wrapped(|ui| {
                    ui.add_sized(vec2(180.0, 20.0), Label::new("a long place"));
                    pending(ui, true, |ui| {
                        ui.add_sized(vec2(60.0, 20.0), Button::new("Go"))
                    });
                });
            });
        });
    h.run();
    let room = room.get();
    let words = h.get_by_label("a long place").rect();
    let go = h.get_by_label("Go").rect();
    assert!(
        go.min.y >= words.max.y,
        "the button {go:?} starts on the row of the words {words:?}"
    );
    assert!(
        go.max.x <= room.min.x + 200.0 + 0.5,
        "the button {go:?} ends past the 200 px row {room:?}"
    );
}

#[test]
fn a_waiting_part_fades_only_itself() {
    let after = Rc::new(Cell::new(0.0));
    let seen = Rc::clone(&after);
    let inside = Rc::new(Cell::new(0.0));
    let faded = Rc::clone(&inside);
    let mut h = Harness::builder()
        .with_size(vec2(200.0, 100.0))
        .build_ui(move |ui| {
            ui.set_opacity(0.8);
            pending(ui, true, |ui| {
                faded.set(ui.opacity());
                ui.button("Go")
            });
            seen.set(ui.opacity());
        });
    h.run();
    assert!((inside.get() - theme::BUSY_OPACITY).abs() < 1e-4);
    assert!((after.get() - 0.8_f32).abs() < 1e-4);
}
