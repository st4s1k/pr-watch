use std::num::NonZeroU16;

pub use prw_core::session::{
    TermCursor as LocalCursor, TermHue as LocalHue, TermRun as LocalRun, TermSize as LocalSize,
    TermSnapshot as LocalSnapshot, TermStyle as LocalStyle,
};

const SCROLLBACK: usize = 2000;

fn nonzero(n: u16) -> NonZeroU16 {
    NonZeroU16::new(n).unwrap_or(NonZeroU16::MIN)
}

fn hue_of(color: vt100::Color, default: LocalHue) -> LocalHue {
    match color {
        vt100::Color::Default => default,
        vt100::Color::Idx(n) => LocalHue::xterm(n),
        vt100::Color::Rgb(r, g, b) => LocalHue::Rgb { r, g, b },
    }
}

fn style_of(cell: &vt100::Cell) -> LocalStyle {
    let mut bits = 0;
    if cell.bold() {
        bits |= LocalStyle::BOLD;
    }
    if cell.dim() {
        bits |= LocalStyle::DIM;
    }
    if cell.italic() {
        bits |= LocalStyle::ITALIC;
    }
    if cell.underline() {
        bits |= LocalStyle::UNDER;
    }
    LocalStyle::from_bits(bits)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct CellLook {
    fg: LocalHue,
    bg: LocalHue,
    style: LocalStyle,
}

pub struct LocalTerm {
    parser: vt100::Parser,
    size: LocalSize,
    version: u64,
}

impl LocalTerm {
    pub fn new(size: LocalSize) -> Self {
        let size = LocalSize::new(size.cols, size.rows);
        Self {
            parser: vt100::Parser::new(nonzero(size.rows), nonzero(size.cols), SCROLLBACK),
            size,
            version: 0,
        }
    }

    pub fn paint_rows(ansi: &str, size: LocalSize) -> Vec<Vec<LocalRun>> {
        let size = LocalSize::new(size.cols, size.rows);
        let mut parser = vt100::Parser::new(nonzero(size.rows), nonzero(size.cols), 0);
        parser.process(ansi.as_bytes());
        Self::extract_rows(parser.screen(), size.cols, size.rows)
    }

    pub fn process(&mut self, bytes: &[u8]) {
        self.parser.process(bytes);
        self.version = self.version.saturating_add(1);
    }

    pub fn resize(&mut self, size: LocalSize) {
        let next = LocalSize::new(size.cols, size.rows);
        if next != self.size {
            self.parser
                .screen_mut()
                .set_size(nonzero(next.rows), nonzero(next.cols));
            self.size = next;
            self.version = self.version.saturating_add(1);
        }
    }

    pub fn clear(&mut self) {
        self.parser =
            vt100::Parser::new(nonzero(self.size.rows), nonzero(self.size.cols), SCROLLBACK);
        self.version = self.version.saturating_add(1);
    }

    pub fn size(&self) -> LocalSize {
        self.size
    }

    pub fn version(&self) -> u64 {
        self.version
    }

    pub fn bump_version(&mut self) {
        self.version = self.version.saturating_add(1);
    }

    pub fn snapshot(&mut self) -> LocalSnapshot {
        let mut rows = self.scrollback_rows();
        let history = rows.len();
        self.parser.screen_mut().set_scrollback(0);
        let screen = self.parser.screen();
        let (cursor_row, cursor_col) = screen.cursor_position();
        let visible = !screen.hide_cursor();
        let bracketed_paste = screen.bracketed_paste();
        let mut live = Self::extract_rows(screen, self.size.cols, self.size.rows);
        let min_rows = if visible {
            usize::from(cursor_row).saturating_add(1)
        } else {
            0
        };
        while live.len() > min_rows && live.last().is_some_and(Vec::is_empty) {
            live.pop();
        }
        rows.append(&mut live);
        LocalSnapshot {
            rows,
            cursor: LocalCursor {
                row: history.saturating_add(usize::from(cursor_row)),
                col: cursor_col,
                visible,
            },
            size: self.size,
            version: self.version,
            bracketed_paste,
        }
    }

    fn scrollback_rows(&mut self) -> Vec<Vec<LocalRun>> {
        let kept = self.parser.screen().scrollback_len();
        let page = usize::from(self.size.rows);
        let mut offset = kept;
        let mut rows = Vec::with_capacity(kept);
        while offset > 0 {
            self.parser.screen_mut().set_scrollback(offset);
            let take = page.min(offset);
            let take_u16 = u16::try_from(take).unwrap_or(self.size.rows);
            let extracted = Self::extract_rows(self.parser.screen(), self.size.cols, take_u16);
            rows.extend(extracted);
            offset -= take;
        }
        rows
    }

    fn extract_rows(screen: &vt100::Screen, cols: u16, row_count: u16) -> Vec<Vec<LocalRun>> {
        (0..row_count)
            .map(|row| Self::extract_row(screen, row, cols))
            .collect()
    }

    fn extract_row(screen: &vt100::Screen, row: u16, cols: u16) -> Vec<LocalRun> {
        let mut runs: Vec<LocalRun> = Vec::new();
        for col in 0..cols {
            let Some(cell) = screen.cell(row, col) else {
                continue;
            };
            if cell.is_wide_continuation() {
                continue;
            }
            let text = if cell.has_contents() {
                cell.contents()
            } else {
                " "
            };
            let look = Self::cell_look(cell);
            match runs.last_mut() {
                Some(last) if last.same_look(look.fg, look.bg, look.style) => {
                    last.text.push_str(text);
                }
                _ => runs.push(LocalRun {
                    text: text.to_string(),
                    fg: look.fg,
                    bg: look.bg,
                    style: look.style,
                }),
            }
        }
        Self::trim_end(&mut runs);
        runs
    }

    fn cell_look(cell: &vt100::Cell) -> CellLook {
        let mut fg = hue_of(cell.fgcolor(), LocalHue::Text);
        let mut bg = hue_of(cell.bgcolor(), LocalHue::Ground);
        if cell.inverse() {
            std::mem::swap(&mut fg, &mut bg);
        }
        let style = style_of(cell);
        CellLook { fg, bg, style }
    }

    fn trim_end(runs: &mut Vec<LocalRun>) {
        if let Some(last) = runs.last_mut().filter(|run| run.is_plain()) {
            last.text.truncate(last.text.trim_end().len());
        }
        if runs.last().is_some_and(|run| run.text.is_empty()) {
            runs.pop();
        }
    }
}

#[cfg(test)]
#[path = "tests/localterm.rs"]
mod tests;
