use eframe::egui::{self, vec2, Align, Layout, Rect, RichText, TextWrapMode, Ui, UiBuilder};
use prw_ui::controls;
use prw_ui::theme;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Side {
    Right,
    Under,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Edge {
    #[default]
    Framed,
    Padded,
}

impl Edge {
    fn stands_out(self, ui: &Ui) -> f32 {
        match self {
            Edge::Framed => theme::NO_GAP,
            Edge::Padded => ui.spacing().button_padding.x,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Edges {
    pub first: Edge,
    pub last: Edge,
}

impl Edges {
    pub const DROPDOWN: Edges = Edges {
        first: Edge::Padded,
        last: Edge::Padded,
    };
}

pub struct SettingRow<'a> {
    pub name: &'a str,
    pub help: &'a str,
    pub more: &'a str,
    pub presses: bool,
    pub room: f32,
    pub edges: Edges,
}

pub struct RowShown<R> {
    pub pressed: bool,
    pub control: R,
}

struct Name {
    id: egui::Id,
    pressed: bool,
}

struct Placed<R> {
    shown: RowShown<R>,
    place: Rect,
}

impl<'a> SettingRow<'a> {
    pub fn field(name: &'a str, help: &'a str) -> Self {
        SettingRow {
            name,
            help,
            more: "",
            presses: false,
            room: theme::KIT_PREVIEW_MIN,
            edges: Edges::default(),
        }
    }

    pub fn show<R>(
        &self,
        ui: &mut Ui,
        link: impl FnOnce(&mut Ui),
        control: impl FnOnce(&mut Ui, egui::Id, Side) -> R,
    ) -> RowShown<R> {
        let Some(name_room) = self.name_room(ui) else {
            return self.stacked(ui, link, control).shown;
        };
        let line = self.line(ui, name_room, link, control);
        self.help(ui);
        line.shown
    }

    pub fn show_with_foot<R>(
        &self,
        ui: &mut Ui,
        control: impl FnOnce(&mut Ui, egui::Id, Side) -> R,
        foot: impl FnOnce(&mut Ui, &R),
    ) -> RowShown<R> {
        let Some(name_room) = self.name_room(ui) else {
            let row = self.stacked(ui, |_| {}, control);
            Self::foot(ui, row.place.width(), |ui| foot(ui, &row.shown.control));
            return row.shown;
        };
        let line = self.line(ui, name_room, |_| {}, control);
        ui.horizontal_top(|ui| {
            let help_room = line.place.left() - ui.max_rect().left() - ui.spacing().item_spacing.x;
            Self::column(ui, help_room, |ui| self.help(ui));
            Self::foot(ui, line.place.width(), |ui| foot(ui, &line.shown.control));
        });
        line.shown
    }

    fn name_room(&self, ui: &Ui) -> Option<f32> {
        let control = self.room - self.edges.last.stands_out(ui);
        let room = ui.available_width() - control - theme::SECTION_GAP;
        (room >= theme::KEY_LABEL_WIDTH).then_some(room)
    }

    fn line<R>(
        &self,
        ui: &mut Ui,
        name_room: f32,
        link: impl FnOnce(&mut Ui),
        control: impl FnOnce(&mut Ui, egui::Id, Side) -> R,
    ) -> Placed<R> {
        ui.horizontal_top(|ui| {
            let name = Self::column(ui, name_room, |ui| self.name(ui, link));
            let mut place = ui.available_rect_before_wrap();
            place.set_height(theme::ROW);
            place.max.x += self.edges.last.stands_out(ui);
            let layout = Layout::right_to_left(Align::Center);
            Self::control(ui, place, layout, &name, |ui, id| {
                control(ui, id, Side::Right)
            })
        })
        .inner
    }

    fn stacked<R>(
        &self,
        ui: &mut Ui,
        link: impl FnOnce(&mut Ui),
        control: impl FnOnce(&mut Ui, egui::Id, Side) -> R,
    ) -> Placed<R> {
        let name = self.name(ui, link);
        self.help(ui);
        ui.add_space(theme::ROW_GAP);
        let mut place = ui.available_rect_before_wrap();
        place.min.x -= self.edges.first.stands_out(ui);
        let layout = Layout::top_down(Align::Min);
        Self::control(ui, place, layout, &name, |ui, id| {
            control(ui, id, Side::Under)
        })
    }

    fn control<R>(
        ui: &mut Ui,
        place: Rect,
        layout: Layout,
        name: &Name,
        draw: impl FnOnce(&mut Ui, egui::Id) -> R,
    ) -> Placed<R> {
        let mut inner = ui.new_child(UiBuilder::new().max_rect(place).layout(layout));
        let control = draw(&mut inner, name.id);
        let drawn = inner.min_rect();
        let across = drawn.x_range().intersection(ui.max_rect().x_range());
        let place = Rect::from_x_y_ranges(across, drawn.y_range());
        ui.advance_cursor_after_rect(place);
        Placed {
            shown: RowShown {
                pressed: name.pressed,
                control,
            },
            place,
        }
    }

    fn foot(ui: &mut Ui, width: f32, draw: impl FnOnce(&mut Ui)) {
        Self::column(ui, width, |ui| {
            ui.style_mut().wrap_mode = Some(TextWrapMode::Extend);
            ui.horizontal_wrapped(draw);
        });
    }

    fn column<R>(ui: &mut Ui, width: f32, draw: impl FnOnce(&mut Ui) -> R) -> R {
        ui.allocate_ui_with_layout(vec2(width, 0.0), Layout::top_down(Align::Min), |ui| {
            ui.set_min_width(width);
            draw(ui)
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

    fn name(&self, ui: &mut Ui, link: impl FnOnce(&mut Ui)) -> Name {
        ui.horizontal_wrapped(|ui| {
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
        .inner
    }

    fn help(&self, ui: &mut Ui) {
        if !self.help.is_empty() {
            let t = theme::tokens(ui.ctx());
            ui.label(RichText::new(self.help).color(t.muted));
        }
    }
}
