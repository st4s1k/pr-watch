use crate::folds::Folds;
use eframe::egui::{RichText, TextWrapMode, Ui};
pub use prw_answers::handsteps::{HandStep, HandSteps};
use prw_types::PrNumber;
use prw_ui::controls;
use prw_ui::theme;
use prw_ui::widgets::{self, FoldNote};

pub struct HandView<'a> {
    pub key: &'a str,
    pub hand: &'a HandSteps,
    pub indent: f32,
    pub number: Option<PrNumber>,
}

impl<'a> HandView<'a> {
    pub fn plain(key: &'a str, hand: &'a HandSteps) -> Self {
        Self {
            key,
            hand,
            indent: 0.0,
            number: None,
        }
    }

    pub fn ui(&self, ui: &mut Ui, folds: &mut Folds) -> Option<(String, bool)> {
        let hand = self.hand;
        let id = format!("hand:{}", self.key);
        let fold = Folds::merged(&id);
        let before = folds.open(&fold, !hand.done);
        let mut open = before;
        let label = match self.number {
            Some(number) => format!("#{number} \u{b7} {}", hand.word),
            None => hand.word.clone(),
        };
        if self.indent > 0.0 {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = theme::NO_GAP;
                ui.add_space(self.indent);
                widgets::fold_header(ui, &label, "", FoldNote::default(), None, &mut open);
            });
        } else {
            widgets::fold_header(ui, &label, "", FoldNote::default(), None, &mut open);
        }
        if open != before {
            folds.keep(&fold, open);
        }
        if !open {
            return None;
        }
        let t = theme::tokens(ui.ctx());
        let mut ticked = None;
        ui.add_space(theme::ROW_GAP);
        ui.scope(|ui| {
            ui.spacing_mut().item_spacing.y = theme::ROW_GAP;
            for step in &hand.steps {
                ui.horizontal(|ui| {
                    ui.style_mut().wrap_mode = Some(TextWrapMode::Wrap);
                    ui.set_max_width((ui.available_width() - theme::PAD).max(theme::NO_GAP));
                    ui.add_space(self.indent + theme::HEAD_TEXT);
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
        });
        ui.add_space(theme::ROW_GAP);
        ticked
    }
}
