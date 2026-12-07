use crate::pending::{Control, Intent, Listed, Pending};
use crate::prw::CardAction;
use eframe::egui::{RichText, Ui};
use prw_ui::theme;
use prw_ui::widgets;
use std::borrow::Cow;

pub struct InPlace<'a> {
    pending: &'a Pending,
    control: Control,
    target: Cow<'a, str>,
}

impl<'a> InPlace<'a> {
    pub fn of(pending: &'a Pending, action: &CardAction) -> Self {
        let (control, target) = action
            .keys()
            .into_iter()
            .next()
            .unwrap_or_else(|| (Control::Word(String::new()), String::new()));
        Self::at(pending, control, target)
    }

    pub fn listed(pending: &'a Pending, action: &CardAction, list: Listed) -> Self {
        let (control, target) = action
            .keys()
            .into_iter()
            .find(|(control, _)| control.list() == list)
            .unwrap_or_else(|| (Control::Word(String::new()), String::new()));
        Self::at(pending, control, target)
    }

    pub fn at(pending: &'a Pending, control: Control, target: impl Into<Cow<'a, str>>) -> Self {
        Self {
            pending,
            control,
            target: target.into(),
        }
    }

    pub fn words(&self) -> Option<&'static str> {
        match self.pending.intent(&self.control, &self.target)? {
            Intent::Words(words) => Some(words),
            Intent::On(_) | Intent::Picked(_) => None,
        }
    }

    pub fn picked(&self) -> Option<String> {
        match self.pending.intent(&self.control, &self.target)? {
            Intent::Picked(value) => Some(value),
            Intent::On(_) | Intent::Words(_) => None,
        }
    }

    pub fn waits(&self) -> bool {
        self.pending.waits(&self.control, &self.target)
    }

    pub fn draw(&self, ui: &mut Ui) -> bool {
        let Some(words) = self.words() else {
            return false;
        };
        let t = theme::tokens(ui.ctx());
        widgets::pending(ui, self.waits(), |ui| {
            ui.label(RichText::new(words).color(t.blue))
        });
        true
    }

    pub fn why(&self) -> Option<&'a str> {
        self.pending.reason(&self.control, &self.target)
    }

    pub fn reason(&self, ui: &mut Ui) {
        if let Some(why) = self.why() {
            widgets::refused(ui, why);
        }
    }
}
