use crate::theme;
use egui::{vec2, Align2, Color32, Pos2, Rect, Sense, Shape, Stroke, Ui};
use num_traits::ToPrimitive;
use std::time::Duration;

const EVERY: Duration = Duration::from_millis(100);

pub struct Spin;

impl Spin {
    pub fn spinner(ui: &mut Ui, size: f32, colour: Color32) {
        let (rect, _) = ui.allocate_exact_size(vec2(size, size), Sense::hover());
        Self::paint(ui, rect, colour);
    }

    pub fn paint(ui: &Ui, rect: Rect, colour: Color32) {
        if theme::reduced_motion(ui.ctx()) {
            ui.painter().text(
                rect.center(),
                Align2::CENTER_CENTER,
                "\u{2026}",
                theme::regular(rect.width().clamp(8.0, theme::BODY)),
                colour,
            );
            return;
        }
        let size = rect.width();
        let t = ui.input(|i| i.time);
        let start = (t * 3.0).to_f32().unwrap_or_default();
        let radius = size / 2.0 - 1.0;
        let points: Vec<Pos2> = (0..=12u8)
            .map(|i| {
                let a = start + f32::from(i) * 0.4;
                rect.center() + radius * vec2(a.cos(), a.sin())
            })
            .collect();
        ui.painter()
            .add(Shape::line(points, Stroke::new(1.5, colour)));
        if ui.is_rect_visible(rect) {
            ui.ctx().request_repaint_after(EVERY);
        }
    }
}
