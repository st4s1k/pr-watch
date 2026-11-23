// "A ticket is needed": what a ticket's session says needs a ticket of its own, drawn under the row of its story. "A ticket is
// needed" in amber with its age at the right, the what in bold, why and where it comes from, then Open a ticket (the New
// ticket chat drafts at once), Chat about it (it talks first and drafts when you say) and Not needed. Once a chat has it, or the
// ticket is made, one line with a green dot says so, and `hide` takes it away once the ticket is made. The words are `prw`'s.
use crate::ticketasks::{AskPress, NeededAsk, TicketAsks};
use crate::tickets::Tickets;
use eframe::egui::{Frame, Margin, RichText, Ui};
use prw_core::clock;
use prw_ui::theme;
use prw_ui::widgets;
use std::collections::BTreeMap;

const HINT: &str = "Open a ticket: the chat drafts at once. Chat about it: it talks first and drafts when you say. The ticket's session goes on with its own work.";

/// One ask, drawn.
pub struct NeededCard<'a> {
    pub ask: &'a NeededAsk,
}

impl NeededCard<'_> {
    /// The asks by the row they stand under: its story's, else its own ticket's, else none (the top, under the title).
    pub fn placed(asks: &[NeededAsk], tickets: &Tickets) -> BTreeMap<String, Vec<NeededAsk>> {
        let mut found: BTreeMap<String, Vec<NeededAsk>> = BTreeMap::new();
        for ask in asks {
            let under = [&ask.story, &ask.key]
                .into_iter()
                .find(|key| tickets.row(key).is_some())
                .cloned()
                .unwrap_or_default();
            found.entry(under).or_default().push(ask.clone());
        }
        found
    }

    /// Draws the ask: its buttons put a press in `asks`.
    pub fn show(&self, ui: &mut Ui, asks: &mut TicketAsks) {
        let t = theme::tokens(ui.ctx());
        let ask = self.ask;
        let id = AskPress::Dismiss { id: ask.id.clone() }.id();
        Frame::new()
            .inner_margin(Margin::symmetric(
                theme::COVER_PAD_X,
                theme::SECTION_GAP as i8,
            ))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                if !ask.is_open() {
                    ui.horizontal_wrapped(|ui| {
                        ui.label(RichText::new("\u{25cf}").color(t.green));
                        ui.label(RichText::new(&ask.line).color(t.text));
                        if ask.state == "created" && widgets::link(ui, "hide", false).clicked() {
                            asks.press(AskPress::Dismiss { id: ask.id.clone() });
                        }
                    });
                    return;
                }
                ui.horizontal_wrapped(|ui| {
                    ui.label(RichText::new(&ask.say).color(t.amber).strong());
                    if !ask.again.is_empty() {
                        ui.label(RichText::new(format!("\u{b7} {}", ask.again)).color(t.faint));
                    }
                    if let Some(at) = clock::parse(&ask.at) {
                        let age = clock::span(clock::now() - at);
                        ui.label(RichText::new(age).color(t.faint));
                    }
                });
                ui.label(RichText::new(&ask.what).color(t.text).strong());
                ui.label(RichText::new(format!("Why: {}", ask.why)).color(t.muted));
                ui.label(RichText::new(&ask.from).color(t.muted));
                let busy = asks.is_pressing(&id);
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing.x = theme::WIDE_GAP;
                    ui.add_enabled_ui(!busy, |ui| {
                        if widgets::main_button(ui, "Open a ticket").clicked() {
                            asks.press(AskPress::Open {
                                id: ask.id.clone(),
                                how: "open",
                            });
                        }
                        if widgets::link(ui, "Chat about it", false).clicked() {
                            asks.press(AskPress::Open {
                                id: ask.id.clone(),
                                how: "chat",
                            });
                        }
                        if widgets::link(ui, "Not needed", false).clicked() {
                            asks.press(AskPress::Dismiss { id: ask.id.clone() });
                        }
                    });
                });
                if let Some(said) = asks.said(&id).filter(|said| !said.ok) {
                    ui.label(RichText::new(&said.words).color(t.red));
                }
                ui.label(RichText::new(HINT).color(t.faint));
            });
    }
}
