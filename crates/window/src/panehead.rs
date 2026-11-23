// The head line a list pane has: its title, a count and a note on the left, the refresh icon at the right and a spinner
// beside it while a read runs, over a hairline, and the line of words that may follow it (why a read failed, what is
// empty). My PRs, PR reviews and the Review queue draw them here.
use eframe::egui::{
    containers::Sides, text::LayoutJob, Color32, Frame, Margin, RichText, Stroke, Ui,
};
use prw_ui::icons::Icon;
use prw_ui::spin::Spin;
use prw_ui::theme;
use prw_ui::widgets;

/// A pane's head line: the `title` as the pane words it, the refresh icon named `refresh` (its hover text and its label for
/// a screen reader) and whether a read `reading` runs.
pub struct PaneHead<'a> {
    pub title: LayoutJob,
    pub refresh: &'a str,
    pub reading: bool,
}

impl PaneHead<'_> {
    /// A line of `words` in `colour` under the head, padded as the cover is.
    pub fn line(ui: &mut Ui, words: &str, colour: Color32) {
        Frame::new()
            .inner_margin(Margin::symmetric(theme::COVER_PAD_X, theme::COVER_PAD_Y))
            .show(ui, |ui| {
                ui.label(RichText::new(words).color(colour));
            });
    }

    /// Draws the head line across the free width; true when the refresh icon was pressed.
    pub fn show(self, ui: &mut Ui) -> bool {
        let t = theme::tokens(ui.ctx());
        let mut pressed = false;
        let bar = Frame::new()
            .fill(t.head)
            .inner_margin(Margin::symmetric(theme::COVER_PAD_X, theme::NO_GAP as i8))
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
                        if widgets::icon_button(ui, Icon::Refresh, self.refresh, false).clicked() {
                            pressed = true;
                        }
                        if self.reading {
                            Spin::spinner(ui, theme::SPINNER_SMALL, t.muted);
                        }
                    },
                );
            });
        let rect = bar.response.rect;
        ui.painter().hline(
            rect.x_range(),
            rect.bottom(),
            Stroke::new(theme::KIT_STROKE, t.edge),
        );
        pressed
    }
}
