// What a runner builds (the read in Rust, part 5): its build or plan session, the item its last "start:" line names, how
// long the session has run and how long since that line, and what the session cost so far. It was building() in
// devboard/hooks/reader/building.ts; the session comes from sessions.rs (part 4), which
// already tells each runner's sessions apart by their tmux tree.
use super::lanes::{stamp_at, start_item};
use super::procs::Proc;
use super::sessions::{Cost, RunnerSession};
use jiff::Timestamp;
use serde::{Deserialize, Serialize};

/// What the session is: a runner plans an item before it builds it
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq)]
pub enum Session {
    Plan,
    Build,
}

/// The item a runner builds now and its session
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Building {
    pub item: String,
    /// How long the session has run
    pub minutes: u64,
    pub seconds: u64,
    /// How long since the item's "start:" line, in minutes
    pub ran: u64,
    pub stage: Session,
    pub label: String,
    pub pid: String,
    /// What the session cost so far, or why that is not known
    pub cost: Result<Cost, String>,
    /// The session's last words, from its own transcript (else the live log's last note); "" when it has said none
    #[serde(default)]
    pub note: String,
}

/// The build or plan session of the runner whose lane is `lane` ("" for the feature runner) and the item of the runner's
/// last "start:" line in `lines`; none when no such session runs, or the runner has started nothing
pub fn of(
    lane: &str,
    sessions: &[RunnerSession],
    lines: &[String],
    table: &[Proc],
    now: Timestamp,
) -> Option<Building> {
    let start = lines.iter().rev().find(|l| l.contains(" start: "))?;
    let s = sessions
        .iter()
        .find(|s| s.lane == lane && matches!(s.label.as_str(), "build" | "plan" | "review"))?; // the review after a build is the item still being built
    let seconds = table
        .iter()
        .find(|p| p.pid == s.pid)
        .map_or(s.minutes * 60, |p| p.secs);
    let ran = stamp_at(start).map_or(0, |at| {
        u64::try_from(now.as_second() - at.as_second()).unwrap_or(0) / 60
    });
    let stage = if s.label == "plan" {
        Session::Plan
    } else {
        Session::Build
    };
    Some(Building {
        item: start_item(start),
        minutes: s.minutes,
        seconds,
        ran,
        stage,
        label: s.label.clone(),
        pid: s.pid.clone(),
        cost: s.cost.clone(),
        note: String::new(),
    })
}

/// The index of the runner's last "start:" line in `lines` while no line after it ends it (a build session result, a park, a stop,
/// no progress, a push): the item is being built. One judge for the card and for queuedir
pub fn open_start(lines: &[String]) -> Option<usize> {
    let at = lines.iter().rposition(|l| l.contains(" start: "))?;
    let ends = |l: &String| {
        [
            "build session:",
            "plan session:",
            "  parked",
            "stopp",
            "no progress",
            "pushed ",
        ]
        .iter()
        .any(|w| l.contains(w))
    };
    if lines[at + 1..].iter().any(ends) {
        None
    } else {
        Some(at)
    }
}

/// A build with no session to see (the Refactor runner's builds, found in no tmux tree): the item of the runner's last "start:" line
/// while no line after it ends it (a build session result, a park, a stop, no progress). Only for a runner that is alive
pub fn started(lines: &[String], now: Timestamp) -> Option<Building> {
    let at = open_start(lines)?;
    let ran = stamp_at(&lines[at]).map_or(0, |t| {
        u64::try_from(now.as_second() - t.as_second()).unwrap_or(0) / 60
    });
    Some(Building {
        item: start_item(&lines[at]),
        minutes: ran,
        seconds: ran * 60,
        ran,
        stage: Session::Build,
        label: "build".into(),
        pid: String::new(),
        cost: Err("no session seen".into()),
        note: String::new(),
    })
}

/// The last note in the live log (state/live.log, its last megabyte): each step of the running sessions, a note among them; "" when
/// it has none. For a build whose transcript is not there, when only one session writes the log
pub fn live_note(state: &std::path::Path) -> String {
    use std::io::{Read, Seek, SeekFrom};
    let Ok(mut file) = std::fs::File::open(state.join("live.log")) else {
        return String::new();
    };
    let size = file.metadata().map_or(0, |m| m.len());
    let mut bytes = Vec::new();
    if file
        .seek(SeekFrom::Start(size.saturating_sub(1_000_000)))
        .is_err()
        || file.read_to_end(&mut bytes).is_err()
    {
        return String::new();
    }
    let text = String::from_utf8_lossy(&bytes);
    let note = text
        .lines()
        .rev()
        .find(|l| l.chars().take(12).collect::<String>().contains(" note "));
    note.map_or(String::new(), |l| {
        l.chars().skip(12).collect::<String>().trim().to_string()
    })
}
