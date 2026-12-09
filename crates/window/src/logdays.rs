use crate::logs::{LogFilter, LogLine, LogName};
use prw_types::clock;

struct Key {
    picked: LogName,
    version: u64,
    filter: LogFilter,
    today: i64,
}

impl Key {
    fn fits(&self, picked: LogName, version: u64, filter: &LogFilter, now: i64) -> bool {
        self.picked == picked
            && self.version == version
            && self.filter == *filter
            && self.today == Self::today(now)
    }

    fn today(now: i64) -> i64 {
        (now + clock::local_offset(now)).div_euclid(clock::DAY)
    }
}

pub struct Day {
    number: Option<i64>,
    pub name: String,
    lines: Vec<usize>,
}

impl Day {
    pub fn lines<'a>(&'a self, all: &'a [LogLine]) -> impl Iterator<Item = &'a LogLine> {
        self.lines.iter().map(move |&at| &all[at])
    }

    pub fn count(&self) -> usize {
        self.lines.len()
    }

    pub fn line<'a>(&self, all: &'a [LogLine], at: usize) -> &'a LogLine {
        &all[self.lines[at]]
    }
}

#[derive(Default)]
pub struct LogDays {
    key: Option<Key>,
    days: Vec<Day>,
}

impl LogDays {
    pub fn of(
        picked: LogName,
        version: u64,
        lines: &[LogLine],
        filter: &LogFilter,
        now: i64,
    ) -> Self {
        let mut days: Vec<Day> = Vec::new();
        let shown = lines
            .iter()
            .enumerate()
            .rev()
            .filter(|(_, line)| filter.shows(picked, line));
        for (at, line) in shown {
            let secs = clock::parse(&line.at);
            let day = secs.map(|secs| (secs + clock::local_offset(secs)).div_euclid(clock::DAY));
            match days.last_mut() {
                Some(last) if last.number == day => last.lines.push(at),
                _ => {
                    let name = secs.map_or_else(
                        || "Unknown day".to_string(),
                        |secs| clock::day_name(secs, now),
                    );
                    days.push(Day {
                        number: day,
                        name,
                        lines: vec![at],
                    });
                }
            }
        }
        LogDays {
            key: Some(Key {
                picked,
                version,
                filter: filter.clone(),
                today: Key::today(now),
            }),
            days,
        }
    }

    pub fn fits(&self, picked: LogName, version: u64, filter: &LogFilter, now: i64) -> bool {
        self.key
            .as_ref()
            .is_some_and(|key| key.fits(picked, version, filter, now))
    }

    pub fn days(&self) -> &[Day] {
        &self.days
    }
}
