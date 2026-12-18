use crate::history::HistoryAnswer;
use crate::prw::Prw;
use crate::reading::Reading;

#[derive(Default)]
pub struct HistoryState {
    reading: Reading<HistoryAnswer>,
    again: Option<bool>,
}

impl HistoryState {
    pub fn answer(&self) -> Option<&HistoryAnswer> {
        self.reading.answer()
    }

    pub fn failed(&self) -> Option<&str> {
        self.reading.failed()
    }

    pub fn set_answer(&mut self, answer: Option<HistoryAnswer>) {
        self.reading.set_answer(answer);
    }

    pub fn read(&mut self, prw: &dyn Prw, open: bool) {
        if self.reading.is_reading() {
            self.again = Some(self.again.unwrap_or(false) || open);
        } else if open && self.answer().is_none() {
            self.reading
                .replace_as("Reading History", prw.history(false));
            self.again = Some(true);
        } else {
            self.reading
                .replace_as("Reading History", prw.history(open));
        }
    }

    pub fn poll(&mut self, prw: &dyn Prw) {
        self.reading.poll_once();
        if !self.reading.is_reading() {
            if let Some(open) = self.again.take() {
                self.reading
                    .replace_as("Reading History", prw.history(open));
            }
        }
    }

    pub fn is_reading(&self) -> bool {
        self.reading.is_reading()
    }
}
