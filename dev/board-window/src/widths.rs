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
const SORT: f32 = 20.0; // a sorted name's arrow and its gap, and the name button's padding

fn width(ctx: &Context, words: &str, font: FontId) -> f32 {
    ctx.fonts_mut(|f| f.layout_no_wrap(words.into(), font, Color32::WHITE).size().x)
}

/// The width of column `i`: its widest cell or its name; the title's is not measured (it takes the rest)
fn fit(ctx: &Context, c: &Col, i: usize, rows: &[Row]) -> f32 {
    let (font, extra) = match c.cell {
        Cell::Pill => (semibold(SMALL), PILL),
        Cell::Hash => (FontId::monospace(12.0), 0.0),
        _ => (regular(BODY), 0.0),
    };
    let cells = rows
        .iter()
        .filter_map(|r| r.cells.get(i))
        .map(|words| width(ctx, words, font.clone()) + extra)
        .fold(0.0, f32::max);
    let name = width(ctx, c.name, semibold(SMALL)) + SORT;
    cells.max(name) + SIDES
}

/// Every column's width: the fitted ones, the widest cut back only when they would leave the title under `TITLE`
pub fn fit_all(ctx: &Context, cols: &[Col], rows: &[Row], room: f32) -> Vec<f32> {
    let mut w: Vec<f32> = cols
        .iter()
        .enumerate()
        .map(|(i, c)| match c.cell {
            Cell::Title => 0.0,
            Cell::Number => NUMBER,
            _ => fit(ctx, c, i, rows),
        })
        .collect();
    let spare = (room - TITLE - w.iter().sum::<f32>()).min(0.0);
    if let Some(i) = (0..w.len()).max_by(|&a, &b| w[a].total_cmp(&w[b])) {
        w[i] = (w[i] + spare).max(40.0);
    }
    w
}
