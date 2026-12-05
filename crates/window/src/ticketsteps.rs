use crate::prw::TicketPress;
use crate::rowactions::RowAction;
use crate::tickets::{StepView, StepsView};
use eframe::egui::{containers::Sides, vec2, RichText, Role, Sense, Ui, WidgetInfo};
use prw_ui::controls;
use prw_ui::icons::Icon;
use prw_ui::spin::Spin;
use prw_ui::theme;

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
        pressed
    }

    fn start(&self, ui: &mut Ui, step: &StepView) -> Option<TicketPress> {
        let t = theme::tokens(ui.ctx());
        let owner = OWNERS.iter().find(|owner| owner.by == step.by);
        let given = owner.filter(|_| self.steps.mixed).and_then(|owner| {
            RowAction::chip(ui, owner.label)
                .on_hover_text(owner.hover)
                .clicked()
                .then(|| Self::press("give", step))
        });
        let ink = if matches!(step.state.as_str(), "done" | "ticked") {
            t.muted
        } else {
            t.text
        };
        ui.label(RichText::new(&step.words).color(ink));
        given
    }

    fn end(ui: &mut Ui, step: &StepView) -> Option<TicketPress> {
        let t = theme::tokens(ui.ctx());
        match step.state.as_str() {
            "done" => {
                let (rect, _) =
                    ui.allocate_exact_size(vec2(theme::ICON, theme::ICON), Sense::hover());
                Icon::Check.paint(ui, rect, t.green);
                None
            }
            "working" => {
                Spin::spinner(ui, theme::SPINNER_SMALL, t.blue);
                None
            }
            "ticked" | "open" => {
                let mut on = step.state == "ticked";
                let response = controls::checkbox(ui, &mut on, "");
                response
                    .widget_info(|| WidgetInfo::selected(Role::CheckBox, true, on, &step.words));
                response
                    .changed()
                    .then(|| Self::press(if on { "tick" } else { "untick" }, step))
            }
            _ => None,
        }
    }
}
