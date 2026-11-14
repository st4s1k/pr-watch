// How wide a table's columns are: each but the title is as wide as its widest cell or its name, measured with the
// window's fonts before the table is built (the maintainer, 2026-10-30: "you can expand the column width to fit the
// content"). An automatic column sized itself on its first frame and never grew when a wider cell came later.
use crate::tables::{Cell, Col, Row};
use crate::theme::{regular, semibold, BODY, SMALL};
use eframe::egui::{Color32, Context, FontId};

pub const NUMBER: f32 = 28.0; // a row's place
const TITLE: f32 = 160.0; // the least the title column keeps
const SIDES: f32 = 10.0; // the room a cell keeps on both sides of its words
const PILL: f32 = 16.0; // a pill's own side margins
const GAP: f32 = 6.0; // the space between two pills of a cell
const MARK: f32 = 24.0; // a part's mark and its gap, before its number
const SORT: f32 = 20.0; // a sorted name's arrow and its gap, and the name button's padding

/// The width of `words` in `font`, with the window's fonts
pub fn width(ctx: &Context, words: &str, font: FontId) -> f32 {
    ctx.fonts_mut(|f| f.layout_no_wrap(words.into(), font, Color32::WHITE).size().x)
}

/// The widest cell of column `i` in `font`, `extra` added to each
fn widest(ctx: &Context, i: usize, rows: &[Row], font: FontId, extra: f32) -> f32 {
    rows.iter()
        .filter_map(|r| r.cells.get(i))
        .map(|w| width(ctx, w, font.clone()) + extra)
        .fold(0.0, f32::max)
}

/// The widest Size cell of column `i`: its pill, and on a VIP row the VIP pill after it
fn widest_size(ctx: &Context, i: usize, rows: &[Row]) -> f32 {
    let pill = |words: &str| if words.is_empty() { 0.0 } else { width(ctx, words, semibold(SMALL)) + PILL };
    let vip = GAP + pill("VIP");
    rows.iter()
        .map(|r| pill(r.cells.get(i).map_or("", String::as_str)) + if r.vip { vip } else { 0.0 })
        .fold(0.0, f32::max)
}

/// The width of column `i`: its widest cell or its name; the title's is not measured (it takes the rest)
fn fit(ctx: &Context, c: &Col, i: usize, rows: &[Row]) -> f32 {
    let (font, extra) = match c.cell {
        Cell::Pill => (semibold(SMALL), PILL),
        Cell::Hash | Cell::Commit | Cell::Name => (FontId::monospace(12.0), 0.0),
        Cell::Mark => (regular(BODY), MARK), // the mark, then the number
        _ => (regular(BODY), 0.0),
    };
    let cells = if c.cell == Cell::Size { widest_size(ctx, i, rows) } else { widest(ctx, i, rows, font, extra) };
    let name = width(ctx, c.name, semibold(SMALL)) + SORT;
    cells.max(name) + SIDES
}

/// Every column's width: the fitted ones (the last one with `slot` more, the room of the row actions, unless it is the
/// title), the widest cut back only when they would leave the title under `TITLE`
pub fn fit_all(ctx: &Context, cols: &[Col], rows: &[Row], room: f32, slot: f32) -> Vec<f32> {
    let mut w: Vec<f32> = cols
        .iter()
        .enumerate()
        .map(|(i, c)| match c.cell {
            Cell::Title => 0.0,
            Cell::Number => NUMBER.max(widest(ctx, i, rows, regular(BODY), SIDES)), // a place is a figure: "40" fits
            _ => fit(ctx, c, i, rows),
        })
        .collect();
    if let Some(l) = w.last_mut().filter(|_| cols.last().is_some_and(|c| c.cell != Cell::Title)) {
        *l += slot;
    }
    let spare = (room - TITLE - w.iter().sum::<f32>()).min(0.0);
    if let Some(i) = (0..w.len()).max_by(|&a, &b| w[a].total_cmp(&w[b])) {
        w[i] = (w[i] + spare).max(40.0);
    }
    w
}
