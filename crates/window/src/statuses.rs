use crate::prw::Prw;
use crate::toolfeed::{Feed, Presses};
pub use prw_answers::tickets::StatusesAnswer;
use std::sync::Arc;

#[derive(Default)]
pub struct StatusesState {
    pub feed: Feed<StatusesAnswer>,
    presses: Presses<StatusesAnswer>,
}

impl StatusesState {
    pub fn ensure(&mut self, prw: &dyn Prw) {
        self.feed.ensure(|| prw.statuses());
    }

    pub fn again(&mut self, prw: &dyn Prw) {
        self.presses.send("again", || prw.statuses_again());
    }

    pub fn is_reading(&self) -> bool {
        self.presses.is_flying("again")
    }

    pub fn poll(&mut self, prw: &dyn Prw) -> bool {
        self.feed.poll(|| prw.statuses());
        let mut read = false;
        for (_, result) in self.presses.poll_with(|_| String::new()) {
            match result {
                Ok(answer) => {
                    self.feed.answer = Some(Arc::new(answer));
                    self.feed.failed = None;
                    read = true;
                }
                Err(why) => self.feed.failed = Some(why),
            }
        }
        read
    }
}
