// The board's top: Runners, the builds' callout and Stuck, then Usage; on a window from TWO_COLUMNS wide, Usage
// beside them, taking all the width they leave, so a wider window grows its chart (the maintainer, 2026-10-29,
// quiz "Two columns", then "maybe adaptive?"; Notifications and Errors leave it: quiz "Rest below, width cap").
// The border between the two columns drags: the left column's width is the board's `left` and survives a restart
// (the maintainer, 2026-10-29: "yes to all five and the split").
use crate::{cards, runners, theme, usage, Board};
use eframe::egui::{CursorIcon, Id, Rect, Sense, Stroke, Ui};

/// From this window width the top is two columns; under it, one again
const TWO_COLUMNS: f32 = 1000.0;
/// The left column at first: as wide as Runners needs (a runner's icons, its name, its state, its share of the week)
pub const LEFT: f32 = 440.0;
/// The narrowest it drags: a runner's row is not cut, even at "Paused by you · 23:59"
const MIN_LEFT: f32 = 410.0;
/// Usage stays at least this wide
const MIN_USAGE: f32 = 420.0;
/// Between the two columns: with no frame around either, the gap parts them, a line in the middle of it
const GAP: f32 = 24.0;

fn left_column(ui: &mut Ui, b: &mut Board) {
    runners::runners(ui, b);
    runners::band(ui, b);
    runners::stuck(ui, b);
}

pub fn top(ui: &mut Ui, b: &mut Board) {
    if ui.ctx().content_rect().width() < TWO_COLUMNS {
        left_column(ui, b);
        cards::line(ui);
        usage::usage(ui, b);
        return;
    }
    let width = ui.available_width();
    let most = MIN_LEFT.max(width - GAP - MIN_USAGE);
    let left = b.left.clamp(MIN_LEFT, most); // a narrow window shows less; the dragged width is kept
    let mut edge = 0.0; // where the left column really ends
    let spacing = ui.spacing().item_spacing.x; // the board's own, inside each column
    let both = ui.horizontal_top(|ui| {
        ui.spacing_mut().item_spacing.x = GAP; // only the room between the columns
        edge = ui
            .vertical(|ui| {
                ui.spacing_mut().item_spacing.x = spacing;
                ui.set_width(left);
                left_column(ui, b);
            })
            .response
            .rect
            .max
            .x;
        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing.x = spacing;
            ui.set_width(ui.available_width());
            usage::usage(ui, b);
        });
    });
    let strip = Rect::from_x_y_ranges(edge..=edge + GAP, both.response.rect.y_range());
    let drag = ui.interact(strip, Id::unique("columns border"), Sense::drag());
    let active = drag.hovered() || drag.dragged();
    if active {
        ui.ctx().set_cursor_icon(CursorIcon::ResizeColumn);
    }
    // the one line between the columns, from the line over them to the line under them (the next section's, one
    // spacing and its own width below); the accent while the pointer is on it
    let colour = if active { theme::ACCENT } else { theme::LINE };
    let (top, bottom) = (
        strip.top() - f32::from(cards::TOP),
        strip.bottom() + ui.spacing().item_spacing.y + 1.0,
    );
    ui.painter()
        .vline(strip.center().x, top..=bottom, Stroke::new(1.0, colour));
    if drag.dragged() {
        b.left = (left + drag.drag_delta().x).clamp(MIN_LEFT, most);
    }
}
