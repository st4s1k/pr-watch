use crate::folds::Folds;
use crate::myprs::null_default;
use eframe::egui::{RichText, Ui};
use prw_ui::controls;
use prw_ui::theme;
use prw_ui::widgets::{self, FoldNote};
use serde::Deserialize;

#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct HandStep {
    #[serde(deserialize_with = "null_default")]
    pub text: String,
    #[serde(deserialize_with = "null_default")]
    pub ticked: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct HandSteps {
    #[serde(deserialize_with = "null_default")]
    pub word: String,
    #[serde(deserialize_with = "null_default")]
    pub done: bool,
    #[serde(deserialize_with = "null_default")]
    pub tickable: bool,
    #[serde(deserialize_with = "null_default")]
    pub steps: Vec<HandStep>,
}

pub struct HandView<'a> {
    pub key: &'a str,
    pub hand: &'a HandSteps,
}

impl HandView<'_> {
    pub fn ui(&self, ui: &mut Ui, folds: &mut Folds) -> Option<(String, bool)> {
        let hand = self.hand;
        let id = format!("hand:{}", self.key);
        let fold = Folds::merged(&id);
        let before = folds.open(&fold, !hand.done);
        let mut open = before;
        widgets::fold_header(ui, &hand.word, "", FoldNote::default(), None, &mut open);
        if open != before {
            folds.keep(&fold, open);
        }
        if !open {
            return None;
        }
        let t = theme::tokens(ui.ctx());
        let mut ticked = None;
        for step in &hand.steps {
            ui.horizontal(|ui| {
                ui.add_space(theme::PAD + theme::CARET);
                if hand.tickable {
                    let mut on = step.ticked;
                    if controls::checkbox(ui, &mut on, &step.text).changed() {
                        ticked = Some((step.text.clone(), on));
                    }
                } else {
                    ui.label(RichText::new(&step.text).color(t.muted));
                }
            });
        }
        ticked
    }
}
