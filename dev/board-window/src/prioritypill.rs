use crate::parts::pill;
use crate::reader::items::Priority;
use eframe::egui::Ui;
use prw_ui::theme::Tone;

const FAINT: f32 = 0.55;

pub(crate) struct PriorityPill(pub Priority);

impl PriorityPill {
    pub(crate) fn tone(&self) -> Tone {
        match self.0 {
            Priority::Urgent => Tone::Red,
            Priority::High => Tone::Violet,
            Priority::Medium | Priority::Low => Tone::Muted,
        }
    }

    pub(crate) fn show(&self, ui: &mut Ui) {
        if self.0 == Priority::Low {
            ui.scope(|ui| {
                ui.multiply_opacity(FAINT);
                pill(ui, self.0.label(), self.tone(), false);
            });
        } else {
            pill(ui, self.0.label(), self.tone(), false);
        }
    }
}
