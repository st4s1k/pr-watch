// A stage or session stuck, as the watchdog's look finds it (look.rs).
use jiff::Timestamp;

/// A stage or session stuck: since when, what it usually takes, the commit its ship ships, what tells this one from the next
/// (the ship's process, a health check's, the time of its line: never a time from ps, a second off at each look) and, for a
/// Claude session, its newest step
#[derive(Clone, Debug, PartialEq)]
pub struct Stuck {
    pub stage: &'static str,
    pub since: Timestamp,
    pub usual: f64,
    pub sha: String,
    pub id: String,
    pub step: Option<Timestamp>,
}

impl Stuck {
    /// One that runs since a line's time; a session's with its newest step
    pub(crate) fn from_line(
        stage: &'static str,
        since: Timestamp,
        usual: f64,
        step: Option<Timestamp>,
    ) -> Stuck {
        Stuck {
            stage,
            since,
            usual,
            sha: String::new(),
            id: since.as_millisecond().to_string(),
            step,
        }
    }
}
