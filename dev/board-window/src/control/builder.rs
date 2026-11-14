// Builder n of a build lane: its names by one rule. Builder 1 keeps the lane's own names; builder n (2 or more) adds n.
// The count is `<lane>.builders` in state/sessions.json (1 when it says nothing).
use super::tag_of;
use crate::reader::doctors::{LANES, RUNNERS};
use serde_json::Value;
use std::collections::BTreeSet;
use std::sync::Mutex;

/// The lanes that run builders (their LANES ids; the tools runner has its own loop, one builder)
pub(crate) const BUILD_LANES: [&str; 4] = ["app", "bugs", "tests", "refactor"];

/// How many builders a lane has: `<lane>.builders` in sessions.json when it is a number of 1 or more, else 1
pub(crate) fn builders_of(sessions: &str, lane: &str) -> u32 {
    let n = serde_json::from_str::<Value>(sessions).ok().and_then(|j| j.get(lane)?.get("builders")?.as_u64());
    n.filter(|n| *n >= 1).map_or(1, |n| n.min(u32::MAX as u64) as u32)
}

static NAMES: Mutex<BTreeSet<&'static str>> = Mutex::new(BTreeSet::new());

/// A name that lives for the whole run, the same one each time it is asked (the watched lanes hold `&'static str`s; one string
/// is kept per builder name ever seen, never one per look)
pub(crate) fn kept(name: String) -> &'static str {
    let mut names = NAMES.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(known) = names.get(name.as_str()) {
        return known;
    }
    let leaked: &'static str = Box::leak(name.into_boxed_str());
    names.insert(leaked);
    leaked
}

/// What queue.log and the board call builder n of a lane: "builder 3 of the bug runner"
pub(crate) fn name(lane_name: &str, n: u32) -> String {
    format!("builder {n} of {lane_name}")
}

/// Builder n's tmux session
pub(crate) fn tmux(lane_tmux: &str, n: u32) -> String {
    if n < 2 { lane_tmux.to_string() } else { format!("{lane_tmux}-{n}") }
}

/// Builder n's tag in queue.log
pub(crate) fn tag(state: &str, n: u32) -> String {
    if n < 2 { tag_of(state) } else { format!("[{state} {n}] ") }
}

/// Builder n's mark name in the state files (`own`: the lane's)
pub(crate) fn marks(own: &str, state: &str, n: u32) -> String {
    if n < 2 { own.to_string() } else { format!("{state}{n}") }
}

/// Builder n's build and fix folders, for n of 2 or more (builder 1 keeps the lane's own)
pub(crate) fn folders(dev: &str, n: u32) -> (String, String) {
    (format!("{dev}-{n}"), format!("{dev}-{n}-fix"))
}

/// The lane row and builder number of a runner's tmux session: the exact tmux of a runner is builder 1; `<tmux>-<n>`, n of 2
/// or more, is builder n of a build lane. Whole names only (pr-watch-testfix is no suffix of pr-watch-tests)
pub(crate) fn of_tmux(name: &str) -> Option<(&'static (&'static str, &'static str, &'static str, &'static str, &'static str, &'static str), u32)> {
    if let Some(row) = LANES.iter().take(RUNNERS).find(|l| l.4 == name) {
        return Some((row, 1));
    }
    LANES.iter().take(RUNNERS).filter(|l| BUILD_LANES.contains(&l.0)).find_map(|row| {
        let digits = name.strip_prefix(row.4)?.strip_prefix('-')?;
        let n = digits.parse::<u32>().ok().filter(|n| *n >= 2 && digits.bytes().all(|b| b.is_ascii_digit()))?;
        Some((row, n))
    })
}

#[cfg(test)]
#[path = "tests/builder.rs"]
mod tests;
