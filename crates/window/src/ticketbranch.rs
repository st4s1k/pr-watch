use eframe::egui::{Pos2, Rect, Shape, Stroke, Ui};
use num_traits::ToPrimitive;
use prw_ui::theme;
use std::f32::consts::FRAC_PI_2;

const ARC_STEPS: u8 = 6;

pub struct Kid {
    pub rect: Rect,
    pub opens: bool,
}

pub struct Branch<'a> {
    pub head: Rect,
    pub indent: bool,
    pub kids: &'a [Kid],
}

impl Branch<'_> {
    pub fn paint(&self, ui: &Ui) {
        let Some((last, earlier)) = self.kids.split_last() else {
            return;
        };
        let t = theme::tokens(ui.ctx());
        let stroke = Stroke::new(theme::KIT_STROKE, t.faint);
        let off = if self.indent { theme::TREE_STEP } else { 0.0 };
        let caret = self.head.left() + theme::PAD + off;
        let x = caret + theme::CARET / 2.0;
        let top = self.head.top() + theme::ROW / 2.0 + theme::CARET / 2.0;
        let reach = caret + theme::TREE_STEP;
        let end_of = |kid: &Kid| {
            if kid.opens {
                reach
            } else {
                reach + theme::CARET - 2.0 * theme::TIGHT_GAP
            }
        };
        let middle = |kid: &Kid| kid.rect.top() + theme::ROW / 2.0;
        for kid in earlier {
            ui.painter().hline(x..=end_of(kid), middle(kid), stroke);
        }
        let cy = middle(last);
        let radius = theme::TREE_CORNER;
        let arc = (0..=ARC_STEPS).map(|step| {
            let angle = FRAC_PI_2 * step.to_f32().unwrap_or_default()
                / ARC_STEPS.to_f32().unwrap_or_default();
            Pos2::new(
                x + radius - radius * angle.cos(),
                cy - radius + radius * angle.sin(),
            )
        });
        let path: Vec<Pos2> = std::iter::once(Pos2::new(x, top))
            .chain(arc)
            .chain(std::iter::once(Pos2::new(end_of(last), cy)))
            .collect();
        ui.painter().add(Shape::line(path, stroke));
    }
}
