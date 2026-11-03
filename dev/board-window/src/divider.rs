// A queue's divider rows (the maintainer, 2026-11-02): "VIP · N" over the VIP rows, a plain line under them. Not items:
// no hover, no click, no menu.
use crate::tables::{Cell, Col};
use crate::theme::{regular, LINE, SMALL, VIOLET};
use eframe::egui::{self, RichText};
use egui_extras::TableBody;

const HIGH: f32 = 18.0;

/// A divider row: a hairline across, and `words` in the Title column when there are some
pub fn divider(body: &mut TableBody, columns: &[Col], words: &str) {
    body.row(HIGH, |mut row| {
        for c in columns {
            row.col(|ui| {
                let half = ui.spacing().item_spacing.x / 2.0;
                let r = ui.max_rect().expand2(egui::vec2(half, 0.0));
                let mut p = ui.painter().clone();
                p.set_clip_rect(ui.clip_rect().expand2(egui::vec2(half, 1.0)));
                p.hline(r.x_range(), r.top() + 0.5, egui::Stroke::new(1.0, LINE));
                if c.cell == Cell::Title && !words.is_empty() {
                    ui.label(RichText::new(words).font(regular(SMALL)).color(VIOLET));
                }
            });
        }
    });
}
