// "Newer", "Page 2 of 3" and "Older" under a list that `prw` pages: Activity and Sessions draw it the same.
use eframe::egui::{RichText, Ui};
use prw_ui::theme;
use prw_ui::widgets;

pub struct Pager;

impl Pager {
    /// The pager, only with more than one page, each end off where there is no more. The page pressed, counted from 1.
    pub fn show(ui: &mut Ui, page: usize, pages: usize) -> Option<usize> {
        if pages <= 1 {
            return None;
        }
        let t = theme::tokens(ui.ctx());
        ui.add_space(theme::ROW_GAP);
        let mut pressed = None;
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
        pressed
    }
}
