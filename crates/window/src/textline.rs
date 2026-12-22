use eframe::egui::{vec2, Rect, Sense, TextStyle, Ui, UiBuilder, Vec2};

pub struct TextLine;

impl TextLine {
    fn high(ui: &Ui) -> f32 {
        ui.text_style_height(&TextStyle::Body)
    }

    pub fn gap_between_presses(ui: &Ui, press: Vec2) -> f32 {
        press.y - Self::high(ui)
    }

    pub fn rows(ui: &mut Ui, add: impl FnOnce(&mut Ui)) {
        ui.scope(|ui| {
            ui.spacing_mut().interact_size.y = Self::high(ui);
            add(ui);
        });
    }

    pub fn show(ui: &mut Ui, add: impl FnOnce(&mut Ui)) {
        Self::rows(ui, |ui| {
            ui.horizontal_wrapped(add);
        });
    }

    pub fn press<R>(ui: &mut Ui, size: Vec2, add: impl FnOnce(&mut Ui) -> R) -> R {
        let room = vec2(size.x, ui.spacing().interact_size.y);
        let (line, _) = ui.allocate_exact_size(room, Sense::hover());
        let area = Rect::from_center_size(line.center(), size);
        add(&mut ui.new_child(UiBuilder::new().max_rect(area)))
    }
}
