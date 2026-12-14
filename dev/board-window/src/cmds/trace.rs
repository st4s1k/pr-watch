use super::tracetally::{Tally, TraceDay};
use crate::cmds::devhome::DevHome;
use crate::error::IoAt;
use crate::queue::text::slug_of;
use crate::Error;
use jiff::tz::TimeZone;
use jiff::Timestamp;
use num_traits::ToPrimitive;
use prw_core::trace::Line;
use prw_types::clock;
use std::cmp::Reverse;
use std::collections::HashSet;
use std::fs;
use std::path::Path;
use std::process::Command;

pub const USAGE: &str =
    "usage: prw-dev run trace <item|session|sums|slow|tokens> [words] [--day YYYY-MM-DD]";
const SLOWEST: usize = 10;
const IN_THE_ROW: [&str; 5] = ["result", "verdict", "stage", "for", "hook"];

pub struct TraceViews<'a> {
    pub lines: &'a [Line],
    pub zone: TimeZone,
}

impl<'a> TraceViews<'a> {
    fn duration(ms: u64) -> String {
        let seconds = ms.to_f64().unwrap_or_default() / 1000.0;
        if seconds < 60.0 {
            format!("{seconds:.1} s")
        } else {
            format!("{:.0} min", seconds / 60.0)
        }
    }

    fn row(&self, line: &Line, left_out: &str) -> String {
        let at = clock::parse_ms(&line.at)
            .and_then(|ms| Timestamp::from_millisecond(ms).ok())
            .map_or(String::new(), |at| {
                at.to_zoned(self.zone.clone())
                    .strftime("%H:%M:%S")
                    .to_string()
            });
        let result = ["result", "verdict"]
            .iter()
            .map(|key| TraceDay::text_of(line, key))
            .find(|word| !word.is_empty())
            .unwrap_or("-");
        let mut keys: Vec<&String> = line
            .fields
            .keys()
            .filter(|key| !IN_THE_ROW.contains(&key.as_str()) && *key != left_out)
            .collect();
        keys.sort();
        let mut cells = vec![
            at,
            TraceDay::step_of(line),
            Self::duration(line.ms),
            result.to_string(),
        ];
        cells.extend(keys.iter().map(|key| {
            let value = &line.fields[*key];
            match value.as_str() {
                Some(word) => format!("{key} {word}"),
                None => format!("{key} {value}"),
            }
        }));
        cells.join(" · ")
    }

