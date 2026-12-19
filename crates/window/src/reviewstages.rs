use crate::reviewrow::ReviewRowView;
use crate::reviews::{ReviewCard, ReviewRow, RowKind};
use eframe::egui::{Frame, Margin, RichText, Stroke, Ui};
use prw_ui::controls;
use prw_ui::theme::{self, Tone};

enum StageState {
    Done,
    Active(Tone, bool),
    Wait,
}

pub struct ReviewStages<'a> {
    pub row: &'a ReviewRow,
    pub card: &'a ReviewCard,
}

impl ReviewStages<'_> {
    pub fn show(&self, ui: &mut Ui) {
        let t = theme::tokens(ui.ctx());
        let (verdict, states) = self.stages();
        let names = ["Queued", "Review", verdict, "Merge"];
        Frame::new()
            .fill(t.card)
            .stroke(Stroke::new(theme::KIT_STROKE, t.edge))
            .corner_radius(theme::corner())
            .inner_margin(Margin::symmetric(theme::COVER_PAD_X, theme::COVER_PAD_Y))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing.x = theme::SMALL_GAP;
                    for (at, (name, state)) in names.into_iter().zip(states).enumerate() {
                        if at > 0 {
                            ui.label(RichText::new("\u{2192}").color(t.faint));
                        }
                        let (colour, filled, active, live) = match state {
                            StageState::Done => (t.green, true, false, false),
                            StageState::Active(tone, live) => (tone.colour(t), true, true, live),
                            StageState::Wait => (t.muted, false, false, false),
                        };
                        if live {
                            controls::breathing_dot(ui, colour);
                        } else {
                            controls::dot(ui, colour, filled);
                        }
                        let font = if active {
                            theme::semibold(theme::BODY)
                        } else {
                            theme::regular(theme::BODY)
                        };
                        let text_colour = if matches!(state, StageState::Wait) {
                            t.muted
                        } else {
                            t.text
                        };
                        ui.label(RichText::new(name).font(font).color(text_colour));
                    }
                });
                let tag = ReviewRowView::tag(self.row);
                let summary = self.summary();
                if tag.is_some() || !summary.is_empty() {
                    ui.add_space(theme::ROW_GAP);
                    ui.horizontal_wrapped(|ui| {
                        ui.spacing_mut().item_spacing.x = theme::SMALL_GAP;
                        if let Some(tag) = tag {
                            ReviewRowView::tag_pill(ui, tag);
                        }
                        if !summary.is_empty() {
                            ui.label(RichText::new(summary).color(t.muted));
                        }
                    });
                }
            });
    }

    fn stages(&self) -> (&'static str, [StageState; 4]) {
        let tag = self.row.tag.as_ref().map_or("", |t| t.words.as_str());
        let changes_asked =
            self.row.mark == RowKind::Fix || !self.card.gone.is_empty() || tag.contains("Changes");
        let approved = !changes_asked
            && (matches!(
                tag,
                "Ready to approve" | "Ready" | "Approved" | "All handled" | "Nothing found"
            ) || self.card.approve.is_some());
        let verdict = if approved {
            "Approved"
        } else {
            "Changes asked"
        };
        let states = if self.card.run.is_some() || self.row.mark == RowKind::Run {
            [
                StageState::Done,
                StageState::Active(Tone::Blue, true),
                StageState::Wait,
                StageState::Wait,
            ]
        } else if self.card.queued.is_some() || tag == "Queued" {
            [
                StageState::Active(Tone::Amber, false),
                StageState::Wait,
                StageState::Wait,
                StageState::Wait,
            ]
        } else if approved {
            let verdict_state = if tag == "Approved" {
                StageState::Done
            } else {
                StageState::Active(Tone::Green, false)
            };
            [
                StageState::Done,
                StageState::Done,
                verdict_state,
                StageState::Wait,
            ]
        } else if self.row.mark == RowKind::Fix
            || !self.card.stops.is_empty()
            || !self.card.pills.is_empty()
            || !self.card.line.is_empty()
            || tag.contains("Changes")
        {
            [
                StageState::Done,
                StageState::Done,
                StageState::Active(Tone::Red, false),
                StageState::Wait,
            ]
        } else {
            [
                StageState::Active(Tone::Amber, false),
                StageState::Wait,
                StageState::Wait,
                StageState::Wait,
            ]
        };
        (verdict, states)
    }

    fn summary(&self) -> String {
        let line: Vec<&str> = self
            .card
            .line
            .iter()
            .filter(|said| !said.words.is_empty())
            .map(|said| said.words.as_str())
            .collect();
        if !line.is_empty() {
            line.join(" \u{b7} ")
        } else if self.card.queued.is_some() {
            String::new()
        } else {
            self.row.words.clone()
        }
    }
}
