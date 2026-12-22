use serde::{Deserialize, Serialize};

use super::ticketrun::FinishOutcome;

const MOST_FAILED_TRIES: u32 = 3;

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct KeptOwed {
    pub what: String,
    pub ticket: String,
    pub since: i64,
    pub resumed: bool,
    pub late: bool,
    pub tries: u32,
}

impl KeptOwed {
    #[must_use]
    pub fn after_try(self, said: Option<&FinishOutcome>, now: i64) -> Self {
        let failed = said.is_some_and(|outcome| !outcome.told());
        let tries = self.tries + u32::from(failed);
        if failed && tries < MOST_FAILED_TRIES {
            return Self { tries, ..self };
        }
        Self {
            since: now,
            resumed: true,
            tries,
            ..self
        }
    }
}

#[cfg(test)]
#[path = "tests/keptowed.rs"]
mod tests;
