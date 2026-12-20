use serde_json::Value;

use crate::section::Section;

const WORDS: [&str; 3] = ["Summary", "Differs from the ticket", "Not changed"];
const WAITS: &str = "Waiting on";

pub(crate) struct Merge<'a> {
    pub old: &'a [Value],
    pub new: &'a [Value],
}

impl Merge<'_> {
    fn said(&self, name: &str) -> Option<Vec<Value>> {
        let bounds = Section { name }.bounds(self.new)?;
        Some(self.new[bounds].to_vec()).filter(|content| !content.is_empty())
    }

    pub(crate) fn nodes(&self) -> Vec<Value> {
        let mut nodes = self.old.to_vec();
        for name in WORDS {
            if let Some(said) = self.said(name) {
                Section { name }.replace(&mut nodes, said);
            }
        }
        if let Some(said) = self.said(WAITS) {
            Section { name: WAITS }.add(&mut nodes, &said);
        }
        nodes
    }
}

#[cfg(test)]
#[path = "tests/merge.rs"]
mod tests;
