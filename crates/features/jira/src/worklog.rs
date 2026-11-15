//! `prw jira worklog <KEY> <time> [--comment <text>] [--started <time>] [--dry-run]`: time logged on a ticket by hand,
//! for a correction. PR Watch logs a session's own time by itself (`prw_sessions::worked`). Both post through
//! `Jira::log_work`; this one fills the comment's mentions first, so it hands over the finished request
//! (`Jira::log_request`).

use prw_core::clock;
use prw_core::jira::{Worklog as Entry, Wrote};
use prw_core::wire::{usage, Failure, Reply};
use serde_json::Value;

use crate::create::unwrap;
use crate::mention::Mentions;
use crate::{failure, Word};

const UNIT: [(char, i64); 3] = [('h', 3600), ('m', 60), ('s', 1)];
const SHAPE: &str = "the time is written 90m, 1h 30m or a number of seconds";

/// Time logged by hand on one issue.
pub(crate) struct Worklog<'a> {
    pub key: &'a str,
    pub time: &'a str,
}

impl Worklog<'_> {
    /// The seconds `text` says: `90m`, `1h 30m`, `2h`, `45s`, or a plain number of seconds. At least one second.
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

    pub(crate) fn run(self, word: &Word) -> Reply {
        let (key, args) = (self.key, word.args());
        let seconds = Self::seconds_of(self.time)?;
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
        let mut request = work.body();
        let dry = |request: &Value| {
            format!(
                "POST /rest/api/3/issue/{key}/worklog\ntimeSpentSeconds: {seconds}\nstarted: {}\n{}\n",
                work.started(),
                serde_json::to_string_pretty(request).unwrap_or_default()
            )
        };
        if args.has("--dry-run") && !Mentions::asked(&request["comment"]) {
            return Ok(dry(&request));
        }
        let jira = word.open()?;
        if let Some(doc) = request.get_mut("comment") {
            Mentions::of(&jira).fill(doc)?;
        }
        if args.has("--dry-run") {
            return Ok(dry(&request));
        }
        Ok(match jira.log_request(key, &request).map_err(failure)? {
            Wrote::Posted(id) => format!("200 {id} {seconds}s on {key}\n"),
            Wrote::AlreadyThere(id) => format!("Already there {id} {seconds}s on {key}\n"),
        })
    }
}
