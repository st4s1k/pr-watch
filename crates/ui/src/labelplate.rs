use crate::theme::{self, Palette};
use egui::{Color32, CornerRadius, Galley, Painter, Pos2, Rect, Vec2};
use std::sync::Arc;

pub struct LabelPlate;

impl LabelPlate {
    pub fn bounds(at: Pos2, size: Vec2) -> Rect {
        Rect::from_min_size(at, size).expand2(Vec2::new(theme::ROW_GAP, theme::NO_GAP))
    }

    pub fn backdrop(painter: &Painter, t: &Palette, rect: Rect) {
        painter.rect_filled(rect, CornerRadius::same(theme::CONTROL_CORNER), t.panel);
    }

    pub fn paint(
        painter: &Painter,
        t: &Palette,
        at: Pos2,
        galley: Arc<Galley>,
        ink: Color32,
    ) -> Rect {
        let rect = Self::bounds(at, galley.size());
        Self::backdrop(painter, t, rect);
        painter.galley(at, galley, ink);
        rect
    }
}
