use crate::reviewdetail::ReviewDetail;
use crate::reviewrow::ReviewRowView;
use crate::reviews::{CardToneUi, ReviewCard, ReviewRow, ReviewStage, RowKind, StageAt};
use eframe::egui::{Frame, Margin, RichText, Stroke, Ui};
use prw_ui::theme::{self, Tone};
use prw_ui::{controls, parts};

const ARROW: &str = "\u{2192}";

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
        let arrow_room =
            theme::SMALL_GAP + parts::text_width(ui.ctx(), ARROW, theme::regular(theme::BODY));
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
                    let last = names.len() - 1;
                    for (at, (name, state)) in names.into_iter().zip(states).enumerate() {
                        let (colour, filled, active, live) = match state {
                            StageState::Done => (t.green, true, false, false),
                            StageState::Active(tone, live) => (tone.colour(t), true, true, live),
                            StageState::Wait => (t.muted, false, false, false),
                        };
                        let font = if active {
                            theme::semibold(theme::BODY)
                        } else {
                            theme::regular(theme::BODY)
                        };
                        let wide = theme::DOT_BOX.x
                            + theme::SMALL_GAP
                            + parts::text_width(ui.ctx(), name, font.clone());
                        let arrow_wide = if at == last { 0.0 } else { arrow_room };
                        if at > 0 && ui.available_size_before_wrap().x < wide + arrow_wide {
                            ui.end_row();
                        }
                        let text_colour = if matches!(state, StageState::Wait) {
                            t.muted
                        } else {
                            t.text
                        };
                        ui.horizontal(|ui| {
                            if live {
                                controls::breathing_dot(ui, colour);
                            } else {
                                controls::dot(ui, colour, filled);
                            }
                            ui.label(RichText::new(name).font(font).color(text_colour));
                            if at < last {
                                ui.label(RichText::new(ARROW).color(t.faint));
                            }
                        });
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

    fn stages(&self) -> (&str, [StageState; 4]) {
        if let Some(stage) = &self.card.stage {
            return Self::from_card(stage);
        }
        self.fallback_stages()
    }

    fn from_card(stage: &ReviewStage) -> (&str, [StageState; 4]) {
        let verdict = if stage.verdict.is_empty() {
            "Approved"
        } else {
            stage.verdict.as_str()
        };
        let active = if stage.done {
            StageState::Done
        } else {
            StageState::Active(stage.tone.tone(), stage.live)
        };
        let states = match stage.at {
            StageAt::Queued => [active, StageState::Wait, StageState::Wait, StageState::Wait],
            StageAt::Review => [StageState::Done, active, StageState::Wait, StageState::Wait],
            StageAt::Verdict => [StageState::Done, StageState::Done, active, StageState::Wait],
            StageAt::Merge => [StageState::Done, StageState::Done, StageState::Done, active],
        };
        (verdict, states)
    }

    fn fallback_stages(&self) -> (&'static str, [StageState; 4]) {
        let tag = self.row.tag.as_ref().map_or("", |t| t.words.as_str());
        let changes_asked =
            self.row.mark == RowKind::Fix || !self.card.gone.is_empty() || tag.contains("Changes");
        let approved = !changes_asked
            && (matches!(
                tag,
                "Ready to approve" | "Ready" | "Approved" | "All handled" | "Nothing found"
            ) || self.card.approve.is_some());
        let verdict = if changes_asked {
            "Changes asked"
        } else {
            "Approved"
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
        } else if changes_asked {
            [
                StageState::Done,
                StageState::Done,
                StageState::Active(Tone::Red, false),
                StageState::Wait,
            ]
        } else if matches!(tag, "New commits" | "Asked again" | "Stopped") {
            [
                StageState::Done,
                StageState::Active(Tone::Amber, false),
                StageState::Wait,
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
        let line = ReviewDetail::joined(&self.card.line);
        let tag = ReviewRowView::tag(self.row).map(|tag| tag.words.as_str());
        if !line.is_empty() {
            line
        } else if self.card.queued.is_some() || tag == Some(self.row.words.as_str()) {
            String::new()
        } else {
            self.row.words.clone()
        }
    }
}
