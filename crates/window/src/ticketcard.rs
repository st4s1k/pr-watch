use crate::ask::Ask;
use crate::cardquestion::CardQuestions;
use crate::detail::criterion;
use crate::folds::Folds;
use crate::inplace::InPlace;
use crate::openterminal::OpenTerminal;
use crate::pending::{Control, Intent, Pending};
use crate::prw::{CardAction, TicketPress};
use crate::rowactions::{RowAction, Show};
use crate::sessions::Watch;
use crate::ticketasks::TicketAsks;
use crate::tickets::{TicketRow, Work, WorkPart};
use eframe::egui::{Color32, RichText, Sense, Ui};
use prw_ui::controls;
use prw_ui::stepbar::{step_bar, Seg};
use prw_ui::theme::{self, Palette};
use prw_ui::widgets;

type Ink = fn(&Palette) -> Color32;

const BAR: &str = "Ticket steps";

const AUTO: &str = "Fully automatic";

const PARTS: [(&str, Seg, Ink, bool); 3] = [
    ("done", Seg::Done, |t| t.green, false),
    ("run", Seg::Now, |t| t.blue, true),
    ("you", Seg::Held, |t| t.amber, true),
];

fn seg_of(part: &WorkPart) -> Seg {
    PARTS
        .iter()
        .find(|(state, ..)| *state == part.state)
        .map_or(Seg::Wait, |(_, seg, ..)| *seg)
}

fn name_of(part: &WorkPart, t: &Palette) -> RichText {
    match PARTS.iter().find(|(state, ..)| *state == part.state) {
        Some((state, _, ink, bold)) => {
            let words = if *state == "done" {
                format!("{} ✓", part.name)
            } else {
                part.name.clone()
            };
            let words = RichText::new(words).color(ink(t));
            if *bold {
                words.strong()
            } else {
                words
            }
        }
        None => RichText::new(&part.name).color(t.faint),
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Pressed {
    Action(usize),
    Auto(bool),
    Watch(Watch),
    Ticket(CardAction),
    Show(Show),
}

pub struct TicketCardView<'a> {
    pub row: &'a TicketRow,
    pub version: &'a str,
    pub depth: u8,
    pub actions: &'a [RowAction<'a>],
    pub pending: &'a Pending,
}

