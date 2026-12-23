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

pub const DAY: i64 = 24 * 3600;
pub const WEEK: i64 = 7 * DAY;

pub const EVENT: [(&str, &str); 10] = [
    ("groom", "after an add · DECISIONS news · weekly"),
    ("dig", "when a topic waits"),
    ("docsweep", "after each release · blocks nothing"),
    ("docsfull", "once a day"),
    ("doctor", "on trouble · at most 3 per lane in 12 h"),
    ("triage", "on new errors · one batch per 10 min"),
    (
        "finder",
        "once a day when the Refactor lane holds under 3 items · the model read weekly",
    ),
    ("optimizer", "once a day · after log rotation"),
    ("release", "on a feature, or a fix 24 h old"),
    ("tests", "in each release cut, before the tag"),
];

#[derive(Serialize, Deserialize, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum LastTone {
    #[default]
    Plain,
    Good,
    Bad,
}

#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq, Eq)]
pub struct JobClock {
    pub last: String,
    #[serde(default)]
    pub last_tone: LastTone,
    pub next: String,
    pub tip: String,
    pub running: bool,
    #[serde(default)]
    pub why: Option<String>,
}

impl JobClock {
    pub fn event(key: &str) -> &'static str {
        EVENT
            .iter()
            .find(|(k, _)| *k == key)
            .map_or("", |(_, rule)| rule)
    }

    pub fn seen(at: i64, now: &Zoned) -> String {
        When::said(Timestamp::from_second(at).unwrap_or_default(), now)
    }

    pub fn stamp(seconds: i64) -> Option<Timestamp> {
        Some(seconds)
            .filter(|s| *s > 0)
            .and_then(|s| Timestamp::from_second(s).ok())
    }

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

    pub fn last_sweep(log: &str, now: &Zoned) -> Option<(i64, String)> {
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
        let at = line
            .get(..16)
            .and_then(local)
            .map_or(0, |t| t.timestamp().as_second());
        let when = if at > 0 {
            Self::seen(at, now)
        } else {
            String::new()
        };
        Some((
            at,
            format!("{when} sweep · moved {moved} · folded {folded}{units}"),
        ))
    }

    fn last_move(state: &Value, now: &Zoned, running: bool) -> Option<(i64, String, LastTone)> {
        let at = state["last"]["at"].as_i64().filter(|at| *at > 0)?;
        let line = state["last"]["line"].as_str()?;
        let seen = Self::seen(at, now);
        let (words, tone) = if let Some(rest) = line.strip_prefix("groom moved: ") {
            (format!("Moved {rest} · {seen}"), LastTone::Plain)
        } else if let Some(rest) = line.strip_prefix("groom started: ") {
            let tone = if running {
                LastTone::Good
            } else {
                LastTone::Plain
            };
            (format!("Started {rest} · {seen}"), tone)
        } else {
            let rest = line.strip_prefix("groom could not: ")?;
            (format!("Could not: {rest} · {seen}"), LastTone::Bad)
        };
        Some((at, words, tone))
    }

    pub fn groom(
        kept: &mut Kept,
        tools: &Path,
        now: &Zoned,
        panes: &[(String, String)],
    ) -> JobClock {
        let running = panes.iter().any(|(session, _)| session == SWEEP);
        let bad = |why: String| JobClock {
            last: String::new(),
            last_tone: LastTone::Plain,
            next: String::new(),
            tip: String::new(),
            running,
            why: Some(why),
        };
        let text = match kept.there(
            &DevHome::of(tools).join("state/groom-check.json"),
            "state/groom-check.json",
        ) {
            Ok(text) => text,
            Err(e) => return bad(e.to_string()),
        };
        let state = match text.as_deref().map(serde_json::from_str::<Value>) {
            None => Value::Null,
            Some(Ok(v)) if v.is_object() => v,
            Some(Ok(_)) => {
                return bad("state/groom-check.json does not parse: not an object".into())
            }
            Some(Err(e)) => return bad(format!("state/groom-check.json does not parse: {e}")),
        };
        let (mut last, mut next, tip) = Self::groom_words(&state, now);
        let log = kept
            .read(&DevHome::of(tools).join("state/queue.log"))
            .unwrap_or_default();
        let sweep = Self::last_sweep(&log, now);
        let mut last_tone = LastTone::Plain;
        let moved = Self::last_move(&state, now, running);
        match (sweep, moved) {
            (Some((swept, words)), Some((at, _, _))) if swept > at => last = words,
            (Some((_, words)), None) => last = words,
            (_, Some((_, words, tone))) => {
                last = words;
                last_tone = tone;
            }
            (None, None) => {}
        }
        if last_tone == LastTone::Bad {
            next = "at the next look".to_string();
        }
        JobClock {
            last,
            last_tone,
            next,
            tip,
            running,
            why: None,
        }
    }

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

    fn docs_record(
        kept: &mut Kept,
        tools: &Path,
    ) -> Result<Option<(Option<i64>, usize, bool)>, Error> {
        let Some(text) = kept.there(
            &DevHome::of(tools).join("state/docsweep.json"),
            "state/docsweep.json",
        )?
        else {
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
            .or_else(|| {
                v["queued"]
                    .as_u64()
                    .map(|n| usize::try_from(n).unwrap_or(usize::MAX))
            })
            .unwrap_or(0);
        Ok(Some((at, queued, v["full"] == true)))
    }

    pub fn docs_sweep(
        kept: &mut Kept,
        tools: &Path,
        now: &Zoned,
        panes: &[(String, String)],
        full: bool,
    ) -> JobClock {
        let record = Self::docs_record(kept, tools);
        let running = panes.iter().any(|(session, _)| session == DOCS_SWEEP)
            && record
                .as_ref()
                .is_ok_and(|r| r.as_ref().is_some_and(|(_, _, f)| *f == full));
        let fail = |why: String| JobClock {
            last: String::new(),
            last_tone: LastTone::Plain,
            next: String::new(),
            tip: String::new(),
            running,
            why: Some(why),
        };
        let mark = if full {
            "state/.docswept-all"
        } else {
            "state/.docswept"
        };
        let swept = match Self::mark_at(&DevHome::of(tools).join(mark), mark) {
            Ok(v) => v,
            Err(why) => return fail(why.to_string()),
        };
        let record = match record {
            Ok(v) => v,
            Err(why) => return fail(why.to_string()),
        };
        let json_at = record
            .filter(|(_, _, f)| *f == full)
            .and_then(|(at, _, _)| at);
        let at = match (swept, json_at) {
            (Some(a), Some(b)) => Some(a.max(b)),
            (a, b) => a.or(b),
        };
        let last = at.map_or("not yet".to_string(), |t| Self::seen(t, now));
        let mut tip = vec![];
        if let Some((_, queued, _)) = record.filter(|(_, _, f)| *f == full) {
            tip.push(format!("Last sweep queued: {queued}."));
        }
        JobClock {
            last,
            last_tone: LastTone::Plain,
            next: Self::event(if full { "docsfull" } else { "docsweep" }).to_string(),
            tip: tip.join("\n"),
            running,
            why: None,
        }
    }
}
