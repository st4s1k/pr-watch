const XTERM_LEVELS: [u8; 6] = [0, 95, 135, 175, 215, 255];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TermSize {
    pub cols: u16,
    pub rows: u16,
}

impl TermSize {
    pub fn new(cols: u16, rows: u16) -> Self {
        Self {
            cols: cols.max(1),
            rows: rows.max(1),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TermCursor {
    pub row: usize,
    pub col: u16,
    pub visible: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TermHue {
    Text,
    Ground,
    Ansi(u8),
    Rgb { r: u8, g: u8, b: u8 },
}

impl TermHue {
    pub fn xterm(n: u8) -> Self {
        if n < 16 {
            return Self::Ansi(n);
        }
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
pub struct TermStyle(u8);

impl TermStyle {
    pub const BOLD: u8 = 1;
    pub const DIM: u8 = 2;
    pub const ITALIC: u8 = 4;
    pub const UNDER: u8 = 8;

    pub const fn from_bits(bits: u8) -> Self {
        Self(bits & (Self::BOLD | Self::DIM | Self::ITALIC | Self::UNDER))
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

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TermRun {
    pub text: String,
    pub fg: TermHue,
    pub bg: TermHue,
    pub style: TermStyle,
}

impl TermRun {
    pub fn plain(text: String) -> Self {
        Self {
            text,
            fg: TermHue::Text,
            bg: TermHue::Ground,
            style: TermStyle::default(),
        }
    }

    pub fn same_look(&self, fg: TermHue, bg: TermHue, style: TermStyle) -> bool {
        self.fg == fg && self.bg == bg && self.style == style
    }

    pub fn is_plain(&self) -> bool {
        self.fg == TermHue::Text && self.bg == TermHue::Ground && self.style == TermStyle::default()
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TermSnapshot {
    pub rows: Vec<Vec<TermRun>>,
    pub cursor: TermCursor,
    pub size: TermSize,
    pub version: u64,
    pub bracketed_paste: bool,
}

impl TermSnapshot {
    pub fn plain_lines(&self) -> Vec<String> {
        self.rows
            .iter()
            .map(|row| row.iter().map(|run| run.text.as_str()).collect::<String>())
            .collect()
    }
}
