// A busy mark that turns, like egui's Spinner but asking for a new frame every 200 ms, not every frame: a running lane
// then costs ten frames a second, not sixty (the item: no CPU while nothing changes).
use eframe::egui::{self, vec2, Color32, Pos2, Sense, Shape, Stroke, Ui};
use std::time::Duration;

/// Turns this often
const EVERY: Duration = Duration::from_millis(200);

/// A turning arc `size` wide in `colour`
pub fn spinner(ui: &mut Ui, size: f32, colour: Color32) {
    let (rect, _) = ui.allocate_exact_size(vec2(size, size), Sense::hover());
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
    ui.ctx().request_repaint_after(EVERY);
}
