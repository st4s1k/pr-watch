//! What screen 1 remembers of its presses: the rows whose installer or sign-in runs now, and the last problem of each
//! row. The 2 s redraw reads them, so a failure stays on screen until the row is pressed again or turns green.
use std::collections::BTreeMap;

use serde_json::{json, Value};

#[derive(Default)]
pub(crate) struct Pressed {
    busy: BTreeMap<String, usize>,
    problems: BTreeMap<String, String>,
}

impl Pressed {
    /// A press of `key`'s button: its old problem goes, the row is busy (a count: two presses at once keep it busy until both end).
    pub(crate) fn began(&mut self, key: &str) {
        self.problems.remove(key);
        *self.busy.entry(key.into()).or_default() += 1;
    }

    /// The press ended: the row is not busy; a problem stays.
    pub(crate) fn ended(&mut self, key: &str, problem: Option<String>) {
        if let Some(count) = self.busy.get_mut(key) {
            *count -= 1;
            if *count == 0 {
                self.busy.remove(key);
            }
        }
        if let Some(text) = problem {
            self.problems.insert(key.into(), text);
        }
    }

    /// What the page reads, for the rows still listed in `keys`: a row that is gone (green) drops its problem.
    pub(crate) fn shown(&mut self, keys: &[&str]) -> Value {
        self.problems
            .retain(|key, _| keys.iter().any(|one| one == key));
        json!({"busy": self.busy.keys().collect::<Vec<_>>(), "problems": self.problems})
    }
}

#[cfg(test)]
#[path = "tests/pressed.rs"]
mod tests;
