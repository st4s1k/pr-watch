// The eight timed and background jobs in the Jobs table's order: the five Claude jobs (Groom, Docs sweep, Doctors, Errors
// triage, Refactor finder), then the release cut, the tests job and the Windows and Linux check (the maintainer, 2026-11-07: "a job needs
// to have info about when it runs"). Each row's state, whether it runs now (its tmux session or a runner session with its
// label), its last run, its next run (its rule as text, no clock time: jobclock.rs), its hover, and why its clock could not be read.
use super::doctors::{LANES, MOST};
use super::holds::{iso, At, Holds};
use super::jobclock::JobClock;
use super::jobclock::DAY;
use super::sessions::RunnerSession;
use super::settings::{JOBS, TIMERS};
use super::watchdog::Watchdog;
use super::when::When;
use super::Kept;
use crate::cmds::devhome::DevHome;
use crate::cmds::refactorfind::READ_STAMP;
use crate::watchdog::daily::{FINDER, FINDER_TRIED, SYSTEMS};
use crate::watchdog::trouble::CUT;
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
    let best =
        list.iter()
            .filter(|(_, n)| *n > 0)
            .fold(None, |acc: Option<&(String, usize)>, cur| match acc {
                Some(b) if b.1 >= cur.1 => Some(b),
                _ => Some(cur),
            });
    let count = match best {
        Some((lane, n)) => format!("{lane} {n} of {MOST} in 12 h"),
        None => "None in 12 h".into(),
    };
    let lanes = list
        .iter()
        .map(|(lane, n)| format!("{lane}: {n} of {MOST} in 12 h"));
    std::iter::once(count)
        .chain(lanes)
        .collect::<Vec<_>>()
        .join("\n")
}

/// Parses the YYYYMMDD-HHMMSS stamp at the start of an answer filename in local time
fn stamp(name: &str) -> Option<Timestamp> {
    let dt = DateTime::strptime("%Y%m%d-%H%M%S", name.get(..15)?).ok()?;
    Some(dt.to_zoned(TimeZone::system()).ok()?.timestamp())
}

/// When the newest `sessions/*-<label>.txt` began ("13:05", "yesterday 14:41"), or "not yet" when none exists
fn last_session(tools: &Path, label: &str, now: &Zoned) -> String {
    let suffix = format!("-{label}.txt");
    let newest = fs::read_dir(DevHome::of(&tools).join("sessions"))
        .ok()
        .into_iter()
        .flatten()
        .filter_map(|e| e.ok()?.file_name().into_string().ok())
        .filter(|n| n.ends_with(&suffix))
        .max();
    newest
        .as_deref()
        .and_then(stamp)
        .map(|t| When::said(t, now))
        .unwrap_or_else(|| "not yet".into())
}

fn from_clock(key: &str, name: &str, c: JobClock, session_runs: bool) -> Job {
    let running = c.running || session_runs;
    Job {
        key: key.into(),
        name: name.into(),
        state: if running {
            "Running".into()
        } else {
            "Idle".into()
        },
        running,
        last: c.last,
        next: c.next,
        tip: c.tip,
        why: c.why,
        paused: false,
    }
}

/// A row before its read has run
fn idle(key: &str, name: &str, next: &str, tip: String) -> Job {
    Job {
        key: key.into(),
        name: name.into(),
        state: "Idle".into(),
        running: false,
        last: "not yet".into(),
        next: next.into(),
        tip,
        why: None,
        paused: false,
    }
}

/// The eight jobs before a read has run
pub fn defaults() -> Vec<Job> {
    let claude = JOBS.iter().map(|&(key, name, _)| match key {
        "doctor" => idle(key, name, JobClock::event(key), doctors_tip(&[])),
        "triage" => idle(key, name, JobClock::event(key), String::new()),
        _ => idle(key, name, "at the next look", String::new()),
    });
    claude
        .chain(
            TIMERS
                .iter()
                .map(|&(key, name)| idle(key, name, "at the next look", String::new())),
        )
        .collect()
}

/// A job paused by you since `at`: its State says so and its next run waits for Resume. A time that could not be read is
/// left out here (the header's "not read" names it). Whether a session runs now stays as read: it finishes
fn held_job(job: Job, at: &At) -> Job {
    let state = match at {
        Ok(hm) => format!("Paused by you · {hm}"),
        Err(_) => "Paused by you".into(),
    };
    Job {
        paused: true,
        state,
        next: "on Resume".into(),
        ..job
    }
}

