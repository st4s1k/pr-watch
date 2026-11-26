use crate::answerbox::{AnswerBox, HINT};
use crate::draftfold::DraftFold;
use crate::folds::Folds;
use crate::inplace::InPlace;
use crate::pending::Pending;
use crate::prw::{CardAction, TicketPress};
use crate::ticketasks::TicketAsks;
use crate::tickets::{CardDialog, CardQuestion, TicketCard, TicketRow};
use eframe::egui::{RichText, Ui};
use prw_ui::theme;
use prw_ui::widgets;

const FIELD: &str = "Your answer";
const SEND: &str = "Send your answer";

pub struct CardQuestions<'a> {
    pub row: &'a TicketRow,
    pub version: &'a str,
    pub pending: &'a Pending,
}

impl CardQuestions<'_> {
    pub fn show(
        &self,
        ui: &mut Ui,
        card: &TicketCard,
        folds: &mut Folds,
        asks: &mut TicketAsks,
    ) -> Option<CardAction> {
        let mut pressed = None;
        if let Some(dialog) = &card.dialog {
            pressed = self.dialog(ui, dialog);
        }
        if !card.questions.is_empty() {
            Self::heading(ui, "Question");
            let keyed =
                card.questions.len() > 1 || card.questions.iter().any(|q| q.key != self.row.key);
            for question in &card.questions {
                if let Some(press) = self.question(ui, question, keyed, folds, asks) {
                    pressed = Some(press);
                }
            }
        }
        pressed
    }

    fn heading(ui: &mut Ui, words: &str) {
        let t = theme::tokens(ui.ctx());
        ui.label(RichText::new(words).color(t.muted).strong());
    }

    fn action(key: &str, version: &str, press: TicketPress) -> CardAction {
        CardAction::Ticket {
            key: key.to_string(),
            version: version.to_string(),
            press,
        }
    }

    fn dialog(&self, ui: &mut Ui, dialog: &CardDialog) -> Option<CardAction> {
        let t = theme::tokens(ui.ctx());
        Self::heading(ui, "In its window");
        ui.horizontal_wrapped(|ui| {
            ui.label(RichText::new(&dialog.text).color(t.text));
            if dialog.of > 1 {
                ui.label(
                    RichText::new(format!("\u{b7} {} of {}", dialog.n + 1, dialog.of))
                        .color(t.muted),
                );
            }
        });
        if dialog.multi {
            ui.label(
                RichText::new(format!(
                    "{} \u{b7} several choices: answer it in its window",
                    dialog.choices.join(" \u{b7} ")
                ))
                .color(t.muted),
            );
            return None;
        }
        let mut pressed = None;
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = theme::WIDE_GAP;
            for (n, choice) in dialog.choices.iter().enumerate() {
                let press = TicketPress::Choose {
                    id: dialog.id.clone(),
                    question: dialog.n,
                    choice: n,
                };
                let action = Self::action(&self.row.key, self.version, press);
                let place = InPlace::of(self.pending, &action);
                if !place.draw(ui) && widgets::link(ui, choice, false).clicked() {
                    pressed = Some(action);
                }
                place.reason(ui);
            }
        });
        pressed
    }

    fn question(
        &self,
        ui: &mut Ui,
        q: &CardQuestion,
        keyed: bool,
        folds: &mut Folds,
        asks: &mut TicketAsks,
    ) -> Option<CardAction> {
        let t = theme::tokens(ui.ctx());
        if keyed {
            ui.label(RichText::new(&q.key).color(t.muted));
        }
        if let Some(reply) = &q.reply {
            ui.label(RichText::new(reply).color(t.muted));
        }
        ui.label(RichText::new(&q.text).color(t.text));
        for draft in &q.drafts {
            DraftFold { draft }.show(ui, folds, asks);
        }
        for one in &q.round {
            Self::round(ui, one);
        }
        if let Some(line) = &q.answer {
            ui.label(RichText::new(line).color(t.muted));
            return None;
        }
        if !q.round.is_empty() {
            ui.label(RichText::new("Answer the round in its session.").color(t.muted));
            return None;
        }
        let answer = TicketPress::Answer {
            text: String::new(),
        };
        let place = InPlace::of(self.pending, &Self::action(&q.key, self.version, answer));
        if let Some(text) = place.picked() {
            let line = format!("Your answer: {text} \u{b7} sending\u{2026}");
            widgets::pending(ui, place.waits(), |ui| {
                ui.label(RichText::new(line).color(t.muted))
            });
            return None;
        }
        self.answer_box(ui, q, asks)
    }

    fn round(ui: &mut Ui, one: &crate::tickets::RoundQuestion) {
        let t = theme::tokens(ui.ctx());
        ui.label(RichText::new(&one.text).color(t.text));
        let (words, colour) = if one.said.is_empty() {
            (format!("Recommended: {}", one.recommended), t.muted)
        } else {
            (one.said.clone(), t.green)
        };
        if !one.recommended.is_empty() || !one.said.is_empty() {
            ui.label(RichText::new(words).color(colour));
        }
    }

    fn answer_box(
        &self,
        ui: &mut Ui,
        q: &CardQuestion,
        asks: &mut TicketAsks,
    ) -> Option<CardAction> {
        let id = format!("answer {}", q.key);
        let why = asks.refused_for(&q.key).map(str::to_string);
        let sent = AnswerBox {
            field: FIELD,
            send: SEND,
            hint: HINT,
            why: why.as_deref(),
            busy: false,
        }
        .show(ui, asks.text_from(&id, &q.unsent));
        if !sent {
            return None;
        }
        let text = asks.take_text(&id).trim().to_string();
        asks.clear_refusal(&q.key);
        let version = if q.version.is_empty() {
            self.version
        } else {
            &q.version
        };
        Some(Self::action(&q.key, version, TicketPress::Answer { text }))
    }
}