    fn with_theirs(&self, own: &dyn Fn(&Line) -> bool) -> Vec<&'a Line> {
        let mut sessions = HashSet::new();
        let mut sids = HashSet::new();
        for line in self.lines.iter().filter(|line| own(line)) {
            sessions.insert(TraceDay::text_of(line, "session"));
            sids.insert(TraceDay::text_of(line, "sid"));
        }
        sessions.remove("");
        sids.remove("");
        for line in self.lines.iter().filter(|line| line.name == "stream") {
            let session = TraceDay::text_of(line, "session");
            let sid = TraceDay::text_of(line, "sid");
            if sessions.contains(session) || sids.contains(sid) {
                sessions.insert(session);
                if !sid.is_empty() {
                    sids.insert(sid);
                }
            }
        }
        let mut found: Vec<&Line> = self
            .lines
            .iter()
            .filter(|line| {
                own(line)
                    || matches!(line.name.as_str(), "session" | "stream")
                        && sessions.contains(TraceDay::text_of(line, "session"))
                    || line.name == "hook" && sids.contains(TraceDay::text_of(line, "sid"))
            })
            .collect();
        found.sort_by(|a, b| a.at.cmp(&b.at));
        found
    }

    pub fn item(&self, words: &str) -> Vec<String> {
        let own = |line: &Line| {
            let item = TraceDay::text_of(line, "item");
            !item.is_empty() && (item.starts_with(words) || slug_of(item) == words)
        };
        self.with_theirs(&own)
            .into_iter()
            .map(|line| self.row(line, "item"))
            .collect()
    }

    pub fn session(&self, word: &str) -> Vec<String> {
        let own = |line: &Line| {
            TraceDay::text_of(line, "session") == word || TraceDay::text_of(line, "sid") == word
        };
        self.with_theirs(&own)
            .into_iter()
            .map(|line| self.row(line, ""))
            .collect()
    }

    pub fn sums(&self) -> Vec<String> {
        let mut sums = TraceDay(self.lines).by_lane_and_step();
        sums.sort_by_key(|(_, tally)| Reverse(tally.ms));
        sums.iter()
            .map(|((lane, step), tally)| {
                let Tally {
                    count, ms, fails, ..
                } = tally;
                let minutes = ms.to_f64().unwrap_or_default() / 60_000.0;
                format!("{lane} · {step} · {count} · {minutes:.1} min · {fails} failed")
            })
            .collect()
    }

    pub fn slow(&self, most: usize) -> Vec<String> {
        let mut spans: Vec<&Line> = self
            .lines
            .iter()
            .filter(|line| line.name != "stream")
            .collect();
        spans.sort_by_key(|line| Reverse(line.ms));
        spans
            .into_iter()
            .take(most)
            .map(|line| self.row(line, ""))
            .collect()
    }

    pub fn tokens(&self) -> Vec<String> {
        let mut kinds = TraceDay(self.lines).by_kind();
        kinds.sort_by_key(|(_, tally)| Reverse(tally.tokens));
        kinds
            .iter()
            .map(|(kind, tally)| {
                let Tally {
                    count, tokens, usd, ..
                } = tally;
                let millions = tokens.to_f64().unwrap_or_default() / 1e6;
                format!("{kind} · {count} · {millions:.2} M · ${usd:.2}")
            })
            .collect()
    }

    fn read(tools: &Path, day: Option<&str>) -> Result<Vec<Line>, Error> {
        let state = DevHome::of(tools).join("state");
        let text = match day {
            None => fs::read_to_string(state.join("trace.log")).unwrap_or_default(),
            Some(day) => Self::archived(&state.join("archive"), day)?,
        };
        Ok(text.lines().filter_map(Line::parse).collect())
    }

    pub(crate) fn archived(archive: &Path, day: &str) -> Result<String, Error> {
        let plain = archive.join(format!("trace-{day}.log"));
        let zipped = archive.join(format!("trace-{day}.log.gz"));
        if !plain.is_file() && !zipped.is_file() {
            return Err(Error::Failed(format!("no trace of {day} is kept")));
        }
        let mut text = String::new();
        if zipped.is_file() {
            let out = Command::new("/usr/bin/gzip")
                .arg("-dc")
                .arg(&zipped)
                .output()
                .at("gzip")?;
            text = String::from_utf8_lossy(&out.stdout).into_owned();
        }
        text.push_str(&fs::read_to_string(plain).unwrap_or_default());
        Ok(text)
    }

    pub fn run(tools: &Path, args: &[String]) -> Result<String, Error> {
        let usage = || Error::Usage(USAGE.into());
        let mut words: Vec<&str> = args.iter().map(String::as_str).collect();
        let mut day = None;
        if let Some(at) = words.iter().position(|word| *word == "--day") {
            day = Some(*words.get(at + 1).ok_or_else(usage)?);
            words.drain(at..at + 2);
        }
        let (view, rest) = words.split_first().ok_or_else(usage)?;
        let rest = rest.join(" ");
        let lines = TraceViews::read(tools, day)?;
        let views = TraceViews {
            lines: &lines,
            zone: TimeZone::system(),
        };
        let rows = match (*view, rest.as_str()) {
            ("sums", "") => views.sums(),
            ("tokens", "") => views.tokens(),
            ("slow", "") => views.slow(SLOWEST),
            ("slow", most) => views.slow(most.parse().map_err(|_| usage())?),
            ("item", words) if !words.is_empty() => views.item(words),
            ("session", word) if !word.is_empty() => views.session(word),
            _ => return Err(usage()),
        };
        Ok(if rows.is_empty() {
            "no spans".to_string()
        } else {
            rows.join("\n")
        })
    }
}
