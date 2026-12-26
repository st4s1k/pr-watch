use std::num::NonZeroU16;

use serde_json::{json, Value};

const HISTORY: usize = 5000;

const HISTORY_BYTES: usize = 3 * 1024 * 1024;

pub struct TermScreen {
    parser: vt100::Parser<Gone>,
    resizes: usize,
}

#[derive(Default)]
struct Gone(usize);

impl vt100::Callbacks for Gone {
    fn on_scroll(&mut self, _: vt100::capture::RowContents<'_>, alternate_screen: bool) {
        if !alternate_screen {
            self.0 += 1;
        }
    }
}

fn nonzero(n: u16) -> NonZeroU16 {
    NonZeroU16::new(n).unwrap_or(NonZeroU16::MIN)
}

impl TermScreen {
    pub fn new(cols: u16, rows: u16) -> TermScreen {
        TermScreen {
            parser: vt100::Parser::new_with_callbacks(
                nonzero(rows),
                nonzero(cols),
                HISTORY,
                Gone::default(),
            ),
            resizes: 0,
        }
    }

    pub fn process(&mut self, bytes: &[u8]) {
        self.parser.process(bytes);
    }

    pub fn set_size(&mut self, cols: u16, rows: u16) {
        self.resizes += usize::from(self.size() != (cols.max(1), rows.max(1)));
        self.parser
            .screen_mut()
            .set_size(nonzero(rows), nonzero(cols));
    }

    pub fn size(&self) -> (u16, u16) {
        let (rows, cols) = self.parser.screen().size();
        (cols.get(), rows.get())
    }

    pub fn bracketed_paste(&self) -> bool {
        self.parser.screen().bracketed_paste()
    }

    pub fn replay(&self) -> String {
        self.parser.screen().state_formatted()
    }

    pub fn lines(&self) -> Vec<String> {
        let (cols, rows) = self.size();
        let mut lines: Vec<String> = self
            .parser
            .screen()
            .rows(0, cols)
            .map(|row| row.trim_end().to_string())
            .collect();
        debug_assert!(lines.len() <= usize::from(rows));
        while lines.last().is_some_and(String::is_empty) {
            lines.pop();
        }
        lines
    }

    pub fn answer(&mut self, since: Option<&str>) -> Value {
        let (cols, rows) = self.size();
        let lines = self.lines();
        let ansi = self.parser.screen().contents_formatted();
        let mut answer = json!({"cols": cols, "rows": rows, "lines": lines, "ansi": ansi});
        if let Some(since) = since {
            self.add_history(&mut answer, since);
        }
        answer
    }

    fn add_history(&mut self, answer: &mut Value, since: &str) {
        let kept = self.parser.screen().scrollback_len();
        let total = self.parser.callbacks().0 + kept;
        let added = since
            .split_once('.')
            .filter(|(resizes, _)| resizes.parse() == Ok(self.resizes))
            .and_then(|(_, had)| total.checked_sub(had.parse().ok()?));
        let (pages, whole) = Self::newest_that_fit(self.pages(added.unwrap_or(kept).min(kept)));
        answer["history"] = pages.into();
        answer["cursor"] = format!("{}.{total}", self.resizes).into();
        answer["adds"] = (added.is_some() && whole).into();
        answer["kept"] = kept.into();
    }

    fn pages(&mut self, newest: usize) -> Vec<Value> {
        let rows = usize::from(self.size().1);
        let mut offset = newest;
        let mut pages = Vec::new();
        while offset > 0 {
            self.parser.screen_mut().set_scrollback(offset);
            let take = rows.min(offset);
            pages.push(json!({"ansi": self.parser.screen().contents_formatted(), "rows": take}));
            offset -= take;
        }
        self.parser.screen_mut().set_scrollback(0);
        pages
    }

    fn newest_that_fit(mut pages: Vec<Value>) -> (Vec<Value>, bool) {
        let mut room = HISTORY_BYTES;
        let fitting = pages
            .iter()
            .rev()
            .take_while(|page| {
                let left = room.checked_sub(page.to_string().len());
                room = left.unwrap_or(0);
                left.is_some()
            })
            .count();
        let newest = pages.split_off(pages.len() - fitting);
        (newest, pages.is_empty())
    }
}

#[cfg(test)]
#[path = "tests/termscreen.rs"]
mod tests;
