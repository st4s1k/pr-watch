// The wheel over a table that shows part of its rows moves them a row at a time, 22 pt of wheel a row, as the old
// terminal board did (the maintainer, 2026-11-04: yes to "the mouse wheel over a paged table moves it a row at a
// time"). At the first row going up and at the last going down the wheel is left to the board.
use crate::cells::ROW_HIGH;
use eframe::egui::{self, Id, Rect};

/// The table's first row after this frame's wheel: `area` is the table, `from` its first row now, `n` the rows it
/// shows of `total`. A wheel it uses is taken from the board's scroll.
pub fn wheel(ctx: &egui::Context, key: &str, area: Rect, from: usize, n: usize, total: usize) -> Option<usize> {
    let rest = Id::unique(("board-window-wheel", key));
    let dy = ctx.input(|i| i.smooth_scroll_delta.y);
    let over = ctx.input(|i| i.pointer.hover_pos()).is_some_and(|p| area.contains(p));
    let room = if dy < 0.0 { from + n < total } else { from > 0 };
    if n >= total || dy == 0.0 || !over || !room {
        ctx.data_mut(|d| d.remove::<f32>(rest));
        return None;
    }
    ctx.input_mut(|i| i.smooth_scroll_delta.y = 0.0);
    let rows = ctx.data_mut(|d| {
        let sum = d.get_temp::<f32>(rest).unwrap_or(0.0) - dy / ROW_HIGH;
        d.insert_temp(rest, sum.fract());
        sum.trunc() as isize
    });
    ctx.request_repaint();
    Some(from.saturating_add_signed(rows).min(total - n))
}
