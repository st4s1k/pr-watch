// A click selects a table that shows part of its rows (a border round it); the wheel over a selected table moves its
// rows a row at a time, 22 pt of wheel a row, as the old terminal board did (the maintainer, 2026-11-04: yes to "the
// mouse wheel over a paged table moves it a row at a time", then "scroll on tables should work only when the table is
// selected"). A click elsewhere or Esc deselects. A selected table with more pages keeps the wheel, also at its first and
// last page (the maintainer, 2026-11-04 02:04: "if I selected a table, scrolling is contained only to the table"); a table
// with one page, and one not selected, leave the wheel to the board.
use crate::cells::ROW_HIGH;
use crate::theme::ACCENT;
use crate::Board;
use eframe::egui::{self, Id, Rect, Ui};

/// The wheel over a table
pub struct Wheel;

impl Wheel {
    /// Selects `key` by a click in `area` and deselects it by a click elsewhere or Esc; a selected one gets a border.
    /// Whether it is selected now.
    pub fn select(ui: &Ui, b: &mut Board, key: &str, area: Rect) -> bool {
        let ctx = ui.ctx();
        let mine = b.selected.as_deref() == Some(key);
        let claimed = Id::unique("board-window-select-claimed"); // the pass a view inside this one took the click in
        if let Some(at) = ctx.input(|i| {
            i.pointer
                .primary_clicked()
                .then(|| i.pointer.interact_pos())
                .flatten()
        }) {
            if area.contains(at) {
                let pass = ctx.cumulative_pass_nr();
                if ctx.data(|d| d.get_temp::<u64>(claimed)) != Some(pass) {
                    b.selected = Some(key.into()); // a table drawn first, inside this area, keeps the click
                    ctx.data_mut(|d| d.insert_temp(claimed, pass));
                }
            } else if mine {
                b.selected = None;
            }
        }
        if mine && ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
            b.selected = None;
        }
        if b.selected.as_deref() != Some(key) {
            return false;
        }
        let outline = egui::Stroke::new(1.0, ACCENT);
        ui.painter()
            .rect_stroke(area.expand(2.0), 3.0, outline, egui::StrokeKind::Outside);
        true
    }

    /// A selected view with the pointer over `area` keeps the wheel: what is left of it is taken from the board's scroll.
    pub fn keep(ui: &Ui, area: Rect) {
        let ctx = ui.ctx();
        if ctx
            .input(|i| i.pointer.hover_pos())
            .is_some_and(|p| area.contains(p))
        {
            ctx.input_mut(|i| i.smooth_scroll_delta.y = 0.0);
        }
    }

    /// The table's first row after this frame's wheel: `rows` is its first row now, the rows it shows and all of them.
    /// Only a selected table takes the wheel, and the part it uses is taken from the board's scroll.
    pub fn scroll(
        ui: &Ui,
        b: &mut Board,
        key: &str,
        area: Rect,
        rows: (usize, usize, usize),
    ) -> Option<usize> {
        let (from, n, total) = rows;
        let ctx = ui.ctx();
        if !Self::select(ui, b, key, area) {
            return None;
        }
        let rest = Id::unique(("board-window-wheel", key));
        let dy = ctx.input(|i| i.smooth_scroll_delta.y);
        let over = ctx
            .input(|i| i.pointer.hover_pos())
            .is_some_and(|p| area.contains(p));
        if n >= total || dy == 0.0 || !over {
            ctx.data_mut(|d| d.remove::<f32>(rest));
            return None;
        }
        ctx.input_mut(|i| i.smooth_scroll_delta.y = 0.0); // also at the first and last page: the board does not move
        let rows = ctx.data_mut(|d| {
            let sum = d.get_temp::<f32>(rest).unwrap_or(0.0) - dy / ROW_HIGH;
            d.insert_temp(rest, sum.fract());
            sum.trunc() as isize
        });
        ctx.request_repaint();
        Some(from.saturating_add_signed(rows).min(total - n))
    }
}
