use crate::ticketasks::{AskPress, NeededAsk, NeededHow, TicketAsks};
use crate::tickets::Tickets;
use eframe::egui::{Frame, Margin, Rect, RichText, Ui};
use num_traits::ToPrimitive;
use prw_types::clock;
use prw_ui::controls;
use prw_ui::theme;
use prw_ui::widgets;
use std::collections::BTreeMap;

const HINT: &str = "Open a ticket: the chat drafts at once. Chat about it: it talks first and drafts when you say. The ticket's session goes on with its own work.";

pub struct NeededCard<'a> {
    pub ask: &'a NeededAsk,
    pub depth: u8,
}

impl NeededCard<'_> {
    pub fn placed<'a>(
        asks: &'a [NeededAsk],
        tickets: &Tickets,
    ) -> BTreeMap<&'a str, Vec<&'a NeededAsk>> {
        let mut found: BTreeMap<&str, Vec<&NeededAsk>> = BTreeMap::new();
        for ask in asks {
            let under = [&ask.story, &ask.key]
                .into_iter()
                .find(|key| tickets.row(key).is_some())
                .map_or("", String::as_str);
            found.entry(under).or_default().push(ask);
        }
        found
    }

    pub fn show(&self, ui: &mut Ui, asks: &mut TicketAsks) -> Rect {
        let t = theme::tokens(ui.ctx());
        let ask = self.ask;
        let id = AskPress::Dismiss { id: ask.id.clone() }.id();
        let left = theme::PAD + f32::from(self.depth + 1) * theme::TREE_STEP;
        Frame::new()
            .inner_margin(Margin {
                left: left.to_i8().unwrap_or(i8::MAX),
                ..Margin::symmetric(theme::PANE_PAD, theme::PAD_MARGIN)
            })
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.spacing_mut().item_spacing.y = theme::ROW_GAP;
                if !ask.is_open() {
                    ui.horizontal_wrapped(|ui| {
                        controls::dot(ui, t.green, true);
                        ui.label(RichText::new(&ask.line).color(t.text));
                        if ask.state == "created" && widgets::link(ui, "Hide", false).clicked() {
                            asks.press(AskPress::Dismiss { id: ask.id.clone() });
                        }
                        if ask.state == "chat" {
                            if widgets::link(ui, "Open the chat", false).clicked() {
                                asks.open_chat(ask.id.clone());
                            }
                            if widgets::link(ui, "Not needed", false).clicked() {
                                asks.press(AskPress::Dismiss { id: ask.id.clone() });
                            }
                        }
                    });
                    return;
                }
                ui.horizontal_wrapped(|ui| {
                    ui.label(
                        RichText::new(&ask.say)
                            .font(theme::semibold(theme::BODY))
                            .color(t.amber),
                    );
                    if !ask.again.is_empty() {
                        ui.label(RichText::new(format!("\u{b7} {}", ask.again)).color(t.faint));
                    }
                    if ask.at > 0 {
                        let age = clock::span(clock::now() - ask.at);
                        ui.label(RichText::new(age).color(t.faint));
                    }
                });
                ui.label(
                    RichText::new(&ask.what)
                        .font(theme::semibold(theme::BODY))
                        .color(t.text),
                );
                ui.label(RichText::new(format!("Why: {}", ask.why)).color(t.muted));
                ui.label(RichText::new(&ask.from).color(t.muted));
                let busy = asks.is_pressing(&id);
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing.x = theme::WIDE_GAP;
                    ui.add_enabled_ui(!busy, |ui| {
                        if widgets::main_button(ui, "Open a ticket").clicked() {
                            asks.press(AskPress::Open {
                                id: ask.id.clone(),
                                how: NeededHow::Open,
                            });
                        }
                        if widgets::link(ui, "Chat about it", false).clicked() {
                            asks.press(AskPress::Open {
                                id: ask.id.clone(),
                                how: NeededHow::Chat,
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
            })
            .response
            .rect
    }
}
