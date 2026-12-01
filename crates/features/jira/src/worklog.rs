use prw_core::clock;
use prw_core::jira::{Worklog as Entry, Wrote};
use prw_core::wire::{usage, Failure, Reply};
use serde_json::Value;

use crate::create::unwrap;
use crate::mention::Mentions;
use crate::{failure, JiraTracker, Tracker, Word};

const UNIT: [(char, i64); 3] = [('h', 3600), ('m', 60), ('s', 1)];
const SHAPE: &str = "the time is written 90m, 1h 30m or a number of seconds";

pub(crate) struct Worklog<'a> {
    tracker: &'a dyn Tracker,
    key: &'a str,
    seconds: i64,
}

impl Worklog<'_> {
    fn seconds_of(text: &str) -> Result<i64, Failure> {
        let wrong = || usage(format!("{text:?} is not a time: {SHAPE}"));
        let words: Vec<&str> = text.split_whitespace().collect();
        let parts: Vec<i64> = match words.as_slice() {
            [] => return Err(wrong()),
            [only] if only.bytes().all(|b| b.is_ascii_digit()) => {
                vec![only.parse().map_err(|_| wrong())?]
            }
            _ => words
                .iter()
                .map(|word| {
                    let (number, per) = UNIT
                        .iter()
                        .find_map(|(name, per)| {
                            word.strip_suffix(*name).map(|number| (number, per))
                        })
                        .ok_or_else(wrong)?;
                    Ok(number.parse::<i64>().map_err(|_| wrong())? * per)
                })
                .collect::<Result<_, Failure>>()?,
        };
        let total: i64 = parts.iter().sum();
        if total < 1 {
            return Err(wrong());
        }
        Ok(total)
    }

    pub(crate) fn run(word: &Word, key: &str, time: &str) -> Reply {
        let args = word.args();
        let seconds = Self::seconds_of(time)?;
        let now = clock::now();
        let began = match args.flag("--started") {
            Some(at) => clock::parse(at).ok_or_else(|| {
                usage(format!(
                    "{at:?} is not a time: write it 2026-11-04T09:00:00Z"
                ))
            })?,
            None => now - seconds,
        };
        let comment = unwrap(args.flag("--comment").unwrap_or_default());
        let work = Entry {
            seconds,
            began,
            comment: &comment,
        };
        let request = work.body();
        let dry_run = args.has("--dry-run");
        if dry_run && !Mentions::asked(&request["comment"]) {
            return Ok(Self::preview(key, &work, &request));
        }
        let jira = word.open()?;
        Worklog {
            tracker: &JiraTracker::of(&jira),
            key,
            seconds,
        }
        .send(request, dry_run.then_some(&work))
    }

    fn preview(key: &str, work: &Entry, request: &Value) -> String {
        format!(
            "POST /rest/api/3/issue/{key}/worklog\ntimeSpentSeconds: {}\nstarted: {}\n{}\n",
            work.seconds,
            work.started(),
            serde_json::to_string_pretty(request).unwrap_or_default()
        )
    }

    fn send(&self, mut request: Value, dry_run: Option<&Entry>) -> Reply {
        let (key, seconds) = (self.key, self.seconds);
        if let Some(doc) = request.get_mut("comment") {
            Mentions::of(self.tracker).fill(doc)?;
        }
        if let Some(work) = dry_run {
            return Ok(Self::preview(key, work, &request));
        }
        Ok(
            match self.tracker.work_log(key, &request).map_err(failure)? {
                Wrote::Posted(id) => format!("200 {id} {seconds}s on {key}\n"),
                Wrote::AlreadyThere(id) => format!("Already there {id} {seconds}s on {key}\n"),
            },
        )
    }
}

#[cfg(test)]
#[path = "tests/worklog.rs"]
mod tests;
