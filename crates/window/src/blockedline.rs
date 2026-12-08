use crate::myprs::null_default;
use eframe::egui::{Color32, Label, RichText, Sense, Ui};
use prw_ui::theme;
use prw_ui::{controls, widgets};
use serde::Deserialize;

#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct BlockedLine {
    #[serde(deserialize_with = "null_default")]
    pub lead: String,
    #[serde(deserialize_with = "null_default")]
    pub key: String,
    #[serde(deserialize_with = "null_default")]
    pub url: String,
    #[serde(deserialize_with = "null_default")]
    pub rest: String,
    #[serde(deserialize_with = "null_default")]
    pub text: String,
    #[serde(deserialize_with = "null_default")]
    pub hover: String,
}

impl BlockedLine {
    pub fn show(&self, ui: &mut Ui, colour: Color32) {
        let words = |text: &str| {
            RichText::new(text)
                .font(theme::regular(theme::SUB_TEXT))
                .color(colour)
        };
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
