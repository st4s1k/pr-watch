// What a runner builds (the read in Rust, part 5): its build or plan session, the item its last "start:" line names, how
// long the session has run and how long since that line, and what the session cost so far. Twin of building() in
// devboard/hooks/reader/building.ts, which /progress still uses; the session comes from sessions.rs (part 4), which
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
}

/// The build or plan session of the runner whose lane is `lane` ("" for the feature runner) and the item of the runner's
/// last "start:" line in `lines`; none when no such session runs, or the runner has started nothing
pub fn of(lane: &str, sessions: &[RunnerSession], lines: &[String], table: &[Proc], now: Timestamp) -> Option<Building> {
    let start = lines.iter().rev().find(|l| l.contains(" start: "))?;
    let s = sessions.iter().find(|s| s.lane == lane && matches!(s.label.as_str(), "build" | "plan"))?;
    let seconds = table.iter().find(|p| p.pid == s.pid).map_or(s.minutes * 60, |p| p.secs);
    let ran = stamp_at(start).map_or(0, |at| u64::try_from(now.as_second() - at.as_second()).unwrap_or(0) / 60);
    let stage = if s.label == "plan" { Session::Plan } else { Session::Build };
    Some(Building { item: start_item(start), minutes: s.minutes, seconds, ran, stage, label: s.label.clone(), pid: s.pid.clone(), cost: s.cost.clone() })
}
