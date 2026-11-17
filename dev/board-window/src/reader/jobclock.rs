// The one owner of when a timed job runs (the maintainer, 2026-11-07: "a job needs to have info about when it runs and be
// configurable"; DECISIONS "Background Claude jobs are jobs, not runners"). Each timed job has a cron line in
// state/sessions.json (`<key>.when`, the default below till set; an empty line is Off). A job is due when a time of its line
// passed since it last started, checked at each watchdog look: a time missed while the Mac sleeps runs at the next look, as
// anacron does. The job's own rule then says whether there is work. Pure: the clock and the file's text come in.
// The JobClock is a job's clock words. The Groom's: when its last model sweep began (state/groom-check.json `daily`, the last
// daily or weekly sweep, and `full`, the last weekly), when the next one is due (the groom's own rule, DECISIONS changed or a
// week since the full sweep, follows it as text), the code check's time for the hover, and whether a sweep's tmux session
// runs now. The code check looks at least hourly and at once when the queue changed (cmds/groomcheck). The Docs sweep's: when
// the last sweep ran (from state/.docswept's mtime or state/docsweep.json's `at`), when it runs next (the rule after a release
// follows it as text), the last sweep of every page (state/.docswept-all) and how many pages the last sweep queued in the
// hover, and whether a sweep's tmux session (pr-watch-docs-sweep) runs now.
use super::holds::iso;
use super::when::When;
use super::{moment::local, Kept};
use crate::cmds::docsweep::sweep::DOCS_SWEEP;
use crate::cmds::groomcheck::SWEEP;
use crate::error::IoAt;
use crate::Error;
use croner::Cron;
use jiff::{Timestamp, Zoned};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::fs;
use std::io::ErrorKind;
use std::path::Path;

pub const DAY: i64 = 24 * 3600; // seconds
pub const WEEK: i64 = 7 * DAY;

/// The jobs that have a cron line, and the line each has till set: today's times
pub const TIMED: [(&str, &str); 4] = [
    ("groom", "15 12 * * *"),
    ("docsweep", "30 13 * * *"),
    ("release", "0 * * * *"),
    ("systems", "40 18 * * *"),
];

