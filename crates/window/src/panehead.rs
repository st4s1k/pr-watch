use eframe::egui::{
    containers::Sides, text::LayoutJob, Color32, Frame, Label, Margin, RichText, Stroke, Ui,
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
        Self::line_at(ui, f32::from(theme::COVER_PAD_X), words, colour);
    }

    pub fn line_at(ui: &mut Ui, left: f32, words: &str, colour: Color32) {
        Frame::new()
            .inner_margin(Margin::symmetric(theme::NO_MARGIN, theme::COVER_PAD_Y))
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.set_max_width(ui.available_width() - f32::from(theme::COVER_PAD_X));
                    ui.add_space(left);
                    ui.add(Label::new(RichText::new(words).color(colour)).wrap());
                });
            });
    }

    pub fn show(self, ui: &mut Ui) -> bool {
        let t = theme::tokens(ui.ctx());
        let mut pressed = false;
        let bar = Frame::new()
            .fill(t.pane_head)
            .inner_margin(Margin {
                left: theme::COVER_PAD_X,
                right: theme::PAD_MARGIN,
                ..Margin::ZERO
            })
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
