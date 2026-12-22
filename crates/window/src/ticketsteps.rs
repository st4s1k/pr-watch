use crate::prw::TicketPress;
use crate::rowactions::RowAction;
use crate::tickets::{StepState, StepView, StepsView};
use eframe::egui::{
    containers::Sides, vec2, Align, Label, Layout, RichText, Role, Sense, Ui, WidgetInfo,
};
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

impl Owner {
    fn widest(ui: &Ui) -> f32 {
        OWNERS
            .iter()
            .map(|owner| RowAction::chip_width(ui, owner.label))
            .fold(0.0, f32::max)
    }
}

pub struct TicketSteps<'a> {
    pub steps: &'a StepsView,
}

impl TicketSteps<'_> {
    fn press(does: &str, step: &StepView) -> TicketPress {
        TicketPress::Steps {
            does: does.into(),
            step: step.words.clone(),
        }
    }

    pub fn ui(&self, ui: &mut Ui) -> Option<TicketPress> {
        ui.label(RichText::new("Steps").font(theme::semibold(theme::BODY)));
        let mut pressed = None;
        for step in &self.steps.list {
            ui.separator();
            let (left, right) = Sides::new().shrink_left().show(
                ui,
                |ui| self.start(ui, step),
                |ui| Self::end(ui, step),
            );
            pressed = pressed.or(left).or(right);
        }
        pressed.or_else(|| self.done(ui))
    }

    fn done(&self, ui: &mut Ui) -> Option<TicketPress> {
        if self.steps.done.is_empty() {
            return None;
        }
        ui.add_space(theme::SECTION_GAP);
        ui.with_layout(Layout::right_to_left(Align::Min), |ui| {
            ui.add_enabled_ui(self.steps.done == "on", |ui| {
                widgets::main_button(ui, "Done")
                    .on_hover_text("Moves the ticket to its next status on the board")
                    .clicked()
                    .then(|| TicketPress::Steps {
                        does: "done".into(),
                        step: String::new(),
                    })
            })
            .inner
        })
        .inner
    }

    fn start(&self, ui: &mut Ui, step: &StepView) -> Option<TicketPress> {
        let t = theme::tokens(ui.ctx());
        let owner = OWNERS.iter().find(|owner| owner.by == step.by);
        let given = owner.filter(|_| self.steps.mixed).and_then(|owner| {
            RowAction::chip_in(ui, owner.label, Owner::widest(ui))
                .on_hover_text(owner.hover)
                .clicked()
                .then(|| Self::press("give", step))
        });
        let ink = if matches!(step.state, StepState::Done | StepState::Ticked) {
            t.muted
        } else {
            t.text
        };
        ui.add(Label::new(RichText::new(&step.words).color(ink)).wrap());
        given
    }

    fn end(ui: &mut Ui, step: &StepView) -> Option<TicketPress> {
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
