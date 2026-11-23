// A thin bar of equal parts, one for each step of a run: green done, blue running, amber held, grey to come, a hairline
// skipped. It has no words: the steps' names stand under it (DECISIONS "A PR card shows its review's stages").
use crate::theme::{self, Tone};
use egui::{self, CornerRadius, Pos2, Rect, Response, Role, Sense, Ui, WidgetInfo};

/// How far one step of the bar has got
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Seg {
    Done,
    Now,
    /// The running step of a paused run, or a step that waits for you
    Held,
    Wait,
    Skip,
}

impl Seg {
    fn colour(self, t: &theme::Palette) -> egui::Color32 {
        match self {
            Seg::Done => Tone::Green.colour(t),
            Seg::Now => Tone::Blue.colour(t),
            Seg::Held => Tone::Amber.colour(t),
            Seg::Wait => t.raised,
            Seg::Skip => t.hair,
        }
    }
}

/// The bar of `segs` across the width left, `STEP_BAR_HIGH` high. Its label names what the steps are (`what`, as
/// "Review steps") and says how many are done.
pub fn step_bar(ui: &mut Ui, what: &str, segs: &[Seg]) -> Response {
    let t = theme::tokens(ui.ctx());
    let size = egui::vec2(ui.available_width(), theme::STEP_BAR_HIGH);
    let (rect, response) = ui.allocate_exact_size(size, Sense::hover());
    let done = segs.iter().filter(|seg| **seg == Seg::Done).count();
    let label = format!("{what}: {done} of {} done", segs.len());
    response.widget_info(|| WidgetInfo::labeled(Role::ProgressIndicator, true, label.clone()));
    if segs.is_empty() || !ui.is_rect_visible(rect) {
        return response;
    }
    let gaps = theme::STEP_BAR_GAP * (segs.len() - 1) as f32;
    let each = ((rect.width() - gaps) / segs.len() as f32).max(0.0);
    for (at, seg) in segs.iter().enumerate() {
        let left = rect.left() + at as f32 * (each + theme::STEP_BAR_GAP);
        let part =
            Rect::from_min_size(Pos2::new(left, rect.top()), egui::vec2(each, rect.height()));
        let corner = CornerRadius::same(theme::STEP_BAR_CORNER);
        ui.painter().rect_filled(part, corner, seg.colour(t));
    }
    response
}
