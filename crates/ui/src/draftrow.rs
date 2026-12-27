use crate::factdot::FactDot;
use crate::{controls, theme, widgets};
use egui::{CornerRadius, Frame, Label, RichText, Stroke, Ui};

pub const NO_TITLE: &str = "(no title yet)";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DraftRowGo {
    Open,
    Write,
    Discard,
    Link,
}

pub enum DraftRow<'a> {
    Open {
        heading: &'a str,
        place: &'a str,
        title: &'a str,
        answers: &'a str,
        needs: &'a str,
        refusal: &'a str,
        press: &'a str,
        busy: bool,
        presses: bool,
    },
    Made {
        message: &'a str,
        link: &'a str,
    },
}

impl DraftRow<'_> {
    pub fn show(&self, ui: &mut Ui) -> Option<DraftRowGo> {
        match self {
            DraftRow::Made { message, link } => Self::made(ui, message, link),
            DraftRow::Open {
                heading,
                place,
                title,
                answers,
                needs,
                refusal,
                press,
                busy,
                presses,
            } => {
                let t = theme::tokens(ui.ctx());
                Frame::new()
                    .fill(t.raised)
                    .stroke(Stroke::new(theme::KIT_STROKE, t.hair))
                    .corner_radius(CornerRadius::same(theme::CARD_CORNER))
                    .inner_margin(theme::CARD_PAD)
                    .show(ui, |ui| {
                        ui.horizontal_wrapped(|ui| {
                            ui.spacing_mut().item_spacing.x = theme::ROW_GAP;
                            ui.label(
                                RichText::new(*heading)
                                    .font(theme::semibold(theme::BODY))
                                    .color(t.text),
                            );
                            FactDot::show(ui);
                            ui.label(RichText::new(*place).color(t.muted));
                        });
                        let title = if title.is_empty() { NO_TITLE } else { title };
                        ui.add(Label::new(RichText::new(title).color(t.text)).truncate());
                        if !answers.is_empty() {
                            ui.add(Label::new(RichText::new(*answers).color(t.muted)).truncate());
                        }
                        if !needs.is_empty() {
                            ui.label(RichText::new(*needs).color(t.amber));
                        }
                        if !refusal.is_empty() {
                            ui.label(RichText::new(*refusal).color(t.red));
                        }
                        if !*presses {
                            return None;
                        }
                        ui.add_space(theme::ROW_GAP);
                        ui.horizontal_wrapped(|ui| {
                            let open = controls::hand_button(ui, "Open \u{203a}").clicked();
                            if *busy {
                                ui.disable();
                            }
                            let discard = controls::danger_button(ui, None, "Discard").clicked();
                            let write = widgets::main_button(ui, press).clicked();
                            match (write, discard, open) {
                                (true, _, _) => Some(DraftRowGo::Write),
                                (false, true, _) => Some(DraftRowGo::Discard),
                                (false, false, true) => Some(DraftRowGo::Open),
                                (false, false, false) => None,
                            }
                        })
                        .inner
                    })
                    .inner
            }
        }
    }

    fn made(ui: &mut Ui, message: &str, link: &str) -> Option<DraftRowGo> {
        let t = theme::tokens(ui.ctx());
        ui.horizontal_wrapped(|ui| {
            controls::dot(ui, t.green, true);
            ui.label(RichText::new(message).color(t.text));
            (!link.is_empty() && widgets::link(ui, "Open in Jira", true).clicked())
                .then_some(DraftRowGo::Link)
        })
        .inner
    }
}
