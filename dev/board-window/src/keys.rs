// The board scrolls by key (the maintainer's terminal board did, input.ts; the item, 2026-10-30): Up and Down a row,
// PageUp and PageDown a window less a row, Home and End to the ends. Nothing scrolls while a box or a field has the
// keyboard, or a menu is open.
use crate::cells::ROW_HIGH;
use eframe::egui::{self, style::ScrollAnimation, Key, Modifiers, Ui};

/// How far Home and End go: past any board
const FAR: f32 = 1e7;

pub fn scroll(ui: &Ui) {
    let ctx = ui.ctx();
    if ctx.text_edit_focused() || egui::Popup::is_any_open(ctx) {
        return;
    }
    let page = ui.clip_rect().height() - ROW_HIGH;
    let keys = [
        (Key::ArrowUp, ROW_HIGH),
        (Key::ArrowDown, -ROW_HIGH),
        (Key::PageUp, page),
        (Key::PageDown, -page),
        (Key::Home, FAR),
        (Key::End, -FAR),
    ];
    for (key, by) in keys {
        // positive moves the content down, so the board shows what is above
        if ctx.input_mut(|i| i.consume_key(Modifiers::NONE, key)) {
            ui.scroll_with_delta_animation(egui::vec2(0.0, by), ScrollAnimation::none());
        }
    }
}
