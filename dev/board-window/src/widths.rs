// How wide a table's columns are: each but the title is as wide as its widest cell or its name, measured with the
// window's fonts before the table is built (the maintainer, 2026-10-30: "you can expand the column width to fit the
// content"). An automatic column sized itself on its first frame and never grew when a wider cell came later.
use crate::tables::{Cell, Col, Row};
use crate::theme::{regular, semibold, BODY, GAP, MARK_BOX, SMALL};
use eframe::egui::{Context, FontId};

pub const NUMBER: f32 = 28.0; // a row's place
pub const CAP: f32 = 200.0; // the most a name or a "Waits for" column takes (the maintainer, 2026-11-13: "Yes, 200 px")
const TITLE: f32 = 160.0; // the least the title column keeps
const SIDES: f32 = 10.0; // the room a cell keeps on both sides of its words
const PILL: f32 = 16.0; // a pill's own side margins
const SORT: f32 = 20.0; // a sorted name's arrow and its gap, and the name button's padding

/// A table's rows, measured with the window's fonts
pub struct Widths<'a> {
    ctx: &'a Context,
    rows: &'a [Row],
}

impl<'a> Widths<'a> {
    pub fn new(ctx: &'a Context, rows: &'a [Row]) -> Self {
        Self { ctx, rows }
    }

    /// The width of `words` in `font`, with the window's fonts
    pub fn text(ctx: &Context, words: &str, font: FontId) -> f32 {
        prw_ui::parts::text_width(ctx, words, font)
    }

    /// The widest cell of column `i` in `font`, `extra` added to each
    fn widest(&self, i: usize, font: FontId, extra: f32) -> f32 {
        self.rows
            .iter()
            .filter_map(|r| r.cells.get(i))
            .map(|w| Self::text(self.ctx, w, font.clone()) + extra)
            .fold(0.0, f32::max)
    }

    /// The widest Size cell of column `i`: its pill, and on a VIP row the VIP pill after it
    fn widest_size(&self, i: usize) -> f32 {
        let pill = |words: &str| {
            if words.is_empty() {
                0.0
            } else {
                Self::text(self.ctx, words, semibold(SMALL)) + PILL
            }
        };
        let vip = GAP.x + pill("VIP");
        self.rows
            .iter()
            .map(|r| {
                pill(r.cells.get(i).map_or("", String::as_str)) + if r.vip { vip } else { 0.0 }
            })
            .fold(0.0, f32::max)
    }

    /// The width of column `i`: its widest cell or its name; the title's is not measured (it takes the rest)
    fn fit(&self, c: &Col, i: usize) -> f32 {
        let (font, extra) = match c.cell {
            Cell::Pill => (semibold(SMALL), PILL),
            Cell::Hash | Cell::Commit | Cell::Name => (FontId::monospace(12.0), 0.0),
            _ => (regular(BODY), 0.0),
        };
        let cells = match c.cell {
            Cell::Size => self.widest_size(i),
            // the mark, the gap, then the widest number (two digits at least)
            Cell::Mark => {
                MARK_BOX
                    + GAP.x
                    + self
                        .widest(i, font.clone(), 0.0)
                        .max(Self::text(self.ctx, "00", font))
            }
            _ => self.widest(i, font, extra),
        };
        let name = Self::text(self.ctx, c.name, semibold(SMALL)) + SORT;
        cells.max(name) + SIDES
    }

    /// Every column's width: the fitted ones (the last one with `slot` more, the room of the row actions, unless it is the
    /// title), the widest cut back only when they would leave the title under `TITLE`
    pub fn fit_all(&self, cols: &[Col], room: f32, slot: f32) -> Vec<f32> {
        let mut w: Vec<f32> = cols
            .iter()
            .enumerate()
            .map(|(i, c)| match c.cell {
                Cell::Title => 0.0,
                Cell::Number => NUMBER.max(self.widest(i, regular(BODY), SIDES)), // a place is a figure: "40" fits
                Cell::Name | Cell::Quiet => self.fit(c, i).min(CAP), // cut with … past it, whole on hover
                _ => self.fit(c, i),
            })
            .collect();
        if let Some(l) = w
            .last_mut()
            .filter(|_| cols.last().is_some_and(|c| c.cell != Cell::Title))
        {
            *l += slot;
        }
        let spare = (room - TITLE - w.iter().sum::<f32>()).min(0.0);
        if let Some(i) = (0..w.len()).max_by(|&a, &b| w[a].total_cmp(&w[b])) {
            w[i] = (w[i] + spare).max(40.0);
        }
        w
    }
}

#[cfg(test)]
#[path = "tests/widths.rs"]
mod tests;
