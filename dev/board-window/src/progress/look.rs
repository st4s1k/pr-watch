use crate::reader::holds::iso;
use jiff::{SignedDuration, Timestamp, Zoned};

pub struct Look {
    pub start: Timestamp,
    pub today: bool,
    pub from: Timestamp,
}

impl Look {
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

    pub fn said(&self, now: &Zoned) -> String {
        if self.today {
            "today".into()
        } else {
            format!("since {}", crate::reader::when::When::said(self.from, now))
        }
    }
}
