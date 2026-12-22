use crate::panel::PanelAnswer;
use crate::panelstate::PanelGo;
use crate::toolparts;
use eframe::egui::{Align, Atoms, Id, Layout, Popup, RichText, Role, TextEdit, Ui, WidgetInfo};
use prw_ui::buttonpopup::ButtonPopup;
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
        moon + caret + controls::toggle_face_around(ui)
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
        ButtonPopup::under(&response)
            .id(popup_id)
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
        let picked = if self.answer.hours.on {
            self.both_lists(ui)
        } else {
            Self::presets(ui, self.answer, self.answer.interval).map(|seconds| PanelGo::Every {
                after: false,
                seconds,
            })
        };
        picked.or(action)
    }

    fn both_lists(&self, ui: &mut Ui) -> Option<PanelGo> {
        let lists = ui.scope(|ui| {
            ui.spacing_mut().item_spacing.x = theme::WIDE_GAP;
            ui.columns(2, |columns| {
                let inside = self.list(&mut columns[0], "Inside hours", false);
                let after = self.list(&mut columns[1], "After hours", true);
                after.or(inside)
            })
        });
        let area = lists.response.rect;
        ui.painter().vline(
            area.center().x,
            area.y_range(),
            ui.visuals().widgets.noninteractive.bg_stroke,
        );
        lists.inner
    }

    fn list(&self, ui: &mut Ui, head: &str, after: bool) -> Option<PanelGo> {
        let active = if after {
            self.answer.after_every()
        } else {
            self.answer.interval
        };
        ui.label(
            RichText::new(head)
                .font(theme::semibold(theme::GROUP_TEXT))
                .color(theme::tokens(ui.ctx()).muted),
        );
        Self::presets(ui, self.answer, active).map(|seconds| PanelGo::Every { after, seconds })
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
            if toolparts::take_escape(ui, &from_res) || toolparts::take_escape(ui, &to_res) {
                draft = HoursDraft::default();
            } else if (from_res.lost_focus() || to_res.lost_focus())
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

    pub(crate) fn presets(ui: &mut Ui, answer: &PanelAnswer, active: i64) -> Option<i64> {
        let mut picked = None;
        for preset in &answer.presets {
            if controls::menu_item_checked(ui, &preset.text, preset.seconds == active).clicked() {
                picked = Some(preset.seconds);
            }
        }
        picked
    }
}
