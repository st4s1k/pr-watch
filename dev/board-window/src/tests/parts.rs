use super::{cut, grid, time_tail};
use crate::theme::{regular, BODY};
use eframe::egui::{vec2, Color32};
use egui_kittest::kittest::Queryable;
use egui_kittest::Harness;

/// What `cut` makes of `words` in a room 90 pt wide: whether it was cut, and the harness to look at
fn in_a_small_room(words: &'static str) -> (bool, Harness<'static>) {
    let cut_it = std::rc::Rc::new(std::cell::Cell::new(false));
    let seen = cut_it.clone();
    let mut h = Harness::builder().with_size(vec2(90.0, 30.0)).build_ui(move |ui| {
        seen.set(cut(ui, words, regular(BODY), Color32::WHITE).1);
    });
    h.run();
    (cut_it.get(), h)
}

#[test]
fn a_time_at_the_end_stays_whole_in_a_small_room_and_a_note_without_one_is_cut() {
    let (was_cut, h) = in_a_small_room("Queued, last 14:41");
    assert!(was_cut);
    assert!(h.query_by_label("14:41").is_some(), "the time is a label of its own, whole");
    let (was_cut, h) = in_a_small_room("at this week's pace and a good deal more");
    assert!(was_cut);
    assert!(h.query_by_label("at this week's pace and a good deal more").is_some());
}

#[test]
fn a_small_grid_paints_no_stripe_on_its_second_row() {
    // the maintainer, 2026-11-14 02:53: "Off in all small grids" (the Usage popup's shaded Calendar row)
    let mut h = Harness::builder().with_size(vec2(160.0, 120.0)).build_ui(|ui| {
        grid(ui, "three rows", 2, |ui| {
            for _ in 0..3 {
                ui.allocate_space(vec2(60.0, 0.0)); // cells with no words, so only a stripe could colour a row
                ui.allocate_space(vec2(60.0, 0.0));
                ui.end_row();
            }
        });
    });
    h.run();
    let img = h.render().expect("render");
    // rows are CONTROL_HIGH high from the top of the content; the first and third rows never carry a stripe
    let band = |n: f32| (crate::theme::CONTROL_HIGH * (n + 0.5)) as u32 + 8; // 8: the root ui's margin
    let ground = *img.get_pixel(20, band(0.0));
    assert_eq!(*img.get_pixel(20, band(2.0)), ground);
    let mid = band(1.0);
    for x in 10..100 {
        assert_eq!(*img.get_pixel(x, mid), ground, "row 2 at x={x} is not the ground colour: a stripe");
    }
}

#[test]
fn time_tail_finds_the_time_and_its_day() {
    fn tail(w: &str) -> Option<&str> {
        time_tail(w).map(|at| &w[at..])
    }
    assert_eq!(tail("Queued, last 14:41"), Some("14:41"));
    assert_eq!(tail("Resets Mon 07:00"), Some("Mon 07:00"));
    assert_eq!(tail("yesterday 14:41"), Some("yesterday 14:41"));
    assert_eq!(tail("26 Sept 14:41"), Some("26 Sept 14:41"));
    assert_eq!(tail("Thu 4 Oct 07:00"), Some("Thu 4 Oct 07:00"));
    assert_eq!(tail("(out till 07:26)"), Some("07:26)"));
    assert_eq!(tail("Resets 26 Sept"), Some("26 Sept"));
    assert_eq!(tail("Resets Thu 4 Oct"), Some("Thu 4 Oct"));
    assert_eq!(tail("(back 26 Sept)"), Some("26 Sept)"));
    assert_eq!(tail("at this week's pace"), None);
    assert_eq!(tail("12 waiting"), None);
    assert_eq!(tail(""), None);
}
