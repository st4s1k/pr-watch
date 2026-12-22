use prw_answers::merged::MergedSource;
use prw_answers::slices::TimelineEntry;
use serde_json::{json, Value};

use crate::mergedjson::MergedJson;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct PageState {
    pub rest: Value,
    pub merged: MergedSource,
    pub timeline: Vec<TimelineEntry>,
}

impl PageState {
    pub fn json(&self) -> Value {
        let mut whole = self.rest.clone();
        whole["merged"] = MergedJson(&self.merged).json();
        whole["timeline"] = serde_json::to_value(&self.timeline).unwrap_or_else(|_| json!([]));
        whole
    }
}

#[cfg(test)]
#[path = "tests/pagestate.rs"]
mod tests;
