// The board's top: Runners, the builds' callout and Stuck, then Usage; on a window from TWO_COLUMNS wide, Usage
// beside them, taking all the width they leave, so a wider window grows its chart (the maintainer, 2026-10-29,
// quiz "Two columns", then "maybe adaptive?"; Notifications and Errors leave it: quiz "Rest below, width cap").
// The border between the two columns drags: the left column's width is the board's `left` and survives a restart
// (the maintainer, 2026-10-29: "yes to all five and the split").
use crate::{runners, theme, usage, Board};
use eframe::egui::{CursorIcon, Id, Rect, Sense, Stroke, Ui};

/// From this window width the top is two columns; under it, one again
const TWO_COLUMNS: f32 = 1000.0;
/// The left column at first: as wide as Runners needs (a runner's icons, its name, its state, its share of the week)
pub const LEFT: f32 = 456.0;
/// The narrowest it drags: a runner's row is not cut
const MIN_LEFT: f32 = 400.0;
/// Usage stays at least this wide
const MIN_USAGE: f32 = 420.0;
/// Between the two columns, as between the cards
const GAP: f32 = 16.0;

fn left_column(ui: &mut Ui, b: &mut Board) {
    runners::runners(ui, b);
    runners::band(ui, b);
    runners::stuck(ui, b);
}

pub fn top(ui: &mut Ui, b: &mut Board) {
    if ui.ctx().content_rect().width() < TWO_COLUMNS {
        left_column(ui, b);
        usage::usage(ui, b);
        return;
    }
    let width = ui.available_width();
    let most = MIN_LEFT.max(width - GAP - MIN_USAGE);
    let left = b.left.clamp(MIN_LEFT, most); // a narrow window shows less; the dragged width is kept
    let mut edge = 0.0; // where the left column really ends
    let both = ui.horizontal_top(|ui| {
        ui.spacing_mut().item_spacing.x = GAP;
        edge = ui
            .vertical(|ui| {
                ui.set_width(left);
                left_column(ui, b);
            })
            .response
            .rect
            .max
            .x;
        ui.vertical(|ui| {
            ui.set_width(ui.available_width());
            usage::usage(ui, b);
        });
    });
    let strip = Rect::from_x_y_ranges(edge..=edge + GAP, both.response.rect.y_range());
    let drag = ui.interact(strip, Id::unique("columns border"), Sense::drag());
    if drag.hovered() || drag.dragged() {
        ui.ctx().set_cursor_icon(CursorIcon::ResizeColumn);
        ui.painter()
            .vline(strip.center().x, strip.y_range(), Stroke::new(1.0, theme::LINE));
    }
    if drag.dragged() {
        b.left = (left + drag.drag_delta().x).clamp(MIN_LEFT, most);
    }
}
