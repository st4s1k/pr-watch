use eframe::egui::{Align, Layout, RichText, Ui};
use prw_ui::splitrow::SplitRow;
use prw_ui::theme;

const WAITS: &str = "Waits for you";

pub struct Stamp<'a> {
    pub waits: bool,
    pub time: &'a str,
}

impl Stamp<'_> {
    pub fn width(&self, ui: &Ui) -> f32 {
        let time = SplitRow::small_w(ui, self.time);
        if self.waits {
            SplitRow::small_w(ui, WAITS) + theme::SMALL_GAP + time
        } else {
            time
        }
    }

    pub fn show(&self, ui: &mut Ui) {
        let t = theme::tokens(ui.ctx());
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            ui.spacing_mut().item_spacing.x = theme::SMALL_GAP;
            ui.label(RichText::new(self.time).color(t.faint).small());
            if self.waits {
                ui.label(RichText::new(WAITS).color(t.amber).small().italics());
            }
        });
    }
}
