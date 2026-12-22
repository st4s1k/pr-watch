use std::sync::{Mutex, PoisonError};

#[derive(Default)]
pub(crate) struct HistoryTries {
    pub github: LastTry,
    pub jira: LastTry,
}

#[derive(Default)]
pub(crate) struct LastTry {
    round: Mutex<Option<i64>>,
}

impl LastTry {
    pub fn first_in(&self, round: i64) -> bool {
        let last = self
            .round
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .replace(round);
        last != Some(round)
    }
}

#[cfg(test)]
#[path = "tests/historytries.rs"]
mod tests;
