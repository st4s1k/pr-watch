use crate::parts::pill;
use crate::reader::items::Priority;
use crate::theme::Tone;
use eframe::egui::Ui;

const FAINT: f32 = 0.55;

pub(crate) struct PriorityPill(pub Priority);

impl PriorityPill {
    pub(crate) fn tone(&self) -> Tone {
        match self.0 {
            Priority::Urgent => Tone::Bad,
            Priority::High => Tone::Vip,
            Priority::Medium | Priority::Low => Tone::Plain,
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
