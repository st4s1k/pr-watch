use crate::icons::Icon;
use crate::theme;
use crate::widgets;
use egui::{Align, Frame, Label, Layout, Margin, Response, RichText, Stroke, Ui, Vec2};
use std::time::Duration;

const COPIED_HOLD: f64 = 1.5;

pub struct CodeBlock;

impl CodeBlock {
    pub fn show(ui: &mut Ui, code: &str) -> Response {
        let t = theme::tokens(ui.ctx());
        let shown = Frame::new()
            .fill(t.code_bg)
            .stroke(Stroke::new(theme::KIT_STROKE, t.hair))
            .corner_radius(theme::CODE_CORNER)
            .inner_margin(Margin::symmetric(theme::SMALL_MARGIN, theme::TIGHT_MARGIN))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                let id = ui.next_auto_id();
                ui.skip_ahead_auto_ids(1);
                let now = ui.ctx().input(|input| input.time);
                let left = ui
                    .ctx()
                    .data(|data| data.get_temp::<f64>(id))
                    .map(|at| COPIED_HOLD - (now - at))
                    .filter(|left| *left > 0.0);
                let copied = left.is_some();
                if let Some(left) = left {
                    ui.ctx()
                        .request_repaint_after(Duration::from_secs_f64(left.max(0.1)));
                }
                ui.with_layout(Layout::right_to_left(Align::TOP), |ui| {
                    let (icon, tip) = if copied {
                        (Icon::Check, "Copied")
                    } else {
                        (Icon::Copy, "Copy code")
                    };
                    let square = Vec2::splat(theme::ICON_BUTTON.y);
                    if widgets::icon_button_sized(ui, icon, tip, tip, square, false).clicked() {
                        ui.ctx().copy_text(code.to_string());
                        ui.ctx().data_mut(|data| data.insert_temp(id, now));
                    }
                    ui.with_layout(Layout::top_down(Align::Min), |ui| {
                        ui.set_width(ui.available_width());
                        ui.add(
                            Label::new(
                                RichText::new(code)
                                    .monospace()
                                    .size(theme::CODE_SIZE)
                                    .color(t.text),
                            )
                            .wrap()
                            .selectable(true),
                        )
                    })
                    .inner
                })
                .inner
            });
        shown.response.union(shown.inner)
    }
}
