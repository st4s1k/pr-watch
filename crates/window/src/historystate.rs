use std::sync::mpsc::{Receiver, TryRecvError};

use crate::history::HistoryAnswer;
use crate::prw::Prw;

type Reading = Receiver<Result<HistoryAnswer, String>>;

#[derive(Default)]
pub struct HistoryState {
    pub answer: Option<HistoryAnswer>,
    pub failed: Option<String>,
    reading: Option<Reading>,
    again: Option<bool>,
}

impl HistoryState {
    pub fn read(&mut self, prw: &dyn Prw, open: bool) {
        if self.reading.is_some() {
            self.again = Some(self.again.unwrap_or(false) || open);
        } else if open && self.answer.is_none() {
            self.reading = Some(prw.history(false));
            self.again = Some(true);
        } else {
            self.reading = Some(prw.history(open));
        }
    }

    pub fn poll(&mut self, prw: &dyn Prw) {
        if let Some(receiver) = &self.reading {
            let result = match receiver.try_recv() {
                Ok(result) => Some(result),
                Err(TryRecvError::Empty) => None,
                Err(TryRecvError::Disconnected) => {
                    Some(Err("Reading History ended without an answer".into()))
                }
            };
            if let Some(result) = result {
                self.reading = None;
                match result {
                    Ok(answer) => {
                        self.failed = None;
                        self.answer = Some(answer);
                    }
                    Err(why) => self.failed = Some(why),
                }
            }
        }
        if self.reading.is_none() {
            if let Some(open) = self.again.take() {
                self.reading = Some(prw.history(open));
            }
        }
    }

    pub fn is_reading(&self) -> bool {
        self.reading.is_some()
    }
}
