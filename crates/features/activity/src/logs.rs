use prw_answers::logs::{LogLine, LogWhich, LogsAnswer, LogsAsk};
use prw_core::config::Settings;
use std::fs;

use prw_core::log;
use prw_store::store::Db;
use prw_types::settings;
use prw_types::statedir::StateDir;
use serde_json::Value;

use prw_errors::Occurrence;

use crate::lines::LogFile;
use crate::Error;

const LIMIT: usize = 1000;
const MOST: usize = 5000;
const KINDS: [(&str, &str); 9] = [
    ("comment from", "comment"),
    ("approved", "approval"),
    ("merged", "merge"),
    ("closed", "closed"),
    ("a required check", "red-check"),
    ("new PR", "new"),
    ("new push", "push"),
    ("pushed ", "push"),
    ("check done", "check"),
];

pub struct Ask {
    pub name: String,
    pub after: Option<i64>,
    pub before: Option<i64>,
    pub limit: usize,
}

impl Ask {
    pub fn of_typed(ask: &LogsAsk) -> Ask {
        let (after, before) = match ask.which {
            LogWhich::Last => (None, None),
            LogWhich::After(n) => (Some(n), None),
            LogWhich::Before(n) => (None, Some(n)),
        };
        Ask {
            name: ask.name.key().to_string(),
            after,
            before,
            limit: LIMIT,
        }
    }

    pub fn of(query: &std::collections::HashMap<String, String>) -> Option<Ask> {
        let number = |key: &str| {
            query
                .get(key)
                .filter(|v| !v.is_empty())
                .map(|v| v.parse::<i64>())
        };
        let (after, before) = (
            number("after").transpose().ok()?,
            number("before").transpose().ok()?,
        );
        let limit = query
            .get("limit")
            .map_or(Some(LIMIT), |v| v.parse().ok())?
            .clamp(1, MOST);
        let name = query.get("name")?.clone();
        (["events", "errors"].contains(&name.as_str())
            && !(after.is_some() && before.is_some())
            && after.is_none_or(|a| a >= 0))
        .then_some(Ask {
            name,
            after,
            before,
            limit,
        })
    }

    pub fn answer_typed(
        &self,
        state_dir: &StateDir,
        conn: &Db,
        now: i64,
    ) -> Result<LogsAnswer, Error> {
        if self.name == "errors" {
            return self.errors(state_dir, conn);
        }
        let settings = Settings::of(state_dir);
        let repos = settings.watched();
        let path = state_dir.log(log::EVENTS);
        let bytes = fs::read(&path).unwrap_or_default();
        let size = Self::offset_of(bytes.len());
        let mut reset = false;
        let mut total = None;
        let mut older = false;
        let mut after = self.after;
        if after.is_some_and(|after| after > size) {
            after = None;
            reset = true;
        }
        let start = after.unwrap_or(0);
        let stop = self
            .before
            .map_or(size, |before| before.min(size))
            .max(start);
        let byte = |offset: i64| usize::try_from(offset).unwrap_or(usize::MAX);
        let data = &bytes[byte(start)..byte(stop)];
        let whole = &data[..data
            .iter()
            .rposition(|b| *b == b'\n')
            .map_or(0, |at| at + 1)];
        let mut found: Vec<(i64, String)> = Vec::new();
        let mut offset = start;
        for raw in whole.split_inclusive(|b| *b == b'\n') {
            let line = String::from_utf8_lossy(raw)
                .trim_end_matches('\n')
                .to_string();
            if LogFile::is_entry(&line) {
                found.push((offset, line));
            }
            offset += Self::offset_of(raw.len());
        }
        let mut end = start + Self::offset_of(whole.len());
        if after.is_none() {
            if found.len() <= self.limit {
                let past: Vec<String> = LogFile {
                    state_dir,
                    name: log::EVENTS,
                }
                .archived(settings.keep_logs_days(), now);
                let count = Self::offset_of(past.len());
                let archived = past
                    .into_iter()
                    .enumerate()
                    .map(|(at, line)| (Self::offset_of(at) - count, line));
                let before = self.before;
                let mut all: Vec<(i64, String)> = archived
                    .filter(|(n, _)| before.is_none_or(|b| *n < b))
                    .collect();
                all.extend(found);
                found = all;
            }
            if self.before.is_none() {
                total = Some(found.len());
            }
            if found.len() > self.limit {
                found = found.split_off(found.len() - self.limit);
                older = true;
            }
        } else if found.len() > self.limit {
            end = found[self.limit].0;
            found.truncate(self.limit);
        }
        let lines = found
            .iter()
            .map(|(n, line)| {
                let mut row = event(line, &repos);
                row.n = *n;
                row
            })
            .collect();
        Ok(LogsAnswer {
            name: "events".to_string(),
            file: "events.log".to_string(),
            path: path.display().to_string(),
            lines,
            end,
            older,
            total,
            reset,
        })
    }

    pub fn answer(&self, state_dir: &StateDir, conn: &Db, now: i64) -> Result<Value, Error> {
        Ok(serde_json::to_value(self.answer_typed(state_dir, conn, now)?).unwrap_or(Value::Null))
    }

    fn offset_of(bytes: usize) -> i64 {
        i64::try_from(bytes).unwrap_or(i64::MAX)
    }

    fn errors(&self, state_dir: &StateDir, conn: &Db) -> Result<LogsAnswer, Error> {
        let all = Occurrence::history(conn, self.after.unwrap_or(0), usize::MAX >> 16)?;
        let mut rows: Vec<_> = all
            .iter()
            .filter(|row| self.before.is_none_or(|before| row.n < before))
            .collect();
        let older = self.after.is_none() && rows.len() > self.limit;
        let total = rows.len();
        if self.after.is_none() && older {
            rows = rows.split_off(rows.len() - self.limit);
        } else {
            rows.truncate(self.limit);
        }
        let end = rows.last().map_or(self.after.unwrap_or(0), |row| row.n);
        Ok(LogsAnswer {
            name: "errors".to_string(),
            file: "pr-watch.db".to_string(),
            path: state_dir.db().display().to_string(),
            older,
            total: Some(total),
            end,
            lines: rows.iter().map(|row| row.log_line()).collect(),
            reset: false,
        })
    }
}

fn event(line: &str, repos: &[settings::Repo]) -> LogLine {
    let (at, text) = line.split_once(' ').unwrap_or((line, ""));
    let parsed = text.split_once(": ").and_then(|(key, rest)| {
        let (repo, number) = key.split_once(" #")?;
        Some((
            repo,
            prw_types::PrNumber::new(number.parse::<u64>().ok()?),
            rest,
        ))
    });
    let (repo, number, rest) = parsed.map_or((None, None, text), |(repo, number, rest)| {
        (Some(repo), Some(number), rest)
    });
    let url = repo.zip(number).and_then(|(name, number)| {
        let one = repos.iter().find(|one| one.name.as_str() == name)?;
        Some(one.pr_url(number))
    });
    let kind = KINDS
        .iter()
        .find(|(words, _)| rest.starts_with(words))
        .map_or("update", |(_, kind)| kind);
    LogLine {
        at: at.to_string(),
        repo: repo.map(String::from),
        number,
        url,
        kind: kind.to_string(),
        text: rest.to_string(),
        details: Vec::new(),
        ..LogLine::default()
    }
}

#[cfg(test)]
#[path = "tests/logs.rs"]
mod tests;
