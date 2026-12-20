use eframe::egui::{Color32, Label, RichText, Sense, Ui};
pub use prw_answers::mineparts::BlockedLine;
use prw_ui::theme;
use prw_ui::{controls, widgets};

pub trait BlockedLineUi {
    fn show(&self, ui: &mut Ui, colour: Color32);
}

impl BlockedLineUi for BlockedLine {
    fn show(&self, ui: &mut Ui, colour: Color32) {
        let words = |text: &str| RichText::new(text).color(colour);
        let line = ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = theme::NO_GAP;
            ui.add(Label::new(words(&self.lead)).selectable(false));
            controls::web_link(ui, &format!("{} ↗", self.key), &self.url);
            ui.add(Label::new(words(&self.rest)).selectable(false).truncate());
        });
        if !self.hover.is_empty() {
            widgets::tooltip(line.response.interact(Sense::hover()), &self.hover);
        }
    }
}
