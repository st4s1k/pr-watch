use crate::logrow::LogRow;
use eframe::egui::{Frame, Margin, RichText, Ui};
use num_traits::ToPrimitive;
use prw_ui::theme;
use prw_ui::widgets;

pub struct Pager;

impl Pager {
    pub fn show(ui: &mut Ui, page: usize, pages: usize) -> Option<usize> {
        if pages <= 1 {
            return None;
        }
        let t = theme::tokens(ui.ctx());
        ui.add_space(theme::ROW_GAP);
        let mut pressed = None;
        Frame::new()
            .inner_margin(Margin {
                left: LogRow::text_left().to_i8().unwrap_or(theme::PAD_MARGIN),
                ..Margin::ZERO
            })
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    let newer = ui
                        .add_enabled_ui(page > 1, |ui| widgets::link(ui, "Newer", false))
                        .inner;
                    if newer.clicked() {
                        pressed = Some(page - 1);
                    }
                    ui.label(RichText::new(format!("Page {page} of {pages}")).color(t.muted));
                    let older = ui
                        .add_enabled_ui(page < pages, |ui| widgets::link(ui, "Older", false))
                        .inner;
                    if older.clicked() {
                        pressed = Some(page + 1);
                    }
                });
            });
        pressed
    }
}
