// A busy mark that turns, like egui's Spinner but asking for a new frame every 33 ms, not every frame: thirty frames a
// second while one shows, none when none is in view (the item: no CPU while nothing changes).
use eframe::egui::{vec2, Color32, Pos2, Rect, Sense, Shape, Stroke, Ui};
use std::time::Duration;

/// Turns this often
const EVERY: Duration = Duration::from_millis(33);

/// A turning arc `size` wide in `colour`
pub fn spinner(ui: &mut Ui, size: f32, colour: Color32) {
    let (rect, _) = ui.allocate_exact_size(vec2(size, size), Sense::hover());
    paint(ui, rect, colour);
}

/// The same arc painted in `rect`, for a mark that has already made room for it
pub fn paint(ui: &Ui, rect: Rect, colour: Color32) {
    let size = rect.width();
    let t = ui.input(|i| i.time);
    let start = (t * 3.0) as f32; // a turn about every two seconds
    let radius = size / 2.0 - 1.0;
    let points: Vec<Pos2> = (0..=12)
        .map(|i| {
            let a = start + i as f32 * 0.4;
            rect.center() + radius * vec2(a.cos(), a.sin())
        })
        .collect();
    ui.painter().add(Shape::line(points, Stroke::new(1.5, colour)));
    if ui.is_rect_visible(rect) {
        ui.ctx().request_repaint_after(EVERY);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use eframe::egui::ScrollArea;
    use egui_kittest::Harness;
    use std::sync::{Arc, Mutex};

    /// The soonest frame asked for over a few steps of a harness drawing `add`
    fn soonest(add: impl FnMut(&mut Ui) + 'static) -> Duration {
        let mut h = Harness::new_ui(add);
        let seen = Arc::new(Mutex::new(Duration::MAX));
        let s = seen.clone();
        h.ctx.set_request_repaint_callback(move |i| {
            let mut s = s.lock().unwrap();
            *s = (*s).min(i.delay);
        });
        h.run_steps(4);
        let d = *seen.lock().unwrap();
        d
    }

    #[test]
    fn a_spinner_in_view_asks_a_frame_every_33_ms() {
        let d = soonest(|ui| spinner(ui, 14.0, Color32::WHITE));
        assert!((Duration::from_millis(25)..=Duration::from_millis(40)).contains(&d), "{d:?}");
    }

    #[test]
    fn a_spinner_scrolled_out_of_view_asks_no_frame() {
        let d = soonest(|ui| {
            ScrollArea::vertical().max_height(100.0).show(ui, |ui| {
                ui.add_space(500.0);
                spinner(ui, 14.0, Color32::WHITE);
            });
        });
        assert_eq!(d, Duration::MAX);
    }
}
