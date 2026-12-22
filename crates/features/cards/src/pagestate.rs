use prw_answers::merged::MergedSource;
use serde_json::Value;

use crate::mergedjson::MergedJson;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct PageState {
    pub rest: Value,
    pub merged: MergedSource,
}

impl PageState {
    pub fn json(&self) -> Value {
        let mut whole = self.rest.clone();
        whole["merged"] = MergedJson(&self.merged).json();
        whole
    }
}

#[cfg(test)]
#[path = "tests/pagestate.rs"]
mod tests;
