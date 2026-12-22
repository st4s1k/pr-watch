use crate::tables::{Cell, Col, Row, Stays, Table};
use eframe::egui::{Context, FontId, Id};
use prw_ui::theme::{regular, semibold, BODY, GAP, GROUP_TEXT, MARK_BOX, SECTION_GAP, SMALL};

pub const NUMBER: f32 = 28.0;
pub const CAP: f32 = 200.0;
pub const MIN_TITLE: f32 = 60.0;
pub const MIN_COL: f32 = 30.0;
const TITLE: f32 = 160.0;
const NAME_LEAST: f32 = 90.0;
const QUIET_LEAST: f32 = 60.0;
const SIDES: f32 = 10.0;
const PILL: f32 = 16.0;
const SORT: f32 = 20.0;

pub fn name_font() -> FontId {
    FontId::monospace(GROUP_TEXT)
}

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

    #[cfg(test)]
    pub fn sync(&mut self, widths: &Widths<'_>, cols: &[Col], room: f32, slot: f32, gap: f32) {
        let kept: Vec<usize> = (0..cols.len()).collect();
        self.sync_drawn(widths, cols, &kept, room, slot, gap);
    }

    pub fn sync_drawn(
        &mut self,
        widths: &Widths<'_>,
        cols: &[Col],
        kept: &[usize],
        room: f32,
        slot: f32,
        gap: f32,
    ) {
        if !self.customized || self.cols.len() != cols.len() || (self.room - room).abs() > 0.5 {
            self.cols = widths.fit_exact_idx(cols, kept, room, slot, gap);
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

    pub fn total(&self, gap: f32) -> f32 {
        let gaps = u16::try_from(self.cols.len().saturating_sub(1)).map_or(0.0, f32::from) * gap;
        self.cols.iter().sum::<f32>() + gaps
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

    fn widest_day(&self, i: usize) -> f32 {
        self.rows
            .iter()
            .filter_map(|r| r.cells.get(i).map(|when| Self::day_of(when)))
            .map(|day| Self::text(self.ctx, day, regular(BODY)))
            .fold(0.0, f32::max)
    }

    pub fn day_of(when: &str) -> &str {
        when.split_whitespace().next().unwrap_or_default()
    }

    fn fit(&self, c: &Col, i: usize) -> f32 {
        let (font, extra) = match c.cell {
            Cell::Pill | Cell::Priority | Cell::Letter => (semibold(SMALL), PILL),
            Cell::Hash | Cell::Commit | Cell::Name => (name_font(), 0.0),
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

    fn min_width_idx(&self, cols: &[Col], d: usize, full: usize) -> f32 {
        let base = match cols[d].cell {
            Cell::Title => MIN_TITLE,
            Cell::Pill | Cell::Letter | Cell::Priority => self.widest(full, &semibold(SMALL), PILL),
            Cell::Size => self.widest_size(full),
            Cell::Time => self.widest_day(full),
            Cell::Hash | Cell::Commit => self.widest(full, &name_font(), 0.0),
            Cell::Name => self.widest(full, &name_font(), 0.0).min(NAME_LEAST),
            Cell::Quiet => self.widest(full, &regular(BODY), 0.0).min(QUIET_LEAST),
            Cell::Fixed | Cell::Cost => self.widest(full, &regular(BODY), 0.0),
            Cell::Number | Cell::Mark => MIN_COL,
        }
        .max(Self::text(self.ctx, cols[d].name, regular(SMALL)))
        .max(MIN_COL)
        .ceil();
        let pad = if Table::pad_right_after(cols, d) {
            SECTION_GAP
        } else {
            0.0
        };
        base + pad
    }

    fn natural_col(&self, cols: &[Col], d: usize, full: usize) -> f32 {
        let c = &cols[d];
        let base = match c.cell {
            Cell::Title => 0.0,
            Cell::Number => NUMBER
                .max(self.widest(full, &regular(BODY), SIDES))
                .max(Self::text(self.ctx, c.name, regular(SMALL)) + SIDES),
            Cell::Name | Cell::Quiet => self.fit(c, full).min(CAP),
            _ => self.fit(c, full),
        };
        if c.cell != Cell::Title && Table::pad_right_after(cols, d) {
            base + SECTION_GAP
        } else {
            base
        }
    }

    pub fn drawn(&self, cols: &[Col], room: f32, slot: f32, gap: f32) -> Vec<usize> {
        let mut kept = self.with_whole_title(cols, room, slot, gap);
        while self.squeezed(cols, &kept, slot, gap) > room
            && Self::drop_last(cols, &mut kept, Stays::WhileRowFits)
        {}
        kept
    }

    pub fn with_whole_title(&self, cols: &[Col], room: f32, slot: f32, gap: f32) -> Vec<usize> {
        let mut kept: Vec<usize> = (0..cols.len()).collect();
        if !cols.iter().any(|c| c.cell == Cell::Title) {
            return kept;
        }
        let natural = |kept: &[usize]| -> f32 {
            let sub = Self::of(cols, kept);
            kept.iter()
                .enumerate()
                .map(|(d, &full)| self.natural_col(&sub, d, full))
                .sum()
        };
        while natural(&kept) + slot + Self::gaps(&kept, gap) > room - TITLE
            && Self::drop_last(cols, &mut kept, Stays::WithWholeTitle)
        {}
        kept
    }

    fn drop_last(cols: &[Col], kept: &mut Vec<usize>, stays: Stays) -> bool {
        let at = kept.iter().rposition(|&i| cols[i].stays == stays);
        at.map(|at| kept.remove(at)).is_some()
    }

    fn of<'c>(cols: &[Col<'c>], kept: &[usize]) -> Vec<Col<'c>> {
        kept.iter().map(|&i| cols[i]).collect()
    }

    fn gaps(kept: &[usize], gap: f32) -> f32 {
        u16::try_from(kept.len().saturating_sub(1)).map_or(0.0, f32::from) * gap
    }

    pub fn least(&self, cols: &[Col], kept: &[usize], slot: f32, gap: f32) -> f32 {
        let title = if kept.iter().any(|&i| cols[i].cell == Cell::Title) {
            TITLE - MIN_TITLE
        } else {
            0.0
        };
        self.squeezed(cols, kept, slot, gap) + title
    }

    fn squeezed(&self, cols: &[Col], kept: &[usize], slot: f32, gap: f32) -> f32 {
        let mins = self.mins(&Self::of(cols, kept), kept, slot);
        mins.iter().sum::<f32>() + Self::gaps(kept, gap)
    }

    fn mins(&self, cols: &[Col], kept: &[usize], slot: f32) -> Vec<f32> {
        let last = kept.len().saturating_sub(1);
        kept.iter()
            .enumerate()
            .map(|(d, &full)| {
                self.min_width_idx(cols, d, full) + if d == last { slot } else { 0.0 }
            })
            .collect()
    }

    #[cfg(test)]
    pub fn fit_all(&self, cols: &[Col], room: f32, slot: f32) -> Vec<f32> {
        let kept: Vec<usize> = (0..cols.len()).collect();
        self.fit_all_idx(cols, &kept, room, slot)
    }

    pub fn fit_all_idx(&self, cols: &[Col], kept: &[usize], room: f32, slot: f32) -> Vec<f32> {
        let mins = self.mins(cols, kept, slot);
        let mut w: Vec<f32> = kept
            .iter()
            .enumerate()
            .map(|(d, &full)| self.natural_col(cols, d, full))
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
                .map(|(i, _)| w[i].max(mins[i]))
                .sum()
        };
        let title_want = if has_title { TITLE } else { 0.0 };
        let excess = used(&w) + gaps + title_want - room;
        if excess > 0.0 {
            Self::shrink_to_fit(&mut w, cols, &mins, excess);
        }
        w
    }

    pub fn fit_exact_idx(
        &self,
        cols: &[Col],
        kept: &[usize],
        room: f32,
        slot: f32,
        gap: f32,
    ) -> Vec<f32> {
        if cols.is_empty() {
            return vec![];
        }
        let mins = self.mins(cols, kept, slot);
        let mut w = self.fit_all_idx(cols, kept, room, slot);
        let gaps = u16::try_from(cols.len().saturating_sub(1)).map_or(0.0, f32::from) * gap;
        let usable = (room - gaps).max(0.0);
        for (i, c) in cols.iter().enumerate() {
            if c.cell != Cell::Title {
                w[i] = w[i].max(mins[i]);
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
            for &i in &titles {
                w[i] = each.max(mins[i]);
            }
        }
        let sum: f32 = w.iter().sum();
        if sum > usable + 0.01 {
            Self::shrink_to_fit(&mut w, cols, &mins, sum - usable);
        }
        for (i, c) in cols.iter().enumerate() {
            let full = self.widest(kept[i], &regular(BODY), 0.0);
            if c.cell == Cell::Time && w[i] < full {
                w[i] = mins[i];
            }
        }
        let fits = w.iter().sum::<f32>() <= usable + 0.01;
        for (i, x) in w.iter_mut().enumerate() {
            *x = x.round().max(mins[i].ceil());
        }
        if fits {
            let sum_after: f32 = w.iter().sum();
            let diff = usable.round() - sum_after;
            if let Some(idx) = titles.first().copied().or_else(|| {
                (0..w.len())
                    .filter(|&i| w[i] + diff >= mins[i].ceil())
                    .max_by(|&a, &b| w[a].total_cmp(&w[b]))
            }) {
                if w[idx] + diff >= mins[idx].ceil() {
                    w[idx] += diff;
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
        w.max(min_for(c.cell)).round()
    }

    fn shrink_to_fit(w: &mut [f32], cols: &[Col], mins: &[f32], mut excess: f32) {
        while excess > 0.5 {
            let top = cols
                .iter()
                .enumerate()
                .filter(|(i, c)| c.cell != Cell::Title && w[*i] > mins[*i] + 0.5)
                .map(|(i, _)| w[i])
                .fold(0.0_f32, f32::max);
            if top <= 0.0 {
                break;
            }
            let next = cols
                .iter()
                .enumerate()
                .filter(|(i, c)| c.cell != Cell::Title && w[*i] < top - 0.5)
                .map(|(i, _)| w[i].max(mins[i]))
                .fold(0.0_f32, f32::max);
            let at_top: Vec<(usize, f32)> = cols
                .iter()
                .enumerate()
                .filter(|(i, c)| {
                    c.cell != Cell::Title && w[*i] >= top - 0.5 && w[*i] > mins[*i] + 0.5
                })
                .map(|(i, _)| (i, w[i] - mins[i]))
                .collect();
            if at_top.is_empty() {
                break;
            }
            let count = u16::try_from(at_top.len()).map_or(1.0, f32::from);
            let step = (top - next).min(excess / count);
            let mut reduced = 0.0;
            for (i, room) in at_top {
                let drop = step.min(room);
                w[i] -= drop;
                reduced += drop;
            }
            if reduced <= 0.01 {
                break;
            }
            excess -= reduced;
        }
    }
}

#[cfg(test)]
#[path = "tests/widths.rs"]
mod tests;
