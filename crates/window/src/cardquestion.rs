use crate::chatstate::ChatUse;
use crate::draftfold::DraftFold;
use crate::folds::Folds;
use crate::inplace::InPlace;
use crate::pending::Pending;
use crate::prw::{CardAction, TicketPress};
use crate::rowactions::Show;
use crate::ticketasks::TicketAsks;
use crate::ticketcard::Pressed;
use crate::tickets::{CardDialog, CardQuestion, TicketCard, TicketRow};
use eframe::egui::{text::LayoutJob, RichText, TextFormat, Ui};
use prw_types::StateVersion;
use prw_ui::chatbutton::ChatButton;
use prw_ui::theme;
use prw_ui::widgets;

pub struct CardQuestions<'a> {
    pub row: &'a TicketRow,
    pub version: StateVersion,
    pub pending: &'a Pending,
}

impl CardQuestions<'_> {
    pub fn show(
        &self,
        ui: &mut Ui,
        card: &TicketCard,
        folds: &mut Folds,
        asks: &mut TicketAsks,
    ) -> Option<Pressed> {
        let mut pressed = None;
        if let Some(dialog) = &card.dialog {
            pressed = self.dialog(ui, dialog);
        }
        if !card.questions.is_empty() {
            Self::heading(ui, "Question");
            let keyed =
                card.questions.len() > 1 || card.questions.iter().any(|q| q.key != self.row.key);
            for question in &card.questions {
                if let Some(press) = Self::question(ui, question, keyed, folds, asks) {
                    pressed = Some(press);
                }
            }
        }
        pressed
    }

    pub(crate) fn heading(ui: &mut Ui, words: &str) {
        let t = theme::tokens(ui.ctx());
        ui.label(
            RichText::new(words)
                .font(theme::semibold(theme::BODY))
                .color(t.muted),
        );
    }

    fn action(key: &str, version: StateVersion, press: TicketPress) -> CardAction {
        CardAction::Ticket {
            key: key.to_string(),
            version: Some(version),
            press,
        }
    }

    pub(crate) fn dialog_question(ui: &mut Ui, dialog: &CardDialog) {
        let t = theme::tokens(ui.ctx());
        let format = |colour| TextFormat::simple(theme::regular(theme::BODY), colour);
        let mut job = LayoutJob::single_section(dialog.text.clone(), format(t.text));
        if dialog.of > 1 {
            let count = format!(" \u{b7} {} of {}", dialog.n + 1, dialog.of);
            job.append(&count, theme::NO_GAP, format(t.muted));
        }
        ui.label(job);
    }

    fn dialog(&self, ui: &mut Ui, dialog: &CardDialog) -> Option<Pressed> {
        let t = theme::tokens(ui.ctx());
        Self::heading(ui, "In its window");
        Self::dialog_question(ui, dialog);
        if dialog.multi {
            ui.label(RichText::new(dialog.choices.join(" \u{b7} ")).color(t.muted));
            return Self::chat(ui, &self.row.key);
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
        pressed.map(Pressed::Ticket)
    }

    fn question(
        ui: &mut Ui,
        q: &CardQuestion,
        keyed: bool,
        folds: &mut Folds,
        asks: &mut TicketAsks,
    ) -> Option<Pressed> {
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
            Self::round(ui, one, &q.text);
        }
        if let Some(line) = &q.answer {
            ui.label(RichText::new(line).color(t.muted));
            return None;
        }
        Self::chat(ui, q.chat_key())
    }

    fn chat(ui: &mut Ui, key: &str) -> Option<Pressed> {
        let chat = ChatButton {
            about: key,
            words: true,
            unread: false,
        };
        chat.show(ui)
            .clicked()
            .then(|| Pressed::Show(Show::Chat(ChatUse::ticket(key))))
    }

    pub(crate) fn round(ui: &mut Ui, one: &crate::tickets::RoundQuestion, lead: &str) {
        let t = theme::tokens(ui.ctx());
        if !one.text.is_empty() && one.text.trim() != lead.trim() {
            ui.label(RichText::new(&one.text).color(t.text));
        }
        let (words, colour) = if one.said.is_empty() {
            (format!("Recommended: {}", one.recommended), t.muted)
        } else {
            (one.said.clone(), t.green)
        };
        if !one.recommended.is_empty() || !one.said.is_empty() {
            ui.label(RichText::new(words).color(colour));
        }
    }
}
