//! `prw jira worklog <KEY> <time> [--comment <text>] [--started <time>] [--dry-run]`: time logged on a ticket by hand,
//! for a correction. PR Watch logs a session's own time by itself (`prw_sessions::worked`) through `post` here.
use std::path::Path;

use prw_core::clock;
use prw_core::jira::{Fail, Jira};
use prw_core::wire::{usage, Args, Failure, Reply};
use serde_json::{json, Value};

use crate::mention::Mentions;
use crate::{adf::plain, create, failure, open, Wrote};

const UNIT: [(char, i64); 3] = [('h', 3600), ('m', 60), ('s', 1)];
const SHAPE: &str = "the time is written 90m, 1h 30m or a number of seconds";

/// The seconds `text` says: `90m`, `1h 30m`, `2h`, `45s`, or a plain number of seconds. At least one second.
pub fn seconds_of(text: &str) -> Result<i64, Failure> {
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
                    .find_map(|(name, per)| word.strip_suffix(*name).map(|number| (number, per)))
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

/// Jira's time shape for `secs`: `2026-11-04T10:00:00.000+0000`.
pub fn started(secs: i64) -> String {
    format!("{}.000+0000", clock::stamp(secs).trim_end_matches('Z'))
}

/// The worklog's request body.
pub fn body(seconds: i64, began: i64, comment: &str) -> Value {
    let mut body = json!({"timeSpentSeconds": seconds, "started": started(began)});
    if !comment.is_empty() {
        body["comment"] = create::markdown_to_adf(comment);
    }
    body
}

/// The instant of a Jira time (`2026-11-04T10:00:00.000+0100`), whatever zone Jira shows it in.
fn instant(text: &str) -> Option<i64> {
    let secs = clock::parse(&format!("{}Z", text.get(..19)?))?;
    let zone = text.get(23..)?;
    let (sign, digits) = match zone.split_at_checked(1)? {
        ("+", digits) => (1, digits),
        ("-", digits) => (-1, digits),
        _ => return None,
    };
    let (hours, minutes): (i64, i64) = (
        digits.get(..2)?.parse().ok()?,
        digits.get(2..4)?.parse().ok()?,
    );
    Some(secs - sign * (hours * 3600 + minutes * 60))
}

/// The id of a worklog on `key` that begins when the request's begins and says the same words: the time is there.
fn logged(jira: &Jira, key: &str, request: &Value) -> Result<Option<String>, Fail> {
    let listed = jira.get(&format!("/rest/api/3/issue/{key}/worklog"))?;
    let (began, words) = (
        request["started"].as_str().and_then(instant),
        plain(&request["comment"]),
    );
    Ok(listed["worklogs"]
        .as_array()
        .into_iter()
        .flatten()
        .find(|one| {
            one["started"].as_str().and_then(instant) == began
                && plain(&one["comment"]).trim() == words.trim()
        })
        .map(|one| one["id"].as_str().unwrap_or_default().to_string()))
}

/// Posts a worklog on `key`, unless one with the same start and words is there: Jira has no key to make a repeat safe.
pub fn post(jira: &Jira, key: &str, request: &Value) -> Result<Wrote, Fail> {
    if let Some(id) = logged(jira, key, request)? {
        return Ok(Wrote::AlreadyThere(id));
    }
    let said = jira.post(&format!("/rest/api/3/issue/{key}/worklog"), request)?;
    Ok(Wrote::Posted(
        said["id"].as_str().unwrap_or_default().to_string(),
    ))
}

pub fn run(state_dir: &Path, args: &Args, key: &str, time: &str) -> Reply {
    let seconds = seconds_of(time)?;
    let now = clock::now();
    let began = match args.flag("--started") {
        Some(at) => clock::parse(at).ok_or_else(|| {
            usage(format!(
                "{at:?} is not a time: write it 2026-11-04T09:00:00Z"
            ))
        })?,
        None => now - seconds,
    };
    let mut request = body(seconds, began, args.flag("--comment").unwrap_or_default());
    let dry = |request: &Value| {
        format!(
            "POST /rest/api/3/issue/{key}/worklog\ntimeSpentSeconds: {seconds}\nstarted: {}\n{}\n",
            started(began),
            serde_json::to_string_pretty(request).unwrap_or_default()
        )
    };
    if args.has("--dry-run") && !Mentions::asked(&request["comment"]) {
        return Ok(dry(&request));
    }
    let jira = open(state_dir)?;
    if let Some(doc) = request.get_mut("comment") {
        Mentions::of(&jira).fill(doc)?;
    }
    if args.has("--dry-run") {
        return Ok(dry(&request));
    }
    Ok(match post(&jira, key, &request).map_err(failure)? {
        Wrote::Posted(id) => format!("200 {id} {seconds}s on {key}\n"),
        Wrote::AlreadyThere(id) => format!("Already there {id} {seconds}s on {key}\n"),
    })
}
