// A busy mark that turns, like egui's Spinner but asking for a new frame every 33 ms, not every frame: thirty frames a
// second while one shows, none when none is in view (the item: no CPU while nothing changes).
use eframe::egui::{vec2, Color32, Pos2, Rect, Sense, Shape, Stroke, Ui};
use std::time::Duration;

/// Turns this often
const EVERY: Duration = Duration::from_millis(33);

/// The spinner
pub struct Spin;

impl Spin {
    /// A turning arc `size` wide in `colour`
    pub fn spinner(ui: &mut Ui, size: f32, colour: Color32) {
        let (rect, _) = ui.allocate_exact_size(vec2(size, size), Sense::hover());
        Self::paint(ui, rect, colour);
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
}

#[cfg(test)]
#[path = "tests/spin.rs"]
mod tests;
