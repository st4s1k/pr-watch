use super::tag_of;
use crate::reader::doctors::{LANES, RUNNERS};
use serde_json::Value;
use std::collections::BTreeSet;
use std::sync::Mutex;

pub(crate) const BUILD_LANES: [&str; 5] = ["app", "bugs", "tests", "tools", "refactor"];

pub(crate) type LaneRow = (
    &'static str,
    &'static str,
    &'static str,
    &'static str,
    &'static str,
    &'static str,
);

pub(crate) fn tools_flight(n: u32) -> String {
    if n < 2 {
        "tools-flight.json".to_string()
    } else {
        format!("tools-flight-{n}.json")
    }
}

pub(crate) fn standing_tools(n: u32) -> String {
    if n < 2 {
        "standing-tools.json".to_string()
    } else {
        format!("standing-tools{n}.json")
    }
}

static NAMES: Mutex<BTreeSet<&'static str>> = Mutex::new(BTreeSet::new());

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct LaneWorker {
    pub(crate) row: &'static LaneRow,
    pub(crate) n: u32,
}

impl LaneWorker {
    pub(crate) fn workers_of(sessions: &str, lane: &str) -> u32 {
        Self::count(
            serde_json::from_str::<Value>(sessions)
                .ok()
                .as_ref()
                .and_then(|j| j.get(lane)),
        )
    }

    pub(crate) fn count(lane: Option<&Value>) -> u32 {
        let n = lane.and_then(|l| l.get("workers")?.as_u64());
        n.filter(|n| *n >= 1)
            .map_or(1, |n| u32::try_from(n).unwrap_or(u32::MAX))
    }

    pub(crate) fn kept(name: String) -> &'static str {
        let mut names = NAMES
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if let Some(known) = names.get(name.as_str()) {
            return known;
        }
        let leaked: &'static str = Box::leak(name.into_boxed_str());
        names.insert(leaked);
        leaked
    }

    pub(crate) fn name(lane_name: &str, n: u32) -> String {
        format!("worker {n} of {lane_name}")
    }

    pub(crate) fn tmux(lane_tmux: &str, n: u32) -> String {
        if n < 2 {
            lane_tmux.to_string()
        } else {
            format!("{lane_tmux}-{n}")
        }
    }

    pub(crate) fn tag(state: &str, n: u32) -> String {
        if n < 2 {
            tag_of(state)
        } else {
            format!("[{state} {n}] ")
        }
    }

    pub(crate) fn marks(own: &str, state: &str, n: u32) -> String {
        if n < 2 {
            own.to_string()
        } else {
            format!("{state}{n}")
        }
    }

    pub(crate) fn folders(dev: &str, n: u32) -> (String, String) {
        (format!("{dev}-{n}"), format!("{dev}-{n}-fix"))
    }

    pub(crate) fn of_tmux(name: &str) -> Option<LaneWorker> {
        if let Some(row) = LANES.iter().take(RUNNERS).find(|l| l.4 == name) {
            return Some(LaneWorker { row, n: 1 });
        }
        LANES
            .iter()
            .take(RUNNERS)
            .filter(|l| BUILD_LANES.contains(&l.0))
            .find_map(|row| {
                let digits = name.strip_prefix(row.4)?.strip_prefix('-')?;
                let n = digits
                    .parse::<u32>()
                    .ok()
                    .filter(|n| *n >= 2 && digits.bytes().all(|b| b.is_ascii_digit()))?;
                Some(LaneWorker { row, n })
            })
    }

    pub(crate) fn present(sessions: &str, panes: &[(String, String)]) -> Vec<LaneWorker> {
        let mut all = Vec::new();
        for r in LANES
            .iter()
            .take(RUNNERS)
            .filter(|r| BUILD_LANES.contains(&r.0))
        {
            let count = Self::workers_of(sessions, r.0);
            let mut ns: Vec<u32> = (2..=count).collect();
            ns.extend(
                panes
                    .iter()
                    .filter_map(|(tmux, _)| Self::of_tmux(tmux))
                    .filter(|b| b.row.0 == r.0 && b.n > count)
                    .map(|b| b.n),
            );
            ns.sort_unstable();
            ns.dedup();
            all.extend(ns.into_iter().map(|n| LaneWorker { row: r, n }));
        }
        all
    }

    pub(crate) fn key(&self) -> &'static str {
        Self::kept(Self::marks("", self.row.1, self.n))
    }

    pub(crate) fn of_key(key: &str) -> Option<LaneWorker> {
        let state = key.trim_end_matches(|c: char| c.is_ascii_digit());
        let n = key[state.len()..].parse::<u32>().ok().filter(|n| *n >= 2)?;
        let row = LANES
            .iter()
            .take(RUNNERS)
            .find(|r| r.1 == state && BUILD_LANES.contains(&r.0))?;
        Some(LaneWorker { row, n })
    }
}

#[cfg(test)]
#[path = "tests/worker.rs"]
mod tests;
