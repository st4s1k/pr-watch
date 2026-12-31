use crate::theme;
use crate::widgets::{focus_visible, picked_shape_in};
use egui::{
    vec2, Align, Button, Color32, IntoAtoms, Layout, Response, Shape, Stroke, StrokeKind,
    TextWrapMode, Ui, Vec2,
};

pub(crate) struct MenuRow {
    pub picked: bool,
}

impl MenuRow {
    pub(crate) const PADDING: Vec2 = vec2(theme::PAD, theme::TIGHT_GAP);

    pub(crate) fn show<'a>(&self, ui: &mut Ui, words: impl IntoAtoms<'a>) -> Response {
        ui.with_layout(Layout::top_down_justified(Align::Min), |ui| {
            if ui.spacing().button_padding != Self::PADDING {
                ui.spacing_mut().button_padding = Self::PADDING;
            }
            let ground = ui.painter().add(Shape::Noop);
            let res = ui.add(
                Button::selectable(self.picked, words)
                    .fill(Color32::TRANSPARENT)
                    .stroke(Stroke::new(theme::KIT_STROKE, Color32::TRANSPARENT))
                    .wrap_mode(TextWrapMode::Extend),
            );
            ui.painter().set(ground, self.ground(ui, &res));
            res
        })
        .inner
    }

    fn ground(&self, ui: &Ui, res: &Response) -> Shape {
        let t = theme::tokens(ui.ctx());
        let corner = theme::corner();
        let visible = focus_visible(ui.ctx());
        let lit = res.hovered()
            || (res.has_focus() && visible)
            || res.is_pointer_button_down_on()
            || theme::forced_hover(ui.ctx());
        match (self.picked, lit) {
            (false, false) => Shape::Noop,
            (false, true) => {
                Shape::rect_filled(res.rect, corner, ui.visuals().widgets.hovered.bg_fill)
            }
            (true, false) => picked_shape_in(ui, res.rect, corner),
            (true, true) => Shape::Vec(vec![
                picked_shape_in(ui, res.rect, corner),
                Shape::rect_stroke(
                    res.rect,
                    corner,
                    Stroke::new(theme::KIT_STROKE, t.muted),
                    StrokeKind::Inside,
                ),
            ]),
        }
    }
}
