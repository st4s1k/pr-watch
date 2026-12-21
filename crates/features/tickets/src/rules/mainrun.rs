use prw_types::clock;
use serde_json::Value;

const SETTLE: i64 = 60;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MainRun {
    SameGreen,
    LaterGreen,
    SameWaits,
    NoFact,
}

impl MainRun {
    pub fn of(note: Option<&Value>, merge: &str, merged_at: &str) -> MainRun {
        let Some(note) = note else {
            return MainRun::NoFact;
        };
        let commit = note["commit"].as_str().unwrap_or_default();
        let same = !merge.is_empty() && commit == merge;
        let read_at = note["readAt"].as_str().and_then(clock::parse);
        let settled = read_at
            .zip(clock::parse(merged_at))
            .is_some_and(|(read, merged)| read >= merged + SETTLE);
        let state = note["state"].as_str().unwrap_or_default();
        if state == "green" && same {
            MainRun::SameGreen
        } else if state == "green" && settled {
            MainRun::LaterGreen
        } else if (state == "running" || state == "red") && same {
            MainRun::SameWaits
        } else {
            MainRun::NoFact
        }
    }
}

#[cfg(test)]
#[path = "tests/mainrun.rs"]
mod tests;
