use crate::panel::PanelAnswer;
use crate::panelstate::PanelGo;
use eframe::egui::{
    Align, Atoms, Frame, Id, Layout, Popup, PopupCloseBehavior, RichText, Role, Stroke, TextEdit,
    Ui, WidgetInfo,
};
use prw_ui::controls;
use prw_ui::icons::Icon;
use prw_ui::theme;
use prw_ui::widgets;

const TIME_WIDTH: f32 = 64.0;
const MENU_WIDTH: f32 = 180.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum PillLook {
    Full,
    Short,
}

#[derive(Clone, Default)]
struct HoursDraft {
    from: Option<String>,
    to: Option<String>,
}

pub struct IntervalMenu<'a> {
    pub answer: &'a PanelAnswer,
    pub look: PillLook,
}

impl IntervalMenu<'_> {
    fn popup_id() -> Id {
        Id::unique("top_bar_interval_popup")
    }

    fn draft_id() -> Id {
        Id::unique("top_bar_interval_hours_draft")
    }

    pub fn words(&self) -> String {
        match self.look {
            PillLook::Full => self.answer.interval_pill(),
            PillLook::Short => {
                let after = self.answer.after_hours.as_ref();
                let seconds = after.map_or(self.answer.interval, |after| after.every);
                self.answer.interval_label(seconds).into_owned()
            }
        }
    }

    fn tip(&self) -> String {
        let tip = self.answer.interval_tip();
        match self.look {
            PillLook::Full => tip,
            PillLook::Short => format!("{}. {tip}", self.answer.interval_pill()),
        }
    }

    pub fn around_words(&self, ui: &Ui) -> f32 {
        let spacing = ui.spacing();
        let caret = theme::CARET + spacing.icon_spacing;
        let moon = if self.answer.after_hours.is_some() {
            theme::ICON + spacing.icon_spacing
        } else {
            0.0
        };
        moon + caret + 2.0 * spacing.button_padding.x
    }

    pub fn ui(&self, ui: &mut Ui) -> Option<PanelGo> {
        let t = theme::tokens(ui.ctx());
        let popup_id = Self::popup_id();
        let open = Popup::is_id_open(ui.ctx(), popup_id);
        let pill = self.words();
        let tip = self.tip();
        let chevron = if open { Icon::Up } else { Icon::Down };
        let mut atoms = Atoms::default();
        if self.answer.after_hours.is_some() {
            atoms.push_right(Icon::Moon.image(theme::ICON));
        }
        atoms.push_right(RichText::new(&pill).color(t.on_chrome));
        atoms.push_right(chevron.image(theme::CARET));
        let face = controls::toggle_face(atoms, open, t).image_tint_follows_text_color(true);
        let response = ui.add(face);
        response.widget_info(|| {
            let mut info = WidgetInfo::labeled(Role::ComboBox, true, "Every");
            info.current_text_value = Some(pill.clone());
            info
        });
        let response = widgets::tooltip(response, &tip);
        if !open && !response.clicked() {
            ui.ctx()
                .data_mut(|d| d.remove::<HoursDraft>(Self::draft_id()));
            return None;
        }
        let ctx = ui.ctx().clone();
        Popup::from_toggle_button_response(&response)
            .id(popup_id)
            .close_behavior(PopupCloseBehavior::CloseOnClickOutside)
            .gap(f32::from(theme::RADIUS))
            .frame(
                Frame::popup(&ctx.global_style())
                    .fill(t.panel)
                    .stroke(Stroke::new(theme::KIT_STROKE, t.hair))
                    .inner_margin(theme::PAD_MARGIN),
            )
            .show(|ui| self.body(ui))
            .and_then(|shown| shown.inner)
    }

    fn body(&self, ui: &mut Ui) -> Option<PanelGo> {
        let t = theme::tokens(ui.ctx());
        ui.set_width(MENU_WIDTH);
        let mut action = None;
        let mut on = self.answer.hours.on;
        ui.horizontal(|ui| {
            let label = ui.label(RichText::new("Working hours").color(t.text));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let sw = widgets::switch(ui, &mut on, "Working hours").labelled_by(label.id);
                if sw.changed() {
                    action = Some(PanelGo::Hours {
                        from: String::new(),
                        to: String::new(),
                        on: Some(on),
                    });
                }
            });
        });
        if self.answer.hours.on {
            if let Some(hours_go) = self.time_inputs(ui) {
                action = Some(hours_go);
            }
        }
        ui.separator();
        if self.answer.hours.on {
            ui.horizontal_top(|ui| {
                ui.vertical(|ui| {
                    ui.label(
                        RichText::new("Inside hours")
                            .font(theme::semibold(theme::GROUP_TEXT))
                            .color(t.muted),
                    );
                    if let Some(seconds) = self.preset_list(ui, self.answer.interval) {
                        action = Some(PanelGo::Every {
                            after: false,
                            seconds,
                        });
                    }
                });
                ui.separator();
                ui.vertical(|ui| {
                    ui.label(
                        RichText::new("After hours")
                            .font(theme::semibold(theme::GROUP_TEXT))
                            .color(t.muted),
                    );
                    if let Some(seconds) = self.preset_list(ui, self.answer.after_every()) {
                        action = Some(PanelGo::Every {
                            after: true,
                            seconds,
                        });
                    }
                });
            });
        } else if let Some(seconds) = self.preset_list(ui, self.answer.interval) {
            action = Some(PanelGo::Every {
                after: false,
                seconds,
            });
        }
        action
    }

    fn time_inputs(&self, ui: &mut Ui) -> Option<PanelGo> {
        let t = theme::tokens(ui.ctx());
        let draft_id = Self::draft_id();
        let mut draft = ui
            .ctx()
            .data(|d| d.get_temp::<HoursDraft>(draft_id))
            .unwrap_or_default();
        let mut from = draft
            .from
            .clone()
            .unwrap_or_else(|| self.answer.hours.from.clone());
        let mut to = draft
            .to
            .clone()
            .unwrap_or_else(|| self.answer.hours.to.clone());
        let mut action = None;
        ui.horizontal(|ui| {
            let from_res = ui
                .add(
                    TextEdit::singleline(&mut from)
                        .desired_width(TIME_WIDTH)
                        .hint_text("08:00"),
                )
                .accessible_name("From");
            ui.label(RichText::new("\u{2013}").color(t.muted));
            let to_res = ui
                .add(
                    TextEdit::singleline(&mut to)
                        .desired_width(TIME_WIDTH)
                        .hint_text("19:00"),
                )
                .accessible_name("To");
            if from_res.changed() {
                draft.from = Some(from);
            }
            if to_res.changed() {
                draft.to = Some(to);
            }
            if (from_res.lost_focus() || to_res.lost_focus())
                && (draft.from.is_some() || draft.to.is_some())
            {
                let next_from = draft
                    .from
                    .take()
                    .unwrap_or_else(|| self.answer.hours.from.clone());
                let next_to = draft
                    .to
                    .take()
                    .unwrap_or_else(|| self.answer.hours.to.clone());
                if next_from != self.answer.hours.from || next_to != self.answer.hours.to {
                    action = Some(PanelGo::Hours {
                        from: next_from,
                        to: next_to,
                        on: None,
                    });
                }
            }
        });
        ui.ctx().data_mut(|d| d.insert_temp(draft_id, draft));
        action
    }

    fn preset_list(&self, ui: &mut Ui, active: i64) -> Option<i64> {
        let mut picked = None;
        for preset in &self.answer.presets {
            if controls::menu_item_checked(ui, &preset.text, preset.seconds == active).clicked() {
                picked = Some(preset.seconds);
            }
        }
        picked
    }
}
