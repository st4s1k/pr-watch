use crate::myprs::null_default;
use crate::pending::{Control, Intent, Listed, Pending};
use crate::prw::CardAction;
use eframe::egui::{Response, RichText, Ui};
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
        let mut action = None;
        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing.y = theme::TIGHT_GAP;
            ui.horizontal(|ui| {
                let label = ui.label(RichText::new("Auto review").color(t.text));
                action = self.switch(ui, &label);
            });
            ui.label(RichText::new(&self.line.words).color(t.muted));
            if let Some(why) = self.pending.reason(&control, self.key) {
                widgets::refused(ui, why);
            }
        });
        action
    }

    pub fn show_in_grid(&self, ui: &mut Ui) -> Option<CardAction> {
        let t = theme::tokens(ui.ctx());
        let label = ui.label(RichText::new("Auto review").color(t.text));
        let mut action = None;
        ui.horizontal_wrapped(|ui| {
            action = self.switch(ui, &label);
            if !self.line.words.is_empty() {
                ui.label(RichText::new(&self.line.words).color(t.muted));
            }
        });
        ui.end_row();
        action
    }

    fn switch(&self, ui: &mut Ui, label: &Response) -> Option<CardAction> {
        let control = Control::PrAutoReview(self.list);
        let mut on = match self.pending.intent(&control, self.key) {
            Some(Intent::On(on)) => on,
            _ => self.line.on,
        };
        let waits = self.pending.waits(&control, self.key);
        let switch = widgets::pending(ui, waits, |ui| {
            widgets::switch(ui, &mut on, "Auto review").labelled_by(label.id)
        });
        switch.changed().then(|| CardAction::PrAutoReview {
            key: self.key.to_string(),
            repo: self.repo.to_string(),
            number: self.number,
            on,
        })
    }
}
