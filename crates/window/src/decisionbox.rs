// Add a decision, under a ticket's decisions in Expand: an agreement made outside Jira (a Slack thread, a call), kept with the
// link to where it was made as the story's decision, which its PRs' reviews read. The box and the link, Decide and Cancel. A
// decision sent says where it was kept. Nothing is kept until Decide; Cancel drops what was typed.
use crate::answerbox::{AnswerBox, HINT};
use crate::linkfield::{LinkField, MISSING};
use crate::ticketasks::{AskPress, TicketAsks};
use eframe::egui::{RichText, Ui};
use prw_ui::theme;
use prw_ui::widgets;

const FIELD: &str = "Decision";
const SEND: &str = "Decide";

/// The box on the ticket `key`: `adding` says whether it is open.
pub struct DecisionBox<'a> {
    pub key: &'a str,
    pub adding: &'a mut bool,
}

impl DecisionBox<'_> {
    /// Draws "Add a decision", or its box while it is open.
    pub fn show(&mut self, ui: &mut Ui, asks: &mut TicketAsks) {
        let t = theme::tokens(ui.ctx());
        let id = AskPress::Decision {
            key: self.key.to_string(),
            text: String::new(),
            link: String::new(),
        }
        .id();
        let kept = asks.said(&id).filter(|said| said.ok).is_some();
        if kept {
            *self.adding = false;
        }
        if !*self.adding {
            ui.horizontal(|ui| {
                if widgets::link(ui, "Add a decision", false).clicked() {
                    asks.forget(&id);
                    *self.adding = true;
                }
                if kept {
                    ui.label(
                        RichText::new(format!("Kept on {}: its PRs' reviews read it.", self.key))
                            .color(t.faint),
                    );
                }
            });
            return;
        }
        ui.label(
            RichText::new(
                "A decision made outside Jira (a Slack thread, a call): the story's PR reviews read it.",
            )
            .color(t.muted),
        );
        LinkField::show(ui, asks.text(&format!("{id} link")));
        let why = asks
            .said(&id)
            .filter(|said| !said.ok)
            .map(|said| said.words.clone())
            .or_else(|| asks.refused_for(&id).map(str::to_string));
        let busy = asks.is_pressing(&id);
        let sent = AnswerBox {
            field: FIELD,
            send: SEND,
            hint: HINT,
            why: why.as_deref(),
            busy,
        }
        .show(ui, asks.text(&format!("{id} text")));
        if sent {
            let link = asks.text(&format!("{id} link")).trim().to_string();
            if LinkField::is_link(&link) {
                let text = asks.text(&format!("{id} text")).trim().to_string();
                asks.clear_refusal(&id);
                asks.press(AskPress::Decision {
                    key: self.key.to_string(),
                    text,
                    link,
                });
            } else {
                asks.refuse(&id, MISSING.to_string());
            }
        }
        if widgets::link(ui, "Cancel", false).clicked() {
            *self.adding = false;
            asks.take_text(&format!("{id} text"));
            asks.take_text(&format!("{id} link"));
            asks.clear_refusal(&id);
            asks.forget(&id);
        }
    }
}
