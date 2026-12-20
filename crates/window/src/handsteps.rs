use crate::folds::Folds;
use eframe::egui::{RichText, Ui};
pub use prw_answers::handsteps::{HandStep, HandSteps};
use prw_ui::controls;
use prw_ui::theme;
use prw_ui::widgets::{self, FoldNote};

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
