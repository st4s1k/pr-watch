// When "since the last look" begins, and from when Released is told: /progress's look, from its flags (options.rs) and the look
// kept in state/.progress-seen.
use crate::reader::holds::iso;
use jiff::{SignedDuration, Timestamp, Zoned};

/// When "since the last look" begins, and from when Released is told
pub struct Look {
    /// --all (12 h ago), --since, the look kept in state/.progress-seen, else 2 h ago
    pub start: Timestamp,
    /// Released is today's, from midnight: /progress with no --since and no --all (the window's read counts since the look)
    pub today: bool,
    pub from: Timestamp,
}

impl Look {
    /// The look for these flags at `now`; `seen`: the text of state/.progress-seen
    pub fn of(seen: Option<&str>, all: bool, since: Option<&str>, json: bool, now: &Zoned) -> Look {
        let ago = |hours: i64| now.timestamp() - SignedDuration::from_hours(hours);
        let start = if all {
            ago(12)
        } else {
            since
                .and_then(iso)
                .or_else(|| seen.and_then(iso))
                .unwrap_or_else(|| ago(2))
        };
        let today = !(json || since.is_some() || all);
        let from = if today {
            now.start_of_day().map_or(start, |d| d.timestamp())
        } else {
            start
        };
        Look { start, today, from }
    }

    /// What /progress says of where Released is told from: "today", "since 08:00", "since yesterday 22:00"
    pub fn said(&self, now: &Zoned) -> String {
        if self.today {
            "today".into()
        } else {
            format!("since {}", crate::reader::when::When::said(self.from, now))
        }
    }
}