impl TicketCardView<'_> {
    pub fn show(
        &self,
        ui: &mut Ui,
        asking: &mut Option<Ask>,
        folds: &mut Folds,
        asks: &mut TicketAsks,
    ) -> Option<Pressed> {
        crate::profile_fn!();
        let mut pressed = None;
        ui.add_space(theme::ROW_GAP);
        ui.horizontal_top(|ui| {
            ui.add_space(theme::PAD + f32::from(self.depth + 1) * theme::TREE_STEP);
            ui.vertical(|ui| {
                ui.set_max_width(ui.available_width() - theme::PAD);
                ui.spacing_mut().item_spacing.y = theme::ROW_GAP;
                let asked = self.row.card.as_ref().and_then(|card| {
                    let questions = CardQuestions {
                        row: self.row,
                        version: self.version,
                        pending: self.pending,
                    };
                    questions.show(ui, card, folds, asks)
                });
                self.wait_line(ui);
                if let Some(work) = &self.row.work {
                    Self::steps(ui, work);
                }
                self.plan(ui);
                let auto = self.flow(ui);
                let foot = self.foot(ui, asking);
                pressed = asked.or(auto.map(Pressed::Auto)).or(foot);
            });
        });
        ui.add_space(theme::ROW_GAP);
        pressed
    }

    fn wait_line(&self, ui: &mut Ui) {
        let Some(card) = self
            .row
            .card
            .as_ref()
            .filter(|card| !card.say.is_empty() && !card.href.is_empty())
        else {
            return;
        };
        let t = theme::tokens(ui.ctx());
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = theme::STATUS_DOT_GAP;
            controls::dot(ui, t.muted, true);
            let response = ui.add(
                eframe::egui::Label::new(
                    RichText::new(&card.say)
                        .font(theme::regular(theme::SUB_TEXT))
                        .color(t.muted),
                )
                .sense(Sense::click()),
            );
            let response = widgets::tooltip(response, &card.href);
            if response.clicked() {
                ui.ctx()
                    .open_url(eframe::egui::OpenUrl::new_tab(&card.href));
            }
        });
    }

    fn steps(ui: &mut Ui, work: &Work) {
        let t = theme::tokens(ui.ctx());
        let segs: Vec<Seg> = work.parts.iter().map(seg_of).collect();
        step_bar(ui, BAR, &segs);
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = theme::WIDE_GAP;
            for part in &work.parts {
                ui.label(name_of(part, t));
            }
        });
    }

    fn plan(&self, ui: &mut Ui) {
        let t = theme::tokens(ui.ctx());
        let Some(card) = &self.row.card else {
            return;
        };
        ui.label(RichText::new("Plan").color(t.muted).strong());
        for item in &card.criteria {
            criterion(ui, item);
        }
        if card.criteria.is_empty() && !card.empty.is_empty() {
            ui.label(RichText::new(&card.empty).color(t.muted));
        }
    }

    fn flow(&self, ui: &mut Ui) -> Option<bool> {
        let card = self.row.card.as_ref()?;
        let t = theme::tokens(ui.ctx());
        let key = &self.row.key;
        let mut on = match self.pending.intent(&Control::TicketAuto, key) {
            Some(Intent::On(on)) => on,
            _ => card.prs.full,
        };
        let waits = self.pending.waits(&Control::TicketAuto, key);
        let mut pressed = None;
        ui.horizontal(|ui| {
            let label = ui.label(RichText::new(AUTO).color(t.muted));
            let switch = widgets::pending(ui, waits, |ui| {
                widgets::switch(ui, &mut on, AUTO).labelled_by(label.id)
            });
            if switch.changed() {
                pressed = Some(on);
            }
        });
        if let Some(why) = self.pending.reason(&Control::TicketAuto, key) {
            widgets::refused(ui, why);
        }
        pressed
    }

    fn session(&self) -> Option<&Watch> {
        self.row.card.as_ref().and_then(|card| card.term.as_ref())
    }

    fn foot(&self, ui: &mut Ui, asking: &mut Option<Ask>) -> Option<Pressed> {
        let stop = self.row.stop && self.row.stop_ask.is_some();
        let session = self.session();
        let providers: Vec<_> = self
            .row
            .card
            .as_ref()
            .filter(|card| card.both_providers)
            .map(|card| {
                card.sessions
                    .iter()
                    .filter(|s| !s.cli_name.is_empty())
                    .collect::<Vec<_>>()
            })
            .unwrap_or_default();
        if !stop && session.is_none() && self.actions.is_empty() && providers.is_empty() {
            return None;
        }
        let t = theme::tokens(ui.ctx());
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = theme::WIDE_GAP;
            let mut pressed = None;
            if stop {
                self.stop(ui, asking);
            }
            if let Some(shown) = session.and_then(|session| (OpenTerminal { session }).show(ui)) {
                pressed = Some(Pressed::Watch(shown));
            }
            for (n, action) in self.actions.iter().enumerate() {
                if action.worded().show(ui, self.pending) {
                    pressed = Some(Pressed::Action(n));
                }
            }
            if !providers.is_empty() {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = theme::NO_GAP;
                    for (idx, chip) in providers.iter().enumerate() {
                        if idx > 0 {
                            ui.label(RichText::new(" → ").color(t.faint));
                        }
                        let tip = if chip.cli_why.is_empty() {
                            &chip.cli_name
                        } else {
                            &chip.cli_why
                        };
                        ui.label(RichText::new(&chip.cli_name).color(t.muted))
                            .on_hover_text(tip);
                    }
                });
            }
            pressed
        })
        .inner
    }

    fn stop(&self, ui: &mut Ui, asking: &mut Option<Ask>) {
        let Some(ask) = &self.row.stop_ask else {
            return;
        };
        let action = CardAction::Ticket {
            key: self.row.key.clone(),
            version: self.version.to_string(),
            press: TicketPress::Stop,
        };
        let place = InPlace::of(self.pending, &action);
        if !place.draw(ui) && widgets::stop_link(ui, "Stop").clicked() {
            *asking = Some(Ask::new(&ask.title, &ask.sub, "Stop", action));
        }
        place.reason(ui);
    }
}
