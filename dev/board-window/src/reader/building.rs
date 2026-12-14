use super::lanes::{is_start, stamp_at, start_item};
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
    let start = lines.iter().rev().find(|l| is_start(l))?;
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

fn build_result(l: &str) -> bool {
    let Some((_, rest)) = l.split_once("build session: ") else {
        return false;
    };
    [
        "READY",
        "PARKED",
        "FAILED",
        "no result",
        "timed out",
        "stopped",
    ]
    .iter()
    .any(|w| rest.starts_with(w))
}

pub fn open_start(lines: &[String]) -> Option<usize> {
    let at = lines.iter().rposition(|l| is_start(l))?;
    let ends = |l: &String| {
        build_result(l)
            || [
                "plan session:",
                "  parked",
                "stopp",
                "no progress",
                "pushed ",
                " parses",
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
    Some(since(start_item(&lines[at]), stamp_at(&lines[at]), now))
}

pub fn since(item: String, start: Option<Timestamp>, now: Timestamp) -> Building {
    let ran = start.map_or(0, |t| {
        u64::try_from(now.as_second() - t.as_second()).unwrap_or(0) / 60
    });
    Building {
        item,
        minutes: ran,
        seconds: ran * 60,
        ran,
        stage: Session::Build,
        label: "build".into(),
        pid: String::new(),
        cost: Err("no session seen".into()),
        note: String::new(),
    }
}

pub fn holds_open(lines: &[String]) -> bool {
    lines
        .iter()
        .rposition(|l| l.contains("  holds: "))
        .is_some_and(|at| !lines[at + 1..].iter().any(|l| l.contains("goes on: ")))
}

pub fn held_item(lines: &[String]) -> Option<(String, Timestamp, String)> {
    let at = lines.iter().rposition(|l| is_start(l))?;
    let after = &lines[at + 1..];
    let ends = ["pushed ", "  parked", "stopp", "no progress"];
    let pipelined = lines[at].contains("(while the item before is tested)");
    let closing = after
        .iter()
        .filter(|l| ends.iter().any(|w| l.contains(w)))
        .count();
    if closing > usize::from(pipelined) {
        return None;
    }
    let item = start_item(&lines[at]);
    Some((item, stamp_at(&lines[at])?, next_step(after)))
}

fn next_step(after: &[String]) -> String {
    let session = after.iter().rfind(|l| l.contains(" session: "));
    let said = |l: &str, what: &str| l.split_once(what).map(|(_, rest)| rest.to_string());
    let found = session.and_then(|l| {
        if let Some(rest) = said(l, "review session: READY ") {
            let n: u32 = rest.split_whitespace().next()?.parse().ok()?;
            return (n > 0).then(|| format!("fix of {n} review finds"));
        }
        if l.contains("build session: READY") || l.contains("fix session: READY") {
            return Some("review".to_string());
        }
        l.contains("plan session: READY")
            .then(|| "build".to_string())
    });
    found.unwrap_or_else(|| "next step".into())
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

#[cfg(test)]
#[path = "tests/building.rs"]
mod tests;
