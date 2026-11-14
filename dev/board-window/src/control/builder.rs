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
mod tests {
    use super::*;

    #[test]
    fn kept_gives_one_name_once() {
        assert!(std::ptr::eq(kept("a-2".into()), kept("a-2".into())));
        assert_eq!(name("the bug runner", 3), "builder 3 of the bug runner");
    }

    #[test]
    fn builders_of_reads_any_lane() {
        let j = r#"{"bugs":{"builders":3}}"#;
        assert_eq!((builders_of(j, "bugs"), builders_of(j, "app")), (3, 1));
        for bad in [r#"{"bugs":{"builders":0}}"#, r#"{"bugs":{"builders":"x"}}"#, "not json", ""] {
            assert_eq!(builders_of(bad, "bugs"), 1, "{bad}");
        }
    }

    #[test]
    fn one_rule_names_builder_n() {
        assert_eq!(tmux("pr-watch-refactor", 2), "pr-watch-refactor-2");
        assert_eq!(tag("refactor", 2), "[refactor 2] ");
        assert_eq!(marks("refactor", "refactor", 2), "refactor2");
        assert_eq!(folders("refactor", 2), ("refactor-2".to_string(), "refactor-2-fix".to_string()));
        assert_eq!(tmux("pr-watch-queue", 3), "pr-watch-queue-3");
        assert_eq!(tag("queue", 3), "[queue 3] ");
        assert_eq!(marks("", "queue", 3), "queue3");
        assert_eq!(folders("dev", 3), ("dev-3".to_string(), "dev-3-fix".to_string()));
        for (name, lane, n) in [("pr-watch-refactor-2", "refactor", 2), ("pr-watch-queue-3", "app", 3), ("pr-watch-bugs", "bugs", 1)] {
            let (row, got) = of_tmux(name).unwrap();
            assert_eq!((row.0, got), (lane, n), "{name}");
        }
        assert!(of_tmux("pr-watch-testfix").is_some_and(|(row, n)| row.0 == "tests" && n == 1));
        assert!(of_tmux("pr-watch-tests-2").is_none());
        assert!(of_tmux("pr-watch-tools-runner-2").is_none());
        assert!(of_tmux("pr-watch-bugs-1").is_none());
    }
}
