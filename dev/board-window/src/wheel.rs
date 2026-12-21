use crate::Board;
use eframe::egui::{self, Id, Rect, Ui};
use prw_ui::theme;

pub struct Wheel;

impl Wheel {
    pub fn select(ui: &Ui, b: &mut Board, key: &str, area: Rect) -> bool {
        let ctx = ui.ctx();
        let mine = b.selected.as_deref() == Some(key);
        let claimed = Id::unique("board-window-select-claimed");
        if let Some(at) = ctx.input(|i| {
            i.pointer
                .primary_clicked()
                .then(|| i.pointer.interact_pos())
                .flatten()
        }) {
            if area.contains(at) {
                let pass = ctx.cumulative_pass_nr();
                if ctx.data(|d| d.get_temp::<u64>(claimed)) != Some(pass) {
                    b.selected = Some(key.into());
                    ctx.data_mut(|d| d.insert_temp(claimed, pass));
                }
            } else if mine {
                b.selected = None;
            }
        }
        if mine && ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
            b.selected = None;
        }
        if b.selected.as_deref() != Some(key) {
            return false;
        }
        let t = theme::tokens(ctx);
        let outline = egui::Stroke::new(1.0, t.blue);
        ui.painter()
            .rect_stroke(area.expand(2.0), 3.0, outline, egui::StrokeKind::Outside);
        true
    }

    pub fn keep(ui: &Ui, area: Rect) {
        let ctx = ui.ctx();
        if ctx
            .input(|i| i.pointer.hover_pos())
            .is_some_and(|p| area.contains(p))
        {
            ctx.input_mut(|i| i.smooth_scroll_delta.y = 0.0);
        }
    }
}
