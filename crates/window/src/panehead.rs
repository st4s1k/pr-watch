use eframe::egui::{
    containers::Sides, text::LayoutJob, Color32, Frame, Margin, RichText, Stroke, Ui,
};
use prw_ui::icons::Icon;
use prw_ui::spin::Spin;
use prw_ui::theme;
use prw_ui::widgets;

pub struct PaneHead<'a> {
    pub title: LayoutJob,
    pub refresh: &'a str,
    pub reading: bool,
}

impl PaneHead<'_> {
    pub fn line(ui: &mut Ui, words: &str, colour: Color32) {
        Frame::new()
            .inner_margin(Margin::symmetric(theme::COVER_PAD_X, theme::COVER_PAD_Y))
            .show(ui, |ui| {
                ui.label(RichText::new(words).color(colour));
            });
    }

    pub fn show(self, ui: &mut Ui) -> bool {
        self.leaving(ui, theme::NO_GAP)
    }

    pub fn show_beside_close_mark(self, ui: &mut Ui) -> bool {
        self.leaving(ui, theme::ICON_BUTTON.x)
    }

    fn leaving(self, ui: &mut Ui, end: f32) -> bool {
        let t = theme::tokens(ui.ctx());
        let mut pressed = false;
        let bar = Frame::new()
            .fill(t.head)
            .inner_margin(Margin::symmetric(theme::COVER_PAD_X, theme::NO_MARGIN))
            .show(ui, |ui| {
                ui.set_min_height(theme::HEAD_ROW);
                Sides::new().shrink_left().truncate().show(
                    ui,
                    |ui| {
                        ui.horizontal_centered(|ui| {
                            ui.label(self.title);
                        });
                    },
                    |ui| {
                        ui.add_space(end);
                        pressed = Self::controls(ui, self.refresh, self.reading);
                    },
                );
            });
        let rect = bar.response.rect;
        widgets::record_header(ui.ctx(), rect);
        ui.painter().hline(
            rect.x_range(),
            rect.bottom(),
            Stroke::new(theme::KIT_STROKE, t.edge),
        );
        pressed
    }

    pub fn controls(ui: &mut Ui, refresh: &str, reading: bool) -> bool {
        let t = theme::tokens(ui.ctx());
        let pressed = widgets::icon_button(ui, Icon::Refresh, refresh, false).clicked();
        if reading {
            Spin::spinner(ui, theme::SPINNER_SMALL, t.muted);
        }
        pressed
    }
}