/// The rule each job keeps besides its time, as text for the Next run cell (the jobs with no line have only this)
pub const EVENT: [(&str, &str); 8] = [
    ("groom", "if DECISIONS changed, or a week since the full sweep"),
    ("docsweep", "after a release · every page weekly"),
    ("doctor", "on trouble · at most 3 per lane in 12 h"),
    ("triage", "on new errors · one batch per 10 min"),
    ("finder", "once a day when the Refactor lane holds under 3 items · the model read weekly"),
    ("release", "when main has unreleased changes and the newest tag is 1 h old · waits for the bugs above the mark, then the full suite"),
    ("tests", "in each release cut, before the tag"),
    ("systems", "when crates/ changed"),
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
    /// The default line of a timed job; "" for a job with no line
    pub fn default_line(key: &str) -> &'static str {
        TIMED.iter().find(|(k, _)| *k == key).map_or("", |(_, line)| line)
    }

    /// The event rule of a job, "" when it has none
    pub fn event(key: &str) -> &'static str {
        EVENT.iter().find(|(k, _)| *k == key).map_or("", |(_, rule)| rule)
    }

    /// A cron line read: Ok(None) for an empty line (Off), else the schedule, or croner's words for what is wrong
    pub fn parse(line: &str) -> Result<Option<Cron>, Error> {
        let line = line.trim();
        if line.is_empty() {
            return Ok(None);
        }
        line.parse::<Cron>().map(Some).map_err(|e| Error::Unread(e.to_string()))
    }

    /// The cron line of a job from sessions.json's text: its `when`, else its default. A stored line that does not parse reads
    /// as Off (Settings shows it red)
    pub fn line_in(sessions_json: &str, key: &str) -> String {
        let stored = serde_json::from_str::<Value>(sessions_json).ok().map(|all| all[key]["when"].clone()).filter(|v| !v.is_null());
        match stored.as_ref().map(|v| v.as_str().filter(|line| Self::parse(line).is_ok())) {
            Some(Some(line)) => line.trim().to_string(),
            Some(None) => String::new(), // not a line, or one croner refuses
            None => Self::default_line(key).to_string(),
        }
    }

    /// The first time of the line after `last`, in `now`'s zone; None when the line is Off or has no time after it
    fn after(line: &str, last: Timestamp, now: &Zoned) -> Option<Zoned> {
        let cron = Self::parse(line).ok().flatten()?;
        cron.find_next_occurrence(&last.to_zoned(now.time_zone().clone()), false).ok()
    }

    /// Whether the job is due at `now`: Off never; never started always; else a time of its line passed since `last`
    pub fn due(line: &str, last: Option<Timestamp>, now: &Zoned) -> bool {
        if !matches!(Self::parse(line), Ok(Some(_))) {
            return false;
        }
        match last {
            None => true,
            Some(last) => Self::after(line, last, now).is_some_and(|next| next <= *now),
        }
    }

    /// The Next run cell: "Off", "at the next look" when due, else the next time and the line in words
    pub fn next_words(line: &str, last: Option<Timestamp>, now: &Zoned) -> String {
        let cron = match Self::parse(line) {
            Ok(Some(cron)) => cron,
            _ => return "Off".into(),
        };
        if Self::due(line, last, now) {
            return "at the next look".into();
        }
        match last.and_then(|l| Self::after(line, l, now)) {
            Some(next) => format!("{} · {}", Self::ahead(next.timestamp().as_second(), now), cron.describe()),
            None => cron.describe(),
        }
    }

    /// A time ahead of `now` in words: "03:32" today, else "Mon 9 Nov 08:00"
    pub fn ahead(at: i64, now: &Zoned) -> String {
        let t = Timestamp::from_second(at).unwrap_or_default().to_zoned(now.time_zone().clone());
        let hm = t.strftime("%H:%M");
        if t.date() == now.date() { hm.to_string() } else { format!("{} {hm}", t.strftime("%a %-d %b")) }
    }

    /// A time past, in words ("02:32", "yesterday 14:41")
    pub fn seen(at: i64, now: &Zoned) -> String {
        When::said(Timestamp::from_second(at).unwrap_or_default(), now)
    }

    /// A start time kept in seconds since 1970: None for 0 or less (never)
    pub fn stamp(seconds: i64) -> Option<Timestamp> {
        Some(seconds).filter(|s| *s > 0).and_then(|s| Timestamp::from_second(s).ok())
    }

    /// The Groom row's last run ("02:32": the last sweep began, "not yet"), next run ("at the next look", "Fri 13 Nov 12:15 · At ... · if DECISIONS changed ...", or "Off") and
    /// its hover, from the state file's JSON and the groom's When `line`
    pub fn groom_words(state: &Value, line: &str, now: &Zoned) -> (String, String, String) {
        let secs = |k: &str| state[k].as_i64().filter(|s| *s > 0);
        let last = secs("daily").map_or("not yet".to_string(), |d| Self::seen(d, now));
        let next = match Self::next_words(line, secs("daily").and_then(Self::stamp), now).as_str() {
            "Off" => "Off".to_string(),
            when => format!("{when} · {}", Self::event("groom")),
        };
        let mut tip = vec!["Code check: every hour, and at once when the queue changes.".to_string()];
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
        let at = lines.iter().rposition(|l| l.contains("groom: ") && l.contains(" to later"))?;
        let line = lines[at];
        let parts: Vec<&str> = line.split(" · ").collect();
        let first = parts[0].split("groom: ").nth(1).unwrap_or_default();
        let parts: Vec<&str> = std::iter::once(first).chain(parts[1..].iter().copied()).collect();
        let moved: u32 = ["to later", "to queued", "deleted", "cut"].iter().map(|w| Self::count(&parts, w)).sum();
        let folded = Self::count(&parts, "folded");
        let units = lines[..at]
            .iter()
            .rev()
            .find(|l| l.contains("groom session: READY"))
            .and_then(|l| l.split(" M units").next()?.rsplit(' ').next())
            .map(|u| format!(" · {u} M units"))
            .unwrap_or_default();
        let when = line.get(..16).and_then(local).map_or(String::new(), |t| Self::seen(t.timestamp().as_second(), now));
        Some(format!("{when} sweep · moved {moved} · folded {folded}{units}"))
    }

    /// The Groom's clock from state/groom-check.json; `panes` are tmux's (session, pid) pairs
    pub fn groom(kept: &mut Kept, tools: &Path, now: &Zoned, panes: &[(String, String)]) -> JobClock {
        let running = panes.iter().any(|(session, _)| session == SWEEP);
        let text = kept.read(&tools.join("state/groom-check.json"));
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
        let line = Self::line_in(&kept.read(&tools.join("state/sessions.json")).unwrap_or_default(), "groom");
        let (mut last, next, tip) = Self::groom_words(&state, &line, now);
        let log = kept.read(&tools.join("state/queue.log")).unwrap_or_default();
        last = Self::last_sweep(&log, now).unwrap_or(last);
        JobClock { last, next, tip, running, why: None }
    }

    /// A mark file's mtime in seconds since 1970; None when the file is not there
    fn mark_at(path: &Path, label: &str) -> Result<Option<i64>, Error> {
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
    fn docs_record(kept: &mut Kept, tools: &Path) -> Result<Option<(Option<i64>, usize)>, Error> {
        let Some(text) = kept.read(&tools.join("state/docsweep.json")) else { return Ok(None) };
        let v: Value = serde_json::from_str(&text).map_err(|e| Error::Unread(format!("state/docsweep.json does not parse: {e}")))?;
        let at = match v["at"].as_str() {
            None | Some("") => None,
            Some(s) => Some(iso(s).ok_or_else(|| Error::Unread(format!("state/docsweep.json: at \"{s}\" is not a time")))?.as_second()),
        };
        let queued = v["queued"].as_array().map(Vec::len).or_else(|| v["queued"].as_u64().map(|n| n as usize)).unwrap_or(0);
        Ok(Some((at, queued)))
    }

    /// The Docs sweep's clock from state/.docswept, state/.docswept-all and state/docsweep.json; `panes` are tmux's (session, pid) pairs
    pub fn docs_sweep(kept: &mut Kept, tools: &Path, now: &Zoned, panes: &[(String, String)]) -> JobClock {
        let running = panes.iter().any(|(session, _)| session == DOCS_SWEEP);
        let fail = |why: String| JobClock { last: String::new(), next: String::new(), tip: String::new(), running, why: Some(why) };
        let swept = match Self::mark_at(&tools.join("state/.docswept"), "state/.docswept") {
            Ok(v) => v,
            Err(why) => return fail(why.to_string()),
        };
        let all = match Self::mark_at(&tools.join("state/.docswept-all"), "state/.docswept-all") {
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
        let line = Self::line_in(&kept.read(&tools.join("state/sessions.json")).unwrap_or_default(), "docsweep");
        let next = match Self::next_words(&line, at.and_then(Self::stamp), now).as_str() {
            "Off" => "Off".to_string(),
            when => format!("{when} · {}", Self::event("docsweep")),
        };
        let mut tip = vec![];
        tip.push(match all {
            None => "Every page: none yet.".into(),
            Some(f) => format!("Last full sweep: {}.", Self::seen(f, now)),
        });
        if let Some((_, queued)) = record {
            tip.push(format!("Last sweep queued: {queued}."));
        }
        JobClock { last, next, tip: tip.join("\n"), running, why: None }
    }
}
