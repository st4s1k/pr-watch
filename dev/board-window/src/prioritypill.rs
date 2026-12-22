use crate::parts::pill;
use crate::reader::items::Priority;
use eframe::egui::Ui;
use prw_ui::theme::Tone;

pub struct PriorityPill(pub Priority);

impl PriorityPill {
    pub fn tone(&self) -> Tone {
        match self.0 {
            Priority::Urgent => Tone::Red,
            Priority::High => Tone::Violet,
            Priority::Medium | Priority::Low => Tone::Muted,
        }
    }

    pub fn show(&self, ui: &mut Ui) {
        pill(ui, self.0.label(), self.tone(), false);
    }
}
