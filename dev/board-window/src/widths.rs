use crate::tables::{Cell, Col, Row};
use eframe::egui::{Context, FontId, Id};
use prw_ui::theme::{regular, semibold, BODY, GAP, MARK_BOX, SMALL};

pub const NUMBER: f32 = 28.0;
pub const CAP: f32 = 200.0;
pub const MIN_TITLE: f32 = 60.0;
pub const MIN_COL: f32 = 30.0;
const TITLE: f32 = 160.0;
const SIDES: f32 = 10.0;
const PILL: f32 = 16.0;
const SORT: f32 = 20.0;

pub fn min_for(cell: Cell) -> f32 {
    if cell == Cell::Title {
        MIN_TITLE
    } else {
        MIN_COL
    }
}

#[derive(Clone, Debug, Default)]
pub struct ColWidths {
    pub room: f32,
    pub cols: Vec<f32>,
    customized: bool,
}

impl ColWidths {
    fn id(key: &str) -> Id {
        Id::unique(("board-window-col-widths", key))
    }

    pub fn load(ctx: &Context, key: &str) -> Self {
        ctx.data(|d| d.get_temp::<Self>(Self::id(key)))
            .unwrap_or_default()
    }

    pub fn save(&self, ctx: &Context, key: &str) {
        ctx.data_mut(|d| d.insert_temp(Self::id(key), self.clone()));
    }

    pub fn sync(&mut self, widths: &Widths<'_>, cols: &[Col], room: f32, slot: f32, gap: f32) {
        if !self.customized || self.cols.len() != cols.len() || (self.room - room).abs() > 0.5 {
            self.cols = widths.fit_exact(cols, room, slot, gap);
            self.room = room;
            self.customized = false;
        }
    }

    pub fn drag(&mut self, i: usize, delta: f32, cols: &[Col]) -> bool {
        if i + 1 >= self.cols.len() || i + 1 >= cols.len() {
            return false;
        }
        let min_a = min_for(cols[i].cell);
        let min_b = min_for(cols[i + 1].cell);
        let lo = (min_a - self.cols[i]).min(0.0);
        let hi = (self.cols[i + 1] - min_b).max(0.0);
        let d = delta.clamp(lo, hi);
        if d.abs() < 1e-4 {
            return false;
        }
        self.cols[i] += d;
        self.cols[i + 1] -= d;
        self.customized = true;
        true
    }

    pub fn auto_fit(&mut self, i: usize, target: f32, cols: &[Col]) -> bool {
        if i + 1 >= self.cols.len() || i + 1 >= cols.len() {
            return false;
        }
        let want = target.max(min_for(cols[i].cell));
        self.drag(i, want - self.cols[i], cols)
    }
}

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

    pub fn fit_exact(&self, cols: &[Col], room: f32, slot: f32, gap: f32) -> Vec<f32> {
        if cols.is_empty() {
            return vec![];
        }
        let mut w = self.fit_all(cols, room, slot);
        let gaps = u16::try_from(cols.len().saturating_sub(1)).map_or(0.0, f32::from) * gap;
        let usable = (room - gaps).max(0.0);
        for (i, c) in cols.iter().enumerate() {
            if c.cell != Cell::Title {
                w[i] = w[i].max(MIN_COL);
            }
        }
        let titles: Vec<usize> = cols
            .iter()
            .enumerate()
            .filter(|(_, c)| c.cell == Cell::Title)
            .map(|(i, _)| i)
            .collect();
        if titles.is_empty() {
            let sum: f32 = w.iter().sum();
            if sum < usable {
                let count = u16::try_from(cols.len()).map_or(1.0, f32::from);
                let add = (usable - sum) / count;
                for x in &mut w {
                    *x += add;
                }
            }
        } else {
            let fixed: f32 = cols
                .iter()
                .enumerate()
                .filter(|(_, c)| c.cell != Cell::Title)
                .map(|(i, _)| w[i])
                .sum();
            let count = u16::try_from(titles.len()).map_or(1.0, f32::from);
            let each = ((usable - fixed) / count).max(MIN_TITLE);
            for i in titles {
                w[i] = each;
            }
        }
        let sum: f32 = w.iter().sum();
        if sum > usable + 0.01 {
            Self::shrink_to_fit(&mut w, cols, sum - usable);
            let after: f32 = w.iter().sum();
            if after > usable + 0.01 && after > 0.0 {
                let scale = usable / after;
                for x in &mut w {
                    *x *= scale;
                }
            }
        }
        w
    }

    pub fn auto_fit(&self, c: &Col, i: usize, is_last: bool, slot: f32) -> f32 {
        let mut w = match c.cell {
            Cell::Number => NUMBER
                .max(self.widest(i, &regular(BODY), SIDES))
                .max(Self::text(self.ctx, c.name, regular(SMALL)) + SIDES),
            Cell::Title => {
                let body = self
                    .rows
                    .iter()
                    .map(|r| {
                        let title = r
                            .cells
                            .get(i)
                            .map_or(0.0, |w| Self::text(self.ctx, w, regular(BODY)));
                        let note = if r.note.is_empty() {
                            0.0
                        } else {
                            6.0 + Self::text(self.ctx, &r.note, regular(SMALL))
                        };
                        title + note
                    })
                    .fold(0.0, f32::max);
                let head = Self::text(self.ctx, c.name, semibold(SMALL)) + SORT;
                body.max(head) + SIDES
            }
            _ => self.fit(c, i),
        };
        if is_last && c.cell != Cell::Title {
            w += slot;
        }
        w.max(min_for(c.cell))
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
