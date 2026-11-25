// The one owner of the clock words of the background jobs (the maintainer, 2026-11-07: "a job needs to have info about when it
// runs"; DECISIONS "Background Claude jobs are jobs, not runners"). No job has a cron line: each job's Next run is its rule in words (EVENT), and the job's own
// rule says whether there is work. Pure: the clock and the file's text come in.
// The JobClock is a job's clock words. The Groom's: when its last model sweep began (state/groom-check.json `daily`, the last
// daily or weekly sweep, and `full`, the last weekly), its next run (the groom's own rule alone, no clock time: after an add,
// DECISIONS news, weekly), the code check's time for the hover, and whether a sweep's tmux session
// runs now. The code check looks at least hourly and at once when the queue changed (cmds/groomcheck). The Docs sweep's: when
// the last sweep ran (from state/.docswept's mtime or state/docsweep.json's `at`), when it runs next (in each
// release, before the tag: the rule alone), the last sweep of every page (state/.docswept-all) and how many pages the last sweep queued in the
// hover, and whether a sweep's tmux session (pr-watch-docs-sweep) runs now.
use super::holds::iso;
use super::when::When;
use super::{moment::local, Kept};
use crate::cmds::devhome::DevHome;
use crate::cmds::docsweep::sweep::DOCS_SWEEP;
use crate::cmds::groomcheck::SWEEP;
use crate::error::IoAt;
use crate::Error;
use jiff::{Timestamp, Zoned};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::fs;
use std::io::ErrorKind;
use std::path::Path;

pub const DAY: i64 = 24 * 3600; // seconds
pub const WEEK: i64 = 7 * DAY;

/// The rule each job runs by, as text for the Next run cell
pub const EVENT: [(&str, &str); 8] = [
    ("groom", "after an add · DECISIONS news · weekly"),
    ("docsweep", "in each release, before the tag"),
    ("doctor", "on trouble · at most 3 per lane in 12 h"),
    ("triage", "on new errors · one batch per 10 min"),
    (
        "finder",
        "once a day when the Refactor lane holds under 3 items · the model read weekly",
    ),
    ("release", "on a feature, or a fix 24 h old"),
    ("tests", "in each release cut, before the tag"),
    (
        "systems",
        "after each release that changed crates/ · blocks nothing",
    ),
];

/// A job's clock words (last run, next run and hover), whether a sweep session runs now, and why it could not be read
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq, Eq)]
pub struct JobClock {
    pub last: String,
    pub next: String,
    pub tip: String,
    pub running: bool,
    #[serde(default)]
    pub why: Option<String>,
}

