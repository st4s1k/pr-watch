#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NextStep {
    Move,
    WakeWatch,
    KeepOnly,
}

#[derive(Debug, PartialEq, Eq)]
pub struct WatchResult {
    pub suffix: String,
    pub looking: bool,
}

pub struct RereadPlan;

impl RereadPlan {
    pub fn waiting_words() -> &'static str {
        "Jira reopened it: it waits for Start or its chat"
    }

    pub fn next_step(waiting: bool, has_event: bool, has_sessions: bool) -> NextStep {
        if has_event {
            NextStep::Move
        } else if !waiting && !has_sessions {
            NextStep::WakeWatch
        } else {
            NextStep::KeepOnly
        }
    }

    pub fn line(key: &str, words: &str) -> String {
        format!("{key}: read again at its limit: {words}")
    }

    pub fn move_why(words: &str) -> String {
        format!("read again at its limit: {words}")
    }

    pub fn watch_started() -> WatchResult {
        WatchResult {
            suffix: ", the watch looks at it".into(),
            looking: true,
        }
    }

    pub fn watch_park_why(limit_words: &str) -> String {
        format!("the watch looked at it {limit_words}")
    }

    pub fn watch_parked(why: &str, park_err: Option<&str>) -> WatchResult {
        let suffix = match park_err {
            None => format!(", Your call: {why}"),
            Some(err) => format!(", not sent to Your call: {err}"),
        };
        WatchResult {
            suffix,
            looking: false,
        }
    }

    pub fn watch_failed(why: &str) -> WatchResult {
        WatchResult {
            suffix: format!(", the watch did not start: {why}"),
            looking: true,
        }
    }
}

#[cfg(test)]
#[path = "tests/reread.rs"]
mod tests;
