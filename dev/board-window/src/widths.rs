use crate::tables::{Cell, Col, Row};
use eframe::egui::{Context, FontId};
use prw_ui::theme::{regular, semibold, BODY, GAP, MARK_BOX, SMALL};

pub const NUMBER: f32 = 28.0;
pub const CAP: f32 = 200.0;
pub const MIN_TITLE: f32 = 60.0;
pub const MIN_COL: f32 = 30.0;
const TITLE: f32 = 160.0;
const SIDES: f32 = 10.0;
const PILL: f32 = 16.0;
const SORT: f32 = 20.0;

pub struct Widths<'a> {
    ctx: &'a Context,
    rows: &'a [Row],
}

impl<'a> Widths<'a> {
    pub fn new(ctx: &'a Context, rows: &'a [Row]) -> Self {
        Self { ctx, rows }
    }

    pub fn text(ctx: &Context, words: &str, font: FontId) -> f32 {
        prw_ui::parts::text_width(ctx, words, font)
    }

    fn widest(&self, i: usize, font: &FontId, extra: f32) -> f32 {
        self.rows
            .iter()
            .filter_map(|r| r.cells.get(i))
            .map(|w| Self::text(self.ctx, w, font.clone()) + extra)
            .fold(0.0, f32::max)
    }

    fn widest_size(&self, i: usize) -> f32 {
        let pill = |words: &str| {
            if words.is_empty() {
                0.0
            } else {
                Self::text(self.ctx, words, semibold(SMALL)) + PILL
            }
        };
        self.rows
            .iter()
            .map(|r| {
                let tag = if r.priority.goes_first() {
                    GAP.x + pill(r.priority.label())
                } else {
                    0.0
                };
                pill(r.cells.get(i).map_or("", String::as_str)) + tag
            })
            .fold(0.0, f32::max)
    }

    fn fit(&self, c: &Col, i: usize) -> f32 {
        let (font, extra) = match c.cell {
            Cell::Pill | Cell::Priority | Cell::Letter => (semibold(SMALL), PILL),
            Cell::Hash | Cell::Commit | Cell::Name => (FontId::monospace(12.0), 0.0),
            _ => (regular(BODY), 0.0),
        };
        let cells = match c.cell {
            Cell::Size => self.widest_size(i),
            Cell::Mark => {
                MARK_BOX
                    + GAP.x
                    + self
                        .widest(i, &font, 0.0)
                        .max(Self::text(self.ctx, "00", font))
            }
            _ => self.widest(i, &font, extra),
        };
        let name = Self::text(self.ctx, c.name, semibold(SMALL)) + SORT;
        cells.max(name) + SIDES
    }

    pub fn fit_all(&self, cols: &[Col], room: f32, slot: f32) -> Vec<f32> {
        let mut w: Vec<f32> = cols
            .iter()
            .enumerate()
            .map(|(i, c)| match c.cell {
                Cell::Title => 0.0,
                Cell::Number => NUMBER
                    .max(self.widest(i, &regular(BODY), SIDES))
                    .max(Self::text(self.ctx, c.name, regular(SMALL)) + SIDES),
                Cell::Name | Cell::Quiet => self.fit(c, i).min(CAP),
                _ => self.fit(c, i),
            })
            .collect();
        if let Some(l) = w
            .last_mut()
            .filter(|_| cols.last().is_some_and(|c| c.cell != Cell::Title))
        {
            *l += slot;
        }
        let gaps = u16::try_from(cols.len().saturating_sub(1)).map_or(0.0, f32::from) * GAP.x;
        let has_title = cols.iter().any(|c| c.cell == Cell::Title);
        let used = |w: &[f32]| -> f32 {
            cols.iter()
                .enumerate()
                .filter(|(_, c)| c.cell != Cell::Title)
                .map(|(i, _)| w[i].max(MIN_COL))
                .sum()
        };
        let title_want = if has_title { TITLE } else { 0.0 };
        let spare = (room - gaps - title_want - used(&w)).min(0.0);
        if let Some(i) = (0..w.len())
            .filter(|&i| cols[i].cell != Cell::Title)
            .max_by(|&a, &b| w[a].total_cmp(&w[b]))
        {
            w[i] = (w[i] + spare).max(40.0);
        }
        let min_title = if has_title { MIN_TITLE } else { 0.0 };
        let excess = used(&w) + gaps + min_title - room;
        if excess > 0.0 {
            Self::shrink_to_fit(&mut w, cols, excess);
        }
        w
    }

    fn shrink_to_fit(w: &mut [f32], cols: &[Col], mut excess: f32) {
        while excess > 0.5 {
            let top = cols
                .iter()
                .enumerate()
                .filter(|(i, c)| c.cell != Cell::Title && w[*i] > MIN_COL)
                .map(|(i, _)| w[i])
                .fold(0.0_f32, f32::max);
            if top <= MIN_COL {
                break;
            }
            let next = cols
                .iter()
                .enumerate()
                .filter(|(i, c)| c.cell != Cell::Title && w[*i] < top - 0.5)
                .map(|(i, _)| w[i])
                .fold(MIN_COL, f32::max);
            let at_top: Vec<usize> = cols
                .iter()
                .enumerate()
                .filter(|(i, c)| c.cell != Cell::Title && w[*i] >= top - 0.5)
                .map(|(i, _)| i)
                .collect();
            let count = u16::try_from(at_top.len()).map_or(1.0, f32::from);
            let drop = (top - next).min(excess / count);
            for i in at_top {
                w[i] = (w[i] - drop).max(MIN_COL);
            }
            excess -= drop * count;
        }
    }
}

#[cfg(test)]
#[path = "tests/widths.rs"]
mod tests;