impl JobClock {
    /// The event rule of a job, "" when it has none
    pub fn event(key: &str) -> &'static str {
        EVENT
            .iter()
            .find(|(k, _)| *k == key)
            .map_or("", |(_, rule)| rule)
    }

    /// A time past, in words ("02:32", "yesterday 14:41")
    pub fn seen(at: i64, now: &Zoned) -> String {
        When::said(Timestamp::from_second(at).unwrap_or_default(), now)
    }

    /// A start time kept in seconds since 1970: None for 0 or less (never)
    pub fn stamp(seconds: i64) -> Option<Timestamp> {
        Some(seconds)
            .filter(|s| *s > 0)
            .and_then(|s| Timestamp::from_second(s).ok())
    }

    /// The Groom row's last run ("02:32": the last sweep began, "not yet"), next run (its rule alone, no time) and its hover
    /// (the rule, the code check, the last weekly sweep), from the state file's JSON
    pub fn groom_words(state: &Value, now: &Zoned) -> (String, String, String) {
        let secs = |k: &str| state[k].as_i64().filter(|s| *s > 0);
        let last = secs("daily").map_or("not yet".to_string(), |d| Self::seen(d, now));
        let next = Self::event("groom").to_string();
        let mut tip = vec![
            next.clone(),
            "Code check: every hour, and at once when the queue changes.".to_string(),
        ];
        if let Some(at) = secs("at") {
            tip.push(format!("Last code check: {}.", Self::seen(at, now)));
        }
        tip.push(match secs("full") {
            None => "Last weekly sweep: none yet.".into(),
            Some(f) => format!("Last weekly sweep: {}.", Self::seen(f, now)),
        });
        (last, next, tip.join("\n"))
    }

    /// The leading number of the last part that reads "<n> <word>", e.g. `count(parts, "deleted")`; 0 when none
    fn count(parts: &[&str], word: &str) -> u32 {
        parts
            .iter()
            .rev()
            .find_map(|p| {
                let (n, rest) = p.split_once(' ')?;
                rest.starts_with(word).then(|| n.parse().ok()).flatten()
            })
            .unwrap_or(0)
    }

    /// The last sweep as words: "12:32 sweep · moved 0 · folded 1 · 2.42 M units". It reads the newest queue.log line
    /// "groom: <n> to later · …" and the "groom session: READY" line before it (its units). None when the log has no such line.
    pub fn last_sweep(log: &str, now: &Zoned) -> Option<String> {
        let lines: Vec<&str> = log.lines().collect();
        let at = lines
            .iter()
            .rposition(|l| l.contains("groom: ") && l.contains(" to later"))?;
        let line = lines[at];
        let parts: Vec<&str> = line.split(" · ").collect();
        let first = parts[0].split("groom: ").nth(1).unwrap_or_default();
        let parts: Vec<&str> = std::iter::once(first)
            .chain(parts[1..].iter().copied())
            .collect();
        let moved: u32 = ["to later", "to queued", "deleted", "cut"]
            .iter()
            .map(|w| Self::count(&parts, w))
            .sum();
        let folded = Self::count(&parts, "folded");
        let units = lines[..at]
            .iter()
            .rev()
            .find(|l| l.contains("groom session: READY"))
            .and_then(|l| l.split(" M units").next()?.rsplit(' ').next())
            .map(|u| format!(" · {u} M units"))
            .unwrap_or_default();
        let when = line.get(..16).and_then(local).map_or(String::new(), |t| {
            Self::seen(t.timestamp().as_second(), now)
        });
        Some(format!(
            "{when} sweep · moved {moved} · folded {folded}{units}"
        ))
    }

    /// The Groom's clock from state/groom-check.json; `panes` are tmux's (session, pid) pairs
    pub fn groom(
        kept: &mut Kept,
        tools: &Path,
        now: &Zoned,
        panes: &[(String, String)],
    ) -> JobClock {
        let running = panes.iter().any(|(session, _)| session == SWEEP);
        let text = kept.read(&DevHome::of(&tools).join("state/groom-check.json"));
        let state = match text.as_deref().map(serde_json::from_str::<Value>) {
            None => Value::Null,
            Some(Ok(v)) => v,
            Some(Err(e)) => {
                return JobClock {
                    last: String::new(),
                    next: String::new(),
                    tip: String::new(),
                    running,
                    why: Some(format!("state/groom-check.json does not parse: {e}")),
                };
            }
        };
        let (mut last, next, tip) = Self::groom_words(&state, now);
        let log = kept
            .read(&DevHome::of(&tools).join("state/queue.log"))
            .unwrap_or_default();
        last = Self::last_sweep(&log, now).unwrap_or(last);
        JobClock {
            last,
            next,
            tip,
            running,
            why: None,
        }
    }

    /// A mark file's mtime in seconds since 1970; None when the file is not there
    fn mark_at(path: &Path, label: &str) -> Result<Option<i64>, Error> {
        let meta = match fs::metadata(path) {
            Ok(m) => m,
            Err(e) if e.kind() == ErrorKind::NotFound => return Ok(None),
            Err(e) => {
                return Err(Error::IoAt {
                    at: label.into(),
                    source: e,
                })
            }
        };
        if !meta.is_file() {
            return Err(Error::Unread(format!("{label}: not a file")));
        }
        let modified = meta.modified().at(label)?;
        let ts =
            Timestamp::try_from(modified).map_err(|e| Error::Unread(format!("{label}: {e}")))?;
        Ok(Some(ts.as_second()))
    }

    /// Reads state/docsweep.json: its `at` (seconds since 1970) and `queued` count
    fn docs_record(kept: &mut Kept, tools: &Path) -> Result<Option<(Option<i64>, usize)>, Error> {
        let Some(text) = kept.read(&DevHome::of(&tools).join("state/docsweep.json")) else {
            return Ok(None);
        };
        let v: Value = serde_json::from_str(&text)
            .map_err(|e| Error::Unread(format!("state/docsweep.json does not parse: {e}")))?;
        let at = match v["at"].as_str() {
            None | Some("") => None,
            Some(s) => Some(
                iso(s)
                    .ok_or_else(|| {
                        Error::Unread(format!("state/docsweep.json: at \"{s}\" is not a time"))
                    })?
                    .as_second(),
            ),
        };
        let queued = v["queued"]
            .as_array()
            .map(Vec::len)
            .or_else(|| v["queued"].as_u64().map(|n| n as usize))
            .unwrap_or(0);
        Ok(Some((at, queued)))
    }

    /// The Docs sweep's clock from state/.docswept, state/.docswept-all and state/docsweep.json; `panes` are tmux's (session, pid) pairs
    pub fn docs_sweep(
        kept: &mut Kept,
        tools: &Path,
        now: &Zoned,
        panes: &[(String, String)],
    ) -> JobClock {
        let running = panes.iter().any(|(session, _)| session == DOCS_SWEEP);
        let fail = |why: String| JobClock {
            last: String::new(),
            next: String::new(),
            tip: String::new(),
            running,
            why: Some(why),
        };
        let swept = match Self::mark_at(
            &DevHome::of(&tools).join("state/.docswept"),
            "state/.docswept",
        ) {
            Ok(v) => v,
            Err(why) => return fail(why.to_string()),
        };
        let all = match Self::mark_at(
            &DevHome::of(&tools).join("state/.docswept-all"),
            "state/.docswept-all",
        ) {
            Ok(v) => v,
            Err(why) => return fail(why.to_string()),
        };
        let record = match Self::docs_record(kept, tools) {
            Ok(v) => v,
            Err(why) => return fail(why.to_string()),
        };
        let json_at = record.and_then(|(at, _)| at);
        let at = match (swept, json_at) {
            (Some(a), Some(b)) => Some(a.max(b)),
            (a, b) => a.or(b),
        };
        let last = at.map_or("not yet".to_string(), |t| Self::seen(t, now));
        let mut tip = vec![];
        tip.push(match all {
            None => "Every page: none yet.".into(),
            Some(f) => format!("Last full sweep: {}.", Self::seen(f, now)),
        });
        if let Some((_, queued)) = record {
            tip.push(format!("Last sweep queued: {queued}."));
        }
        JobClock {
            last,
            next: Self::event("docsweep").to_string(),
            tip: tip.join("\n"),
            running,
            why: None,
        }
    }
}
