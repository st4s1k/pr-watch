use crate::myprs::null_default;
use crate::prw::Prw;
use crate::toolfeed::{Feed, Presses};
use serde::Deserialize;

#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct StatusesAnswer {
    #[serde(deserialize_with = "null_default")]
    pub line: String,
    #[serde(deserialize_with = "null_default")]
    pub error: String,
}

#[derive(Default)]
pub struct StatusesState {
    pub feed: Feed<StatusesAnswer>,
    presses: Presses,
}

const KEPT: &str = "/api/tickets/jiramoves";
const AGAIN: &str = "/api/tickets/jiramoves/read";

impl StatusesState {
    pub fn ensure(&mut self, prw: &dyn Prw) {
        self.feed.ensure(|| prw.tool_read(KEPT.into()));
    }

    pub fn again(&mut self, prw: &dyn Prw) {
        self.presses.send("again", || {
            prw.tool_post(AGAIN.into(), serde_json::json!({}))
        });
    }

    pub fn is_reading(&self) -> bool {
        self.presses.is_flying("again")
    }

    pub fn poll(&mut self, prw: &dyn Prw) -> bool {
        self.feed.poll(|| prw.tool_read(KEPT.into()));
        let mut read = false;
        for (_, told) in self.presses.poll() {
            read |= self.feed.take(&told);
        }
        read
    }
}
