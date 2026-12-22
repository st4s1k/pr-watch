use eframe::egui::{self, vec2, Align, Layout, RichText, Ui};
use prw_ui::controls;
use prw_ui::theme;

const NAME_SHARE: f32 = 0.62;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Side {
    Right,
    Under,
}

pub struct SettingRow<'a> {
    pub name: &'a str,
    pub help: &'a str,
    pub more: &'a str,
    pub presses: bool,
    pub room: f32,
}

pub struct RowShown<R> {
    pub pressed: bool,
    pub control: R,
}

struct Name {
    id: egui::Id,
    pressed: bool,
}

impl<'a> SettingRow<'a> {
    pub fn field(name: &'a str, help: &'a str) -> Self {
        SettingRow {
            name,
            help,
            more: "",
            presses: false,
            room: theme::KIT_PREVIEW_MIN,
        }
    }

    pub fn show<R>(
        &self,
        ui: &mut Ui,
        link: impl FnOnce(&mut Ui),
        control: impl FnOnce(&mut Ui, egui::Id, Side) -> R,
    ) -> RowShown<R> {
        let Some(left) = Self::name_width(ui.available_width(), self.room) else {
            let name = self.words(ui, link);
            ui.add_space(theme::ROW_GAP);
            return RowShown {
                pressed: name.pressed,
                control: control(ui, name.id, Side::Under),
            };
        };
        ui.horizontal_top(|ui| {
            let column = Layout::top_down(Align::Min);
            let name = ui
                .allocate_ui_with_layout(vec2(left, 0.0), column, |ui| {
                    ui.set_min_width(left);
                    self.words(ui, link)
                })
                .inner;
            let line = vec2(ui.available_width(), theme::ROW);
            let from_right = Layout::right_to_left(Align::Center);
            RowShown {
                pressed: name.pressed,
                control: ui
                    .allocate_ui_with_layout(line, from_right, |ui| {
                        control(ui, name.id, Side::Right)
                    })
                    .inner,
            }
        })
        .inner
    }

    pub fn checkbox(ui: &mut Ui, on: &mut bool, name: &str, label: egui::Id) -> bool {
        ui.scope(|ui| {
            if !ui.layout().prefer_right_to_left() {
                ui.spacing_mut().interact_size.y = ui.spacing().icon_width;
            }
            let res = controls::checkbox(ui, on, "");
            res.widget_info(|| {
                egui::WidgetInfo::selected(
                    egui::accesskit::Role::CheckBox,
                    ui.is_enabled(),
                    *on,
                    name,
                )
            });
            res.labelled_by(label).changed()
        })
        .inner
    }

    pub fn checkbox_room(ui: &Ui) -> f32 {
        ui.spacing().interact_size.y.max(ui.spacing().icon_width)
    }

    pub fn name_label(ui: &mut Ui, name: &str) -> egui::Response {
        let t = theme::tokens(ui.ctx());
        ui.label(
            RichText::new(name)
                .font(theme::semibold(theme::BODY))
                .color(t.text),
        )
    }

    fn words(&self, ui: &mut Ui, link: impl FnOnce(&mut Ui)) -> Name {
        let name = ui
            .horizontal_wrapped(|ui| {
                let label = if self.presses {
                    controls::checkbox_label(ui, self.name, true)
                } else {
                    Self::name_label(ui, self.name)
                };
                controls::info_icon(ui, self.name, self.more);
                link(ui);
                Name {
                    id: label.id,
                    pressed: label.clicked(),
                }
            })
            .inner;
        if !self.help.is_empty() {
            let t = theme::tokens(ui.ctx());
            ui.label(RichText::new(self.help).color(t.muted));
        }
        name
    }

    fn name_width(total: f32, room: f32) -> Option<f32> {
        let least = theme::KEY_LABEL_WIDTH;
        let most = total - room - theme::SECTION_GAP;
        let share = if room > theme::ROW { NAME_SHARE } else { 1.0 };
        (most >= least).then(|| (total * share).clamp(least, most))
    }
}
