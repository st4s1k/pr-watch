// Settings › Tickets › Jira moves: the line under the status lists ("Statuses read from Jira, project ABC, at 09:00.") and Read
// again, which asks Jira now. `prw` keeps the statuses and words the line; the lists they fill are the fields' own, so a read that
// came asks for the fields again.
use crate::myprs::null_default;
use crate::prw::Prw;
use crate::toolfeed::{Feed, Presses};
use serde::Deserialize;

/// What `GET /api/tickets/jiramoves` says of the statuses read: the line, and in red why the last read failed.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct StatusesAnswer {
    #[serde(deserialize_with = "null_default")]
    pub line: String,
    #[serde(deserialize_with = "null_default")]
    pub error: String,
}

/// The statuses line and its read.
#[derive(Default)]
pub struct StatusesState {
    pub feed: Feed<StatusesAnswer>,
    presses: Presses,
}

const KEPT: &str = "/api/tickets/jiramoves";
const AGAIN: &str = "/api/tickets/jiramoves/read";

impl StatusesState {
    /// Reads the kept statuses when the line first shows.
    pub fn ensure(&mut self, prw: &dyn Prw) {
        self.feed.ensure(|| prw.tool_read(KEPT.into()));
    }

    /// Read again: asks Jira now.
    pub fn again(&mut self, prw: &dyn Prw) {
        self.presses.send("again", || {
            prw.tool_post(AGAIN.into(), serde_json::json!({}))
        });
    }

    pub fn is_reading(&self) -> bool {
        self.presses.is_flying("again")
    }

    pub fn is_busy(&self) -> bool {
        self.feed.is_busy() || self.presses.is_busy()
    }

    /// Takes the answers that came; whether Jira was read now, so the lists of statuses are to be read again.
    pub fn poll(&mut self, prw: &dyn Prw) -> bool {
        self.feed.poll(|| prw.tool_read(KEPT.into()));
        let mut read = false;
        for (_, told) in self.presses.poll() {
            read |= self.feed.take(&told);
        }
        read
    }
}
