use crate::inplace::InPlace;
use crate::pending::{Control, Pending};
use crate::prw::TicketPress;
use crate::tickets::{StepState, StepView, StepsView};
use eframe::egui::{
    containers::Sides, vec2, Align, IdSalt, Layout, RichText, Role, Sense, TextWrapMode, Ui,
    WidgetInfo,
};
use prw_ui::codespan;
use prw_ui::controls;
use prw_ui::icons::Icon;
use prw_ui::spin::Spin;
use prw_ui::theme;
use prw_ui::widgets;

const OWNERS: [Owner; 2] = [
    Owner {
        by: "agent",
        label: "Agent",
        hover: "The Agent does this step. Press to give it to you",
    },
    Owner {
        by: "you",
        label: "You",
        hover: "You do this step. Press to give it to the Agent",
    },
];

struct Owner {
    by: &'static str,
    label: &'static str,
    hover: &'static str,
}

pub struct TicketSteps<'a> {
    pub key: &'a str,
    pub steps: &'a StepsView,
    pub pending: &'a Pending,
}

impl TicketSteps<'_> {
    fn owner_salt(key: &str, index: usize) -> IdSalt {
        IdSalt::new(("ticket-step-owner", key, index))
    }

    fn press(does: &str, step: &StepView) -> TicketPress {
        TicketPress::Steps {
            does: does.into(),
            step: step.words.clone(),
        }
    }

    fn give_place(&self, step: &StepView) -> InPlace<'_> {
        InPlace::at(
            self.pending,
            Control::Ticket(format!("step-give:{}", step.words)),
            self.key,
        )
    }

    fn tick_place(&self, step: &StepView) -> InPlace<'_> {
        InPlace::at(
            self.pending,
            Control::Ticket(format!("step-tick:{}", step.words)),
            self.key,
        )
    }

    pub fn ui(&self, ui: &mut Ui) -> Option<TicketPress> {
        ui.label(RichText::new("Steps").font(theme::semibold(theme::BODY)));
        let wide = if self.steps.mixed {
            controls::widest_face(
                ui.ctx(),
                self.steps
                    .list
                    .iter()
                    .enumerate()
                    .filter(|(_, step)| OWNERS.iter().any(|owner| owner.by == step.by))
                    .map(|(i, _)| Self::owner_salt(self.key, i)),
            )
            .unwrap_or(0.0)
        } else {
            0.0
        };
        let mut pressed = None;
        for (index, step) in self.steps.list.iter().enumerate() {
            ui.separator();
            let (left, right) = Sides::new().shrink_left().show(
                ui,
                |ui| self.start(ui, index, step, wide),
                |ui| self.end(ui, step),
            );
            self.give_place(step).reason(ui);
            self.tick_place(step).reason(ui);
            pressed = pressed.or(left).or(right);
        }
        pressed.or_else(|| self.done(ui))
    }

    fn done(&self, ui: &mut Ui) -> Option<TicketPress> {
        if self.steps.done.is_empty() {
            return None;
        }
        let place = InPlace::at(self.pending, Control::Ticket("steps-done".into()), self.key);
        ui.add_space(theme::SECTION_GAP);
        let pressed = ui
            .with_layout(Layout::right_to_left(Align::Min), |ui| {
                if place.draw(ui) {
                    return None;
                }
                ui.add_enabled_ui(self.steps.done == "on", |ui| {
                    widgets::tooltip(
                        widgets::main_button(ui, "Done"),
                        "Moves the ticket to its next status on the board",
                    )
                    .clicked()
                    .then(|| TicketPress::Steps {
                        does: "done".into(),
                        step: String::new(),
                    })
                })
                .inner
            })
            .inner;
        place.reason(ui);
        pressed
    }

    fn start(&self, ui: &mut Ui, index: usize, step: &StepView, wide: f32) -> Option<TicketPress> {
        let t = theme::tokens(ui.ctx());
        let owner = OWNERS.iter().find(|owner| owner.by == step.by);
        let give_place = self.give_place(step);
        let given = owner.filter(|_| self.steps.mixed).and_then(|owner| {
            if give_place.draw(ui) {
                return None;
            }
            let labels = OWNERS.map(|o| o.label);
            let (picked, response) = controls::sized(ui, wide, |ui| {
                controls::pick_response(
                    ui,
                    Self::owner_salt(self.key, index),
                    owner.label,
                    owner.label,
                    &labels,
                )
            });
            widgets::tooltip(response, owner.hover);
            picked
                .filter(|chosen| chosen != owner.label)
                .map(|_| Self::press("give", step))
        });
        let ink = if matches!(step.state, StepState::Done | StepState::Ticked) {
            t.muted
        } else {
            t.text
        };
        let coded =
            codespan::Coded::from_backticks(ui, &step.words, theme::regular(theme::BODY), ink);
        codespan::label(ui, coded, TextWrapMode::Wrap, false);
        given
    }

    fn end(&self, ui: &mut Ui, step: &StepView) -> Option<TicketPress> {
        let t = theme::tokens(ui.ctx());
        match step.state {
            StepState::Done => {
                let (rect, _) =
                    ui.allocate_exact_size(vec2(theme::ICON, theme::ICON), Sense::hover());
                Icon::Check.paint(ui, rect, t.green);
                None
            }
            StepState::Working => {
                Spin::spinner(ui, theme::SPINNER_SMALL, t.blue);
                None
            }
            StepState::Ticked | StepState::Open => {
                let tick_place = self.tick_place(step);
                if tick_place.draw(ui) {
                    return None;
                }
                let mut on = step.state == StepState::Ticked;
                let response = controls::checkbox(ui, &mut on, "");
                response
                    .widget_info(|| WidgetInfo::selected(Role::CheckBox, true, on, &step.words));
                response
                    .changed()
                    .then(|| Self::press(if on { "tick" } else { "untick" }, step))
            }
            StepState::Other => None,
        }
    }
}
