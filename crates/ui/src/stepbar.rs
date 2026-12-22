use crate::theme::{self, Tone};
use egui::{self, CornerRadius, Pos2, Rect, Response, Role, Sense, Ui, WidgetInfo};
use num_traits::ToPrimitive;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Seg {
    Done,
    Now,
    Held,
    Wait,
    Skip,
}

impl Seg {
    pub fn colour(self, t: &theme::Palette) -> egui::Color32 {
        match self {
            Seg::Done => Tone::Green.colour(t),
            Seg::Now => Tone::Blue.colour(t),
            Seg::Held => Tone::Amber.colour(t),
            Seg::Wait => t.raised_edge,
            Seg::Skip => t.hair,
        }
    }
}

pub fn step_parts(bar: Rect, count: usize) -> impl Iterator<Item = Rect> {
    let gaps = theme::STEP_BAR_GAP * count.saturating_sub(1).to_f32().unwrap_or_default();
    let each = ((bar.width() - gaps) / count.max(1).to_f32().unwrap_or_default()).max(0.0);
    (0..count).map(move |at| {
        let left = bar.left() + at.to_f32().unwrap_or_default() * (each + theme::STEP_BAR_GAP);
        Rect::from_min_size(Pos2::new(left, bar.top()), egui::vec2(each, bar.height()))
    })
}

pub fn step_bar(ui: &mut Ui, what: &str, segs: &[Seg]) -> Response {
    let t = theme::tokens(ui.ctx());
    let size = egui::vec2(ui.available_width(), theme::STEP_BAR_HIGH);
    let (rect, response) = ui.allocate_exact_size(size, Sense::hover());
    let done = segs.iter().filter(|seg| **seg == Seg::Done).count();
    let label = format!("{what}: {done} of {} done", segs.len());
    response.widget_info(|| WidgetInfo::labeled(Role::ProgressIndicator, true, label.clone()));
    if !ui.is_rect_visible(rect) {
        return response;
    }
    for (part, seg) in step_parts(rect, segs.len()).zip(segs) {
        let corner = CornerRadius::same(theme::STEP_BAR_CORNER);
        ui.painter().rect_filled(part, corner, seg.colour(t));
    }
    response
}
