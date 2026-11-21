// The detail pane: the picked card's head (title, "#N ↗", byline, state word, fact and "needs your call").
// The opened card's steps, folds and switches arrive in parts 6 and 7.
use crate::myprs::Card;
use crate::state::State;
use eframe::egui::{self, containers::Sides, Margin, RichText, ScrollArea, Ui};
use prw_ui::controls;
use prw_ui::spin::Spin;
use prw_ui::theme;
use prw_ui::widgets::selectable;

/// The detail pane, over the window's state.
pub struct Detail<'a> {
    pub state: &'a mut State,
}

impl Detail<'_> {
    pub fn ui(&mut self, ui: &mut Ui) {
        let t = theme::tokens(ui.ctx());
        let Some(card) = self.state.selected.as_deref().and_then(|key| {
            self.state
                .my_prs
                .as_ref()?
                .band
                .cards
                .iter()
                .find(|c| c.key == key)
        }) else {
            ui.add_space(theme::WIDE_GAP);
            ui.vertical_centered(|ui| {
                ui.label(RichText::new("Pick a pull request in the list").color(t.muted))
            });
            return;
        };
        ScrollArea::vertical()
            .auto_shrink([false, false])
            .show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = theme::NO_GAP;
                egui::Frame::new()
                    .inner_margin(Margin::symmetric(theme::DETAIL_PAD_X, theme::DETAIL_PAD_Y))
                    .show(ui, |ui| Self::head(ui, card));
            });
    }

    fn head(ui: &mut Ui, card: &Card) {
        let t = theme::tokens(ui.ctx());
        Sides::new().shrink_left().truncate().show(
            ui,
            |ui| {
                ui.add(selectable(
                    RichText::new(&card.title).font(theme::semibold(theme::TITLE)),
                ));
            },
            |ui| {
                let label = format!("#{} ↗", card.number);
                if card.url.is_empty() {
                    ui.add(selectable(RichText::new(label).color(t.blue)));
                } else {
                    controls::web_link(ui, &label, &card.url);
                }
            },
        );
        let byline = card.meta();
        if !byline.is_empty() {
            ui.add_space(theme::TIGHT_GAP);
            ui.add(selectable(RichText::new(byline).color(t.muted)));
        }
        ui.add_space(theme::TIGHT_GAP);
        Sides::new().shrink_left().truncate().show(
            ui,
            |ui| {
                let colour = card.tone().colour(t);
                if card.icon.as_deref() == Some("spinner") {
                    Spin::spinner(ui, theme::SPINNER_SMALL, colour);
                }
                ui.add(selectable(
                    RichText::new(&card.word)
                        .font(theme::semibold(theme::BODY))
                        .color(colour),
                ));
            },
            |ui| {
                if let Some(calls) = card.calls_words() {
                    ui.add(selectable(
                        RichText::new(calls)
                            .font(theme::semibold(theme::BODY))
                            .color(t.amber),
                    ));
                }
            },
        );
        if let Some(fact) = card.fact_words() {
            ui.add_space(theme::TIGHT_GAP);
            ui.add(selectable(RichText::new(fact).color(t.muted)));
        }
    }
}
