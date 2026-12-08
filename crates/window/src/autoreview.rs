use crate::myprs::null_default;
use crate::pending::{Control, Intent, Listed, Pending};
use crate::prw::CardAction;
use eframe::egui::{RichText, Ui};
use prw_ui::theme;
use prw_ui::widgets;
use serde::Deserialize;

#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct AutoReviewLine {
    #[serde(deserialize_with = "null_default")]
    pub on: bool,
    #[serde(deserialize_with = "null_default")]
    pub words: String,
}

pub struct AutoReviewRow<'a> {
    pub key: &'a str,
    pub repo: &'a str,
    pub number: prw_types::PrNumber,
    pub line: &'a AutoReviewLine,
    pub pending: &'a Pending,
    pub list: Listed,
}

impl AutoReviewRow<'_> {
    pub fn show(&self, ui: &mut Ui) -> Option<CardAction> {
        let t = theme::tokens(ui.ctx());
        let control = Control::PrAutoReview(self.list);
        let mut on = match self.pending.intent(&control, self.key) {
            Some(Intent::On(on)) => on,
            _ => self.line.on,
        };
        let waits = self.pending.waits(&control, self.key);
        let mut action = None;
        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing.y = theme::TIGHT_GAP;
            ui.horizontal(|ui| {
                let label = ui.label(RichText::new("Auto review").color(t.text));
                let switch = widgets::pending(ui, waits, |ui| {
                    widgets::switch(ui, &mut on, "Auto review").labelled_by(label.id)
                });
                if switch.changed() {
                    action = Some(CardAction::PrAutoReview {
                        key: self.key.to_string(),
                        repo: self.repo.to_string(),
                        number: self.number,
                        on,
                    });
                }
            });
            ui.label(RichText::new(&self.line.words).color(t.muted));
            if let Some(why) = self.pending.reason(&control, self.key) {
                widgets::refused(ui, why);
            }
        });
        action
    }
}
