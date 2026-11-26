use super::lanes::{stamp_at, start_item};
use super::procs::Proc;
use super::sessions::{Cost, RunnerSession};
use jiff::Timestamp;
use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq)]
pub enum Session {
    Plan,
    Build,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Building {
    pub item: String,
    pub minutes: u64,
    pub seconds: u64,
    pub ran: u64,
    pub stage: Session,
    pub label: String,
    pub pid: String,
    pub cost: Result<Cost, String>,
    #[serde(default)]
    pub note: String,
}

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
        .find(|s| s.lane == lane && matches!(s.label.as_str(), "build" | "plan" | "review"))?;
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
