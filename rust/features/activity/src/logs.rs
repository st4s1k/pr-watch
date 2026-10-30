//! GET /api/logs `?name=events|errors[&after=<end>|&before=<n>][&limit=1000]`: the logs the Logs sheet follows, one
//! entry a line, oldest first. An events entry's `n` is its byte offset in the file, so a follow reads only what came
//! after its last answer (`end`); the archived days come in front, counting back from -1. An errors entry's `n` is its
//! row in the history.
use std::fs;
use std::path::Path;

use prw_core::store::Connection;
use prw_core::{log, paths, settings};
use serde_json::{json, Value};

use crate::lines;

const LIMIT: usize = 1000;
const MOST: usize = 5000;
/// What an event says → its kind.
const KINDS: [(&str, &str); 5] = [
    ("comment from", "comment"),
    ("approved", "approval"),
    ("merged", "merge"),
    ("closed", "closed"),
    ("a required check", "red-check"),
];

pub struct Ask {
    pub name: String,
    pub after: Option<i64>,
    pub before: Option<i64>,
    pub limit: usize,
}

impl Ask {
    /// The ask of a query; None when it is not one.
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
}

/// One events line as a row.
fn event(line: &str, repos: &[settings::Repo]) -> Value {
    let (at, text) = line.split_once(' ').unwrap_or((line, ""));
    let parsed = text.split_once(": ").and_then(|(key, rest)| {
        let (repo, number) = key.split_once(" #")?;
        Some((repo, number.parse::<u64>().ok()?, rest))
    });
    let (repo, number, rest) = parsed.map_or((None, None, text), |(repo, number, rest)| {
        (Some(repo), Some(number), rest)
    });
    let url = repo.zip(number).and_then(|(name, number)| {
        let one = repos.iter().find(|one| one.name == name)?;
        Some(format!(
            "https://{}/{}/pull/{number}",
            one.host_or_default(),
            one.repo
        ))
    });
    let kind = KINDS
        .iter()
        .find(|(words, _)| rest.starts_with(words))
        .map_or("update", |(_, kind)| kind);
    json!({"at": at, "repo": repo, "number": number, "url": url, "kind": kind, "text": rest, "details": []})
}

pub fn answer(state_dir: &Path, conn: &Connection, ask: &Ask, now: i64) -> Result<Value, String> {
    if ask.name == "errors" {
        return errors(state_dir, conn, ask);
    }
    let repos = settings::watched(state_dir);
    let path = paths::log(state_dir, log::EVENTS);
    let bytes = fs::read(&path).unwrap_or_default();
    let size = bytes.len() as i64;
    let mut answer = json!({"name": "events", "file": "events.log", "path": path, "lines": [], "end": 0, "older": false});
    let mut after = ask.after;
    if after.is_some_and(|after| after > size) {
        after = None;
        answer["reset"] = json!(true);
    }
    let start = after.unwrap_or(0);
    let stop = ask
        .before
        .map_or(size, |before| before.min(size))
        .max(start);
    let data = &bytes[start as usize..stop as usize];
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
        if lines::is_entry(&line) {
            found.push((offset, line));
        }
        offset += raw.len() as i64;
    }
    answer["end"] = json!(start + whole.len() as i64);
    if after.is_none() {
        if found.len() <= ask.limit {
            let past: Vec<String> = lines::archived(
                state_dir,
                log::EVENTS,
                settings::keep_logs_days(state_dir),
                now,
            );
            let count = past.len() as i64;
            let archived = past
                .into_iter()
                .enumerate()
                .map(|(at, line)| (at as i64 - count, line));
            let before = ask.before;
            let mut all: Vec<(i64, String)> = archived
                .filter(|(n, _)| before.is_none_or(|b| *n < b))
                .collect();
            all.extend(found);
            found = all;
        }
        if ask.before.is_none() {
            answer["total"] = json!(found.len());
        }
        if found.len() > ask.limit {
            found = found.split_off(found.len() - ask.limit);
            answer["older"] = json!(true);
        }
    } else if found.len() > ask.limit {
        answer["end"] = json!(found[ask.limit].0);
        found.truncate(ask.limit);
    }
    answer["lines"] = found
        .iter()
        .map(|(n, line)| {
            let mut row = event(line, &repos);
            row["n"] = json!(n);
            row
        })
        .collect();
    Ok(answer)
}

fn errors(state_dir: &Path, conn: &Connection, ask: &Ask) -> Result<Value, String> {
    let all = prw_errors::history(conn, ask.after.unwrap_or(0), usize::MAX >> 16)?;
    let mut rows: Vec<_> = all
        .iter()
        .filter(|row| ask.before.is_none_or(|before| row.n < before))
        .collect();
    let older = ask.after.is_none() && rows.len() > ask.limit;
    let total = rows.len();
    if ask.after.is_none() && older {
        rows = rows.split_off(rows.len() - ask.limit);
    } else {
        rows.truncate(ask.limit);
    }
    let end = rows.last().map_or(ask.after.unwrap_or(0), |row| row.n);
    Ok(json!({
        "name": "errors", "file": "pr-watch.db", "path": paths::db(state_dir), "older": older, "total": total,
        "end": end, "lines": rows.iter().map(|row| prw_errors::json::occurrence(row)).collect::<Vec<_>>(),
    }))
}

/// The file of log `name` for "Show the file", None for a name that is not a log of the sheet.
pub fn file_of(state_dir: &Path, name: &str) -> Option<std::path::PathBuf> {
    match name {
        "events" | "actions" => Some(paths::log(state_dir, name)),
        "errors" => Some(paths::db(state_dir)),
        _ => None,
    }
}
