use prw_types::clock;
use serde::{Deserialize, Serialize};

pub const LATE_AFTER: i64 = 10 * 60;
pub const HINT: &str =
    "To build it yourself, turn Build by itself off: its row shows Build it again.";
const TRIED_BEFORE: &str = "its last start failed";

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct BuildWait {
    pub since: i64,
    pub why: String,
    pub reported: Option<String>,
}

pub struct Seen {
    pub written: Option<i64>,
    pub refused: Option<String>,
    pub now: i64,
}

#[derive(Debug, PartialEq, Eq)]
pub struct RowWords {
    pub text: String,
    pub amber: Option<String>,
}

impl BuildWait {
    pub fn after(kept: Option<BuildWait>, seen: Seen) -> BuildWait {
        let mut wait = kept
            .filter(|kept| seen.written.is_none_or(|written| written <= kept.since))
            .unwrap_or_else(|| BuildWait {
                since: seen.now,
                why: TRIED_BEFORE.into(),
                reported: None,
            });
        if let Some(why) = seen.refused {
            wait.why = why;
        }
        wait
    }

    fn is_late(waited: i64) -> bool {
        waited > LATE_AFTER
    }

    pub fn report_due(&self, waited: i64) -> bool {
        Self::is_late(waited) && self.reported.as_ref() != Some(&self.why)
    }

    pub fn report_what(&self, key: &str, waited: i64) -> String {
        format!(
            "{key}: Build by itself waits {}, longer than usual: {}",
            clock::span(waited),
            self.why
        )
    }

    pub fn row(&self, waited: i64) -> RowWords {
        if Self::is_late(waited) {
            RowWords {
                text: "Builds by itself".into(),
                amber: Some(format!(
                    "waiting {}, longer than usual",
                    clock::span(waited)
                )),
            }
        } else {
            RowWords::since(self.since)
        }
    }
}

impl RowWords {
    pub fn since(since: i64) -> RowWords {
        RowWords {
            text: format!(
                "Builds by itself · waiting since {}",
                clock::local_time(since)
            ),
            amber: None,
        }
    }

    pub fn unread() -> RowWords {
        RowWords {
            text: "Builds by itself · its wait cannot be read".into(),
            amber: None,
        }
    }
}

#[cfg(test)]
#[path = "tests/buildwait.rs"]
mod tests;
