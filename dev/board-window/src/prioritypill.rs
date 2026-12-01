use crate::parts::pill;
use crate::reader::items::Priority;
use crate::theme::Tone;
use eframe::egui::Ui;

const FAINT: f32 = 0.55;

impl Priority {
    pub(crate) fn tone(self) -> Tone {
        match self {
            Priority::Urgent => Tone::Bad,
            Priority::High => Tone::Vip,
            Priority::Medium | Priority::Low => Tone::Plain,
        }
    }

    pub(crate) fn pill(self, ui: &mut Ui) {
        if self == Priority::Low {
            ui.scope(|ui| {
                ui.multiply_opacity(FAINT);
                pill(ui, self.label(), self.tone(), false);
            });
        } else {
            pill(ui, self.label(), self.tone(), false);
        }
    }
}
