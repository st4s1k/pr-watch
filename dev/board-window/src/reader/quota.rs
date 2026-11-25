// Antigravity's quota (the read in Rust, part 3; DECISIONS "Antigravity's quota shows behind a Quota link"): the lines of
// `agy -p "/usage"`, which quota_read.rs runs on need (the popup opens, a session picks Antigravity, a refusal) and keeps in state/.progress-quota.json as {at, ok, out, err}. One
// line a limit, four fields split by tabs: the family, the limit, the % left and when it refills (UTC):
//   Claude and GPT models<TAB>Five Hour Limit Remaining<TAB>49%<TAB>2026-10-31T02:41:42Z
//   Claude and GPT models<TAB>Five Hour Limit Remaining<TAB>disabled   (a limit that is off: three fields)
// A line it cannot read, or an agy that failed, is an error with its words, drawn red: never blank.
use super::Kept;
use crate::Error;
use serde::{Deserialize, Serialize};
use std::path::Path;

/// How long a limit lasts
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq)]
pub enum Span {
    FiveHours,
    Week,
}

/// One limit of a family: its % left and when it refills (seconds since 1970); both None for a limit agy says is
/// "disabled" (the maintainer, 2026-11-04)
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Limit {
    pub family: String,
    pub span: Span,
    pub left: Option<u8>,
    pub refill: Option<i64>,
}

/// What the last run of agy gave: when (seconds since 1970) and a result for each line
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
pub struct Quota {
    pub at: i64,
    pub limits: Vec<Result<Limit, String>>,
}

fn limit(line: &str) -> Result<Limit, Error> {
    let bad = |what: &str| Error::Unread(format!("agy /usage: {what} in \"{line}\""));
    let fields: Vec<&str> = line.split('\t').map(str::trim).collect();
    let (family, words, left, refill) = match fields[..] {
        [family, words, off] if off.eq_ignore_ascii_case("disabled") => (family, words, off, ""),
        [family, words, left, refill] => (family, words, left, refill),
        _ => {
            return Err(bad(
                "expected family, limit, % left and refill time, got another number of fields",
            ))
        }
    };
    let span = match words {
        w if w.contains("Five Hour") => Span::FiveHours,
        w if w.contains("Weekly") => Span::Week,
        w => {
            return Err(bad(&format!(
                "limit \"{w}\" is not a 5-hour or a weekly limit"
            )))
        }
    };
    if left.eq_ignore_ascii_case("disabled") {
        return Ok(Limit {
            family: family.into(),
            span,
            left: None,
            refill: None,
        });
    }
    let Some(left) = left
        .strip_suffix('%')
        .and_then(|n| n.trim().parse::<u8>().ok())
        .filter(|n| *n <= 100)
    else {
        return Err(bad(&format!("\"{left}\" is not a % left")));
    };
    let Ok(refill) = refill.parse::<jiff::Timestamp>() else {
        return Err(bad(&format!("\"{refill}\" is not a refill time")));
    };
    Ok(Limit {
        family: family.into(),
        span,
        left: Some(left),
        refill: Some(refill.as_second()),
    })
}

/// A result for each non-empty line of agy's output
pub fn parse(out: &str) -> Vec<Result<Limit, String>> {
    out.lines()
        .map(|l| l.trim_end())
        .filter(|l| !l.trim().is_empty())
        .map(|l| limit(l).map_err(|why| why.to_string()))
        .collect()
}

/// The last run, from state/.progress-quota.json: None before the first, an error when agy failed or the file is odd
pub fn read(kept: &mut Kept, state: &Path) -> Option<Result<Quota, Error>> {
    let text = kept.read(&state.join(".progress-quota.json"))?;
    let json: serde_json::Value = match serde_json::from_str(&text) {
        Ok(j) => j,
        Err(e) => {
            return Some(Err(Error::Unread(format!(
                "state/.progress-quota.json does not parse: {e}"
            ))))
        }
    };
    if json["ok"] != true {
        let why = json["err"]
            .as_str()
            .filter(|e| !e.is_empty())
            .unwrap_or("agy gave no reason");
        return Some(Err(Error::Failed(why.to_string())));
    }
    Some(Ok(Quota {
        at: json["at"].as_i64().unwrap_or(0),
        limits: parse(json["out"].as_str().unwrap_or("")),
    }))
}

/// The lines for the header's "N not read": agy failed, or a line of its output is none
pub fn unread(quota: &Option<Result<Quota, Error>>) -> Vec<String> {
    let bad: Vec<String> = match quota {
        Some(Ok(q)) => q
            .limits
            .iter()
            .filter_map(|l| l.as_ref().err())
            .cloned()
            .collect(),
        Some(Err(why)) => vec![why.to_string()],
        None => vec![],
    };
    bad.into_iter()
        .map(|why| format!("Antigravity quota: {why}"))
        .collect()
}
