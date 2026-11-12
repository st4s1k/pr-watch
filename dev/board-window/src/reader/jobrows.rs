// The four background Claude jobs (Groom, Docs sweep, Doctors, Errors triage) in the Jobs table's order: each row's state,
// whether it runs now (its tmux session or a runner session with its label), its last run, its next run ("on trouble" for the
// doctors and the triage), its hover, and why its clock could not be read.
use super::doctors::{LANES, MOST};
use super::groomclock::{self, JobClock};
use super::holds::{At, Holds};
use super::sessions::RunnerSession;
use super::settings::JOBS;
use super::watchdog::Watchdog;
use super::when::said;
use super::{docsclock, Kept};
use jiff::civil::DateTime;
use jiff::{tz::TimeZone, Timestamp, Zoned};
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::Path;

/// One row of the Jobs table
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq, Eq)]
pub struct Job {
    pub key: String,
    pub name: String,
    pub state: String,
    pub running: bool,
    pub last: String,
    pub next: String,
    pub tip: String,
    #[serde(default)]
    pub why: Option<String>,
    /// Paused by you: its own Pause or the top one. Its next start waits for Resume
    #[serde(default)]
    pub paused: bool,
}

/// The Doctors row's hover: the count line ("Refactor 1 of 3 in 12 h", "None in 12 h") over a line for every lane. The
/// row's State reads Idle or Running, as the other jobs' do.
fn doctors_tip(each: &[(String, usize)]) -> String {
    let fallback: Vec<(String, usize)>;
    let list = if each.is_empty() {
        fallback = LANES.iter().map(|l| (l.5.to_string(), 0)).collect();
        &fallback[..]
    } else {
        each
    };
    let best = list.iter().filter(|(_, n)| *n > 0).fold(None, |acc: Option<&(String, usize)>, cur| match acc {
        Some(b) if b.1 >= cur.1 => Some(b),
        _ => Some(cur),
    });
    let count = match best {
        Some((lane, n)) => format!("{lane} {n} of {MOST} in 12 h"),
        None => "None in 12 h".into(),
    };
    let lanes = list.iter().map(|(lane, n)| format!("{lane}: {n} of {MOST} in 12 h"));
    std::iter::once(count).chain(lanes).collect::<Vec<_>>().join("\n")
}

/// Parses the YYYYMMDD-HHMMSS stamp at the start of an answer filename in local time
fn stamp(name: &str) -> Option<Timestamp> {
    let dt = DateTime::strptime("%Y%m%d-%H%M%S", name.get(..15)?).ok()?;
    Some(dt.to_zoned(TimeZone::system()).ok()?.timestamp())
}

/// When the newest `sessions/*-<label>.txt` began ("13:05", "yesterday 14:41"), or "not yet" when none exists
fn last_session(tools: &Path, label: &str, now: &Zoned) -> String {
    let suffix = format!("-{label}.txt");
    let newest = fs::read_dir(tools.join("sessions"))
        .ok()
        .into_iter()
        .flatten()
        .filter_map(|e| e.ok()?.file_name().into_string().ok())
        .filter(|n| n.ends_with(&suffix))
        .max();
    newest.as_deref().and_then(stamp).map(|t| said(t, now)).unwrap_or_else(|| "not yet".into())
}

fn from_clock(key: &str, name: &str, c: JobClock, session_runs: bool) -> Job {
    let running = c.running || session_runs;
    Job {
        key: key.into(),
        name: name.into(),
        state: if running { "Running".into() } else { "Idle".into() },
        running,
        last: c.last,
        next: c.next,
        tip: c.tip,
        why: c.why,
        paused: false,
    }
}

/// The four jobs before a read has run
pub fn defaults() -> Vec<Job> {
    let doc_tip = doctors_tip(&[]);
    JOBS.iter()
        .map(|&(key, name, _)| match key {
            "doctor" => Job {
                key: key.into(),
                name: name.into(),
                state: "Idle".into(),
                running: false,
                last: "not yet".into(),
                next: "on trouble".into(),
                tip: doc_tip.clone(),
                why: None,
                paused: false,
            },
            "triage" => Job {
                key: key.into(),
                name: name.into(),
                state: "Idle".into(),
                running: false,
                last: "not yet".into(),
                next: "on trouble".into(),
                tip: String::new(),
                why: None,
                paused: false,
            },
            _ => Job {
                key: key.into(),
                name: name.into(),
                state: "Idle".into(),
                running: false,
                last: "not yet".into(),
                next: "at the next look".into(),
                tip: String::new(),
                why: None,
                paused: false,
            },
        })
        .collect()
}

/// A job paused by you since `at`: its State says so and its next run waits for Resume. A time that could not be read is
/// left out here (the header's "not read" names it). Whether a session runs now stays as read: it finishes
fn held_job(job: Job, at: &At) -> Job {
    let state = match at {
        Ok(hm) => format!("Paused by you · {hm}"),
        Err(_) => "Paused by you".into(),
    };
    Job { paused: true, state, next: "on Resume".into(), ..job }
}

/// The four jobs in `JOBS` order; `held`: the pauses
pub fn read(
    kept: &mut Kept,
    tools: &Path,
    now: &Zoned,
    panes: &[(String, String)],
    dog: &Watchdog,
    sessions: &[RunnerSession],
    held: &Holds,
) -> Vec<Job> {
    JOBS.iter()
        .map(|&(key, name, _)| {
            let session_runs = sessions.iter().any(|s| s.label == key);
            let tip = if key == "doctor" { doctors_tip(&dog.each) } else { String::new() };
            let job = match key {
                "groom" => from_clock(key, name, groomclock::read(kept, tools, now, panes), session_runs),
                "docsweep" => from_clock(key, name, docsclock::read(kept, tools, now, panes), session_runs),
                _ => Job {
                    key: key.into(),
                    name: name.into(),
                    state: if session_runs { "Running".into() } else { "Idle".into() },
                    running: session_runs,
                    last: last_session(tools, key, now),
                    next: "on trouble".into(),
                    tip,
                    why: None,
                    paused: false,
                },
            };
            match held.job_paused(key) {
                Some(at) => held_job(job, at),
                None => job,
            }
        })
        .collect()
}
