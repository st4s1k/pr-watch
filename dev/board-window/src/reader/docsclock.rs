// The Docs sweep job's clock: when the last sweep ran (from state/.docswept's mtime or state/docsweep.json's `at`), when it
// runs next (its When line in state/sessions.json: jobclock.rs; the rule after a release follows it as text), the last sweep
// of every page (state/.docswept-all) and how many pages the last sweep queued in the hover, and whether a sweep's tmux session
// (pr-watch-docs-sweep) runs now.
use crate::error::IoAt;
use crate::Error;
use super::groomclock::JobClock;
use super::jobclock::{self, event, seen, stamp};
use super::holds::iso;
use super::Kept;
use jiff::{Timestamp, Zoned};
use serde_json::Value;
use std::fs;
use std::io::ErrorKind;
use std::path::Path;

pub const DOCS_SWEEP: &str = "pr-watch-docs-sweep";

/// A mark file's mtime in seconds since 1970; None when the file is not there
fn mark(path: &Path, label: &str) -> Result<Option<i64>, Error> {
    let meta = match fs::metadata(path) {
        Ok(m) => m,
        Err(e) if e.kind() == ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(Error::IoAt { at: label.into(), source: e }),
    };
    if !meta.is_file() {
        return Err(Error::Unread(format!("{label}: not a file")));
    }
    let modified = meta.modified().at(label)?;
    let ts = Timestamp::try_from(modified).map_err(|e| Error::Unread(format!("{label}: {e}")))?;
    Ok(Some(ts.as_second()))
}

/// Reads state/docsweep.json: its `at` (seconds since 1970) and `queued` count
fn json_record(kept: &mut Kept, tools: &Path) -> Result<Option<(Option<i64>, usize)>, Error> {
    let Some(text) = kept.read(&tools.join("state/docsweep.json")) else { return Ok(None) };
    let v: Value = serde_json::from_str(&text).map_err(|e| Error::Unread(format!("state/docsweep.json does not parse: {e}")))?;
    let at = match v["at"].as_str() {
        None | Some("") => None,
        Some(s) => Some(iso(s).ok_or_else(|| Error::Unread(format!("state/docsweep.json: at \"{s}\" is not a time")))?.as_second()),
    };
    let queued = v["queued"].as_array().map(Vec::len).or_else(|| v["queued"].as_u64().map(|n| n as usize)).unwrap_or(0);
    Ok(Some((at, queued)))
}

/// The clock from state/.docswept, state/.docswept-all and state/docsweep.json; `panes` are tmux's (session, pid) pairs
pub fn read(kept: &mut Kept, tools: &Path, now: &Zoned, panes: &[(String, String)]) -> JobClock {
    let running = panes.iter().any(|(session, _)| session == DOCS_SWEEP);
    let fail = |why: String| JobClock { last: String::new(), next: String::new(), tip: String::new(), running, why: Some(why) };
    let swept = match mark(&tools.join("state/.docswept"), "state/.docswept") {
        Ok(v) => v,
        Err(why) => return fail(why.to_string()),
    };
    let all = match mark(&tools.join("state/.docswept-all"), "state/.docswept-all") {
        Ok(v) => v,
        Err(why) => return fail(why.to_string()),
    };
    let record = match json_record(kept, tools) {
        Ok(v) => v,
        Err(why) => return fail(why.to_string()),
    };
    let json_at = record.and_then(|(at, _)| at);
    let at = match (swept, json_at) {
        (Some(a), Some(b)) => Some(a.max(b)),
        (a, b) => a.or(b),
    };
    let last = at.map_or("not yet".to_string(), |t| seen(t, now));
    let line = jobclock::line_in(&kept.read(&tools.join("state/sessions.json")).unwrap_or_default(), "docsweep");
    let next = match jobclock::next_words(&line, at.and_then(stamp), now).as_str() {
        "Off" => "Off".to_string(),
        when => format!("{when} · {}", event("docsweep")),
    };
    let mut tip = vec![];
    tip.push(match all {
        None => "Every page: none yet.".into(),
        Some(f) => format!("Last full sweep: {}.", seen(f, now)),
    });
    if let Some((_, queued)) = record {
        tip.push(format!("Last sweep queued: {queued}."));
    }
    JobClock { last, next, tip: tip.join("\n"), running, why: None }
}
