use crate::{controls, theme, widgets};
use egui::{self, vec2, Align, Id, Image, Layout, Response, TextStyle, Ui};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Weight {
    Main,
    Danger,
    Box,
}

pub struct Press<'a> {
    pub words: &'a str,
    pub weight: Weight,
    pub icon: Option<Image<'a>>,
    pub enabled: bool,
}

impl<'a> Press<'a> {
    fn of(words: &'a str, weight: Weight) -> Self {
        Press {
            words,
            weight,
            icon: None,
            enabled: true,
        }
    }

    pub fn main(words: &'a str) -> Self {
        Self::of(words, Weight::Main)
    }

    pub fn danger(words: &'a str) -> Self {
        Self::of(words, Weight::Danger)
    }

    pub fn boxed(words: &'a str) -> Self {
        Self::of(words, Weight::Box)
    }

    #[must_use]
    pub fn icon(mut self, icon: Image<'a>) -> Self {
        self.icon = Some(icon);
        self
    }

    #[must_use]
    pub fn enabled(mut self, enabled: bool) -> Self {
        self.enabled = enabled;
        self
    }

    fn draw(&self, ui: &mut Ui) -> Response {
        ui.add_enabled_ui(self.enabled, |ui| match self.weight {
            Weight::Main => widgets::main_button(ui, self.words),
            Weight::Danger => controls::danger_button(ui, self.icon.clone(), self.words),
            Weight::Box => controls::box_button(ui, self.words),
        })
        .inner
    }
}

pub struct Foot<'a> {
    pub cancel: Option<Press<'a>>,
    pub presses: &'a [Press<'a>],
    pub first: bool,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Pressed {
    Waiting,
    Cancel,
    Press(usize),
}

impl Foot<'_> {
    pub fn show(&self, ui: &mut Ui) -> Pressed {
        let danger = self.presses.iter().any(|p| p.weight == Weight::Danger);
        self.laid_out(ui, danger || self.presses.is_empty())
    }

    pub fn show_holding_cancel(&self, ui: &mut Ui) -> Pressed {
        self.laid_out(ui, true)
    }

    fn natural_width(&self, ui: &Ui) -> f32 {
        let font = TextStyle::Button.resolve(ui.style());
        let spacing = ui.spacing();
        let widths = self.presses.iter().chain(&self.cancel).map(|press| {
            let words = ui.painter().layout_no_wrap(
                press.words.to_owned(),
                font.clone(),
                ui.visuals().text_color(),
            );
            let icon = press
                .icon
                .as_ref()
                .map_or(0.0, |_| theme::ICON + spacing.icon_spacing);
            words.size().x + icon + 2.0 * spacing.button_padding.x + spacing.item_spacing.x
        });
        widths.sum::<f32>() - spacing.item_spacing.x
    }

    fn laid_out(&self, ui: &mut Ui, on_cancel: bool) -> Pressed {
        ui.set_min_width(self.natural_width(ui));
        let row = vec2(ui.available_width(), ui.spacing().interact_size.y);
        let layout = Layout::right_to_left(Align::Center);
        ui.allocate_ui_with_layout(row, layout, |ui| self.row(ui, on_cancel))
            .inner
    }

    fn row(&self, ui: &mut Ui, on_cancel: bool) -> Pressed {
        let mut pressed = Pressed::Waiting;
        for (at, press) in self.presses.iter().enumerate() {
            let response = press.draw(ui);
            if self.first && !on_cancel && at == 0 {
                response.request_focus();
            }
            if response.clicked() {
                pressed = Pressed::Press(at);
            }
        }
        if let Some(cancel) = &self.cancel {
            let response = cancel.draw(ui);
            if self.first && on_cancel {
                response.request_focus();
            }
            if response.clicked() {
                pressed = Pressed::Cancel;
            }
        }
        pressed
    }
}

pub fn newly_shown(ui: &Ui, dialog: &str) -> bool {
    let id = Id::unique(("prw-ui-dialog-shown", dialog));
    let now = ui.ctx().cumulative_pass_nr();
    let last = ui.ctx().data_mut(|data| {
        let last = data.get_temp::<u64>(id);
        data.insert_temp(id, now);
        last
    });
    last.is_none_or(|last| last + 1 < now)
}
