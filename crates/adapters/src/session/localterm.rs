use std::num::NonZeroU16;

const SCROLLBACK: usize = 2000;
const XTERM_LEVELS: [u8; 6] = [0, 95, 135, 175, 215, 255];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LocalSize {
    pub cols: u16,
    pub rows: u16,
}

impl LocalSize {
    pub fn new(cols: u16, rows: u16) -> Self {
        Self {
            cols: cols.max(1),
            rows: rows.max(1),
        }
    }

    fn nonzero_cols(self) -> NonZeroU16 {
        NonZeroU16::new(self.cols).unwrap_or(NonZeroU16::MIN)
    }

    fn nonzero_rows(self) -> NonZeroU16 {
        NonZeroU16::new(self.rows).unwrap_or(NonZeroU16::MIN)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LocalCursor {
    pub row: usize,
    pub col: u16,
    pub visible: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LocalHue {
    Text,
    Ground,
    Ansi(u8),
    Rgb { r: u8, g: u8, b: u8 },
}

impl LocalHue {
    pub fn of(color: vt100::Color, default: Self) -> Self {
        match color {
            vt100::Color::Default => default,
            vt100::Color::Idx(n) if n < 16 => Self::Ansi(n),
            vt100::Color::Idx(n) => Self::xterm(n),
            vt100::Color::Rgb(r, g, b) => Self::Rgb { r, g, b },
        }
    }

    fn xterm(n: u8) -> Self {
        if n >= 232 {
            let grey = 8 + 10 * (n - 232);
            return Self::Rgb {
                r: grey,
                g: grey,
                b: grey,
            };
        }
        let cube = n - 16;
        let level = |part: u8| XTERM_LEVELS[usize::from(part % 6)];
        Self::Rgb {
            r: level(cube / 36),
            g: level(cube / 6),
            b: level(cube),
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct LocalStyle(u8);

impl LocalStyle {
    const BOLD: u8 = 1;
    const DIM: u8 = 2;
    const ITALIC: u8 = 4;
    const UNDER: u8 = 8;

    pub(crate) fn of(cell: &vt100::Cell) -> Self {
        let mut bits = 0;
        if cell.bold() {
            bits |= Self::BOLD;
        }
        if cell.dim() {
            bits |= Self::DIM;
        }
        if cell.italic() {
            bits |= Self::ITALIC;
        }
        if cell.underline() {
            bits |= Self::UNDER;
        }
        Self(bits)
    }

    pub fn bold(self) -> bool {
        self.0 & Self::BOLD != 0
    }

    pub fn dim(self) -> bool {
        self.0 & Self::DIM != 0
    }

    pub fn italic(self) -> bool {
        self.0 & Self::ITALIC != 0
    }

    pub fn under(self) -> bool {
        self.0 & Self::UNDER != 0
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct CellLook {
    fg: LocalHue,
    bg: LocalHue,
    style: LocalStyle,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LocalRun {
    pub text: String,
    pub fg: LocalHue,
    pub bg: LocalHue,
    pub style: LocalStyle,
}

impl LocalRun {
    fn same_look(&self, fg: LocalHue, bg: LocalHue, style: LocalStyle) -> bool {
        self.fg == fg && self.bg == bg && self.style == style
    }

    fn is_plain(&self) -> bool {
        self.fg == LocalHue::Text
            && self.bg == LocalHue::Ground
            && self.style == LocalStyle::default()
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LocalSnapshot {
    pub rows: Vec<Vec<LocalRun>>,
    pub cursor: LocalCursor,
    pub size: LocalSize,
    pub version: u64,
    pub bracketed_paste: bool,
}

impl LocalSnapshot {
    pub fn plain_lines(&self) -> Vec<String> {
        self.rows
            .iter()
            .map(|row| row.iter().map(|run| run.text.as_str()).collect::<String>())
            .collect()
    }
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
            parser: vt100::Parser::new(size.nonzero_rows(), size.nonzero_cols(), SCROLLBACK),
            size,
            version: 0,
        }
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
                .set_size(next.nonzero_rows(), next.nonzero_cols());
            self.size = next;
            self.version = self.version.saturating_add(1);
        }
    }

    pub fn clear(&mut self) {
        self.parser = vt100::Parser::new(
            self.size.nonzero_rows(),
            self.size.nonzero_cols(),
            SCROLLBACK,
        );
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
        let mut fg = LocalHue::of(cell.fgcolor(), LocalHue::Text);
        let mut bg = LocalHue::of(cell.bgcolor(), LocalHue::Ground);
        if cell.inverse() {
            std::mem::swap(&mut fg, &mut bg);
        }
        let style = LocalStyle::of(cell);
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