/// The seconds a state file says (when a job last started), none for no file, no number or 0
fn started(kept: &mut Kept, tools: &Path, file: &str) -> Option<Timestamp> {
    let seconds = kept
        .read(&DevHome::of(&tools).join("state").join(file))?
        .trim()
        .parse::<i64>()
        .ok()?;
    JobClock::stamp(seconds)
}

/// A timer's row (the release cut, the Windows and Linux check): its last start from the file the
/// watchdog or the tests job keeps, its next run its rule alone, running while its session runs
fn timer(
    kept: &mut Kept,
    tools: &Path,
    now: &Zoned,
    panes: &[(String, String)],
    key: &str,
    name: &str,
) -> Job {
    let (last, running) = match key {
        "release" => (
            started(kept, tools, ".watchdog-cut"),
            panes.iter().any(|(s, _)| s == CUT),
        ),
        "systems" => (
            started(kept, tools, ".watchdog-systems"),
            panes.iter().any(|(s, _)| s == SYSTEMS),
        ),
        _ => {
            let job = kept.json(&DevHome::of(&tools).join("state/tests-job.json"));
            let last = job
                .as_ref()
                .and_then(|j| j["since"].as_str())
                .and_then(|t| iso(t));
            (last, job.is_some_and(|j| j["state"] == "running")) // its tmux session never ends: the suite running is the state
        }
    };
    let next = JobClock::event(key).to_string(); // its own rule starts it
    let last = last.map_or("not yet".to_string(), |t| {
        JobClock::seen(t.as_second(), now)
    });
    Job {
        state: if running {
            "Running".into()
        } else {
            "Idle".into()
        },
        running,
        last,
        next,
        ..idle(key, name, "", String::new())
    }
}

/// The Refactor finder's row: its last start from the file the watchdog keeps, its next one a day later (the rule after it), its
/// hover the last weekly model read; running while its tmux session or a runner session of its label runs
fn finder(
    kept: &mut Kept,
    tools: &Path,
    now: &Zoned,
    panes: &[(String, String)],
    session_runs: bool,
) -> Job {
    let last = started(kept, tools, FINDER_TRIED);
    let event = JobClock::event("finder");
    let next = match last
        .and_then(|t| Timestamp::from_second(t.as_second() + DAY).ok())
        .filter(|t| *t > now.timestamp())
    {
        Some(due) => format!("{} · {event}", When::said(due, now)),
        None => format!("at the next look · {event}"),
    };
    let tip = match started(kept, tools, READ_STAMP) {
        Some(t) => format!("Last model read: {}.", JobClock::seen(t.as_second(), now)),
        None => "Last model read: none yet.".to_string(),
    };
    let running = session_runs || panes.iter().any(|(s, _)| s == FINDER);
    Job {
        state: if running {
            "Running".into()
        } else {
            "Idle".into()
        },
        running,
        last: last.map_or("not yet".to_string(), |t| {
            JobClock::seen(t.as_second(), now)
        }),
        ..idle("finder", "Refactor finder", &next, tip)
    }
}

/// The eight jobs in `JOBS` then `TIMERS` order; `held`: the pauses
pub fn read(
    kept: &mut Kept,
    tools: &Path,
    now: &Zoned,
    panes: &[(String, String)],
    dog: &Watchdog,
    sessions: &[RunnerSession],
    held: &Holds,
) -> Vec<Job> {
    let claude = JOBS.iter().map(|&(key, name, _)| {
        let session_runs = sessions.iter().any(|s| s.label == key);
        match key {
            "groom" => from_clock(
                key,
                name,
                JobClock::groom(kept, tools, now, panes),
                session_runs,
            ),
            "docsweep" => from_clock(
                key,
                name,
                JobClock::docs_sweep(kept, tools, now, panes),
                session_runs,
            ),
            "finder" => finder(kept, tools, now, panes, session_runs),
            _ => Job {
                state: if session_runs {
                    "Running".into()
                } else {
                    "Idle".into()
                },
                running: session_runs,
                last: last_session(tools, key, now),
                ..idle(
                    key,
                    name,
                    JobClock::event(key),
                    if key == "doctor" {
                        doctors_tip(&dog.each)
                    } else {
                        String::new()
                    },
                )
            },
        }
    });
    let claude: Vec<Job> = claude.collect();
    let timers: Vec<Job> = TIMERS
        .iter()
        .map(|&(key, name)| timer(kept, tools, now, panes, key, name))
        .collect();
    claude
        .into_iter()
        .chain(timers)
        .map(|job| match held.job_paused(&job.key) {
            Some(at) => held_job(job, at),
            None => job,
        })
        .collect()
}
