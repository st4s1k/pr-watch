use std::io::{self, Read};

use prw_core::session::ScreenLines;

use super::termscreen::TermScreen;

pub struct TermScreenReader<R> {
    reader: R,
    screen: TermScreen,
}

impl<R> TermScreenReader<R> {
    pub fn new(reader: R, cols: u16, rows: u16) -> Self {
        Self {
            reader,
            screen: TermScreen::new(cols, rows),
        }
    }
}

impl<R: Read + Send> ScreenLines for TermScreenReader<R> {
    fn next_lines(&mut self) -> io::Result<Option<Vec<String>>> {
        let mut buf = [0u8; 4096];
        let n = self.reader.read(&mut buf)?;
        if n == 0 {
            return Ok(None);
        }
        self.screen.process(&buf[..n]);
        Ok(Some(self.screen.lines()))
    }
}
