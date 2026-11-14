// The lanes the watchdog watches (the maintainer, 2026-10-08, on a rule limited to unsticking runners: "too narrow of a
// rule"): the five runners, the tests job, the errors loop and the health loop, then the build lanes' builders 2..n. Each
// has its tmux session and its own lines in queue.log. It was devboard/hooks/reader/watchlanes.ts.
use crate::control::builder::{builders_of, kept, marks, name, of_tmux, tmux, BUILD_LANES};
use crate::reader::doctors::{LANES as ROWS, RUNNERS};
use crate::reader::lanes::watched;

/// One watched lane. `key`: its marks' file (state/lane-<key>.json); `name`: as queue.log names it ("the bug runner"); `runner`:
/// it stops with a word of its own, else it is a loop; `pause`: the state name its own Pause goes by (a runner, the tests job)
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Lane {
    pub key: &'static str,
    pub name: &'static str,
    pub tmux: &'static str,
    pub runner: bool,
    pub pause: Option<&'static str>,
}

/// A step by hand, which a runner's stop waits for (a pattern for pgrep -f): the program running push, fix or park (the
/// watchdog's own cut is one). Its ship is none: every loop ships with it. A Claude session whose prompt names such a step is none (2026-10-09: a doctor's prompt held the watchdog back while it ran)
pub const HAND: &str = r"^[^ ]*/target/release/prw-dev run (push|fix|park)( |$)";

/// Every watched lane, in the order a look takes them
pub fn lanes() -> Vec<Lane> {
    let row = |(i, r): (usize, &(&'static str, &'static str, &'static str, &'static str, &'static str, &'static str))| Lane {
        key: r.2,
        name: r.3,
        tmux: r.4,
        runner: i < RUNNERS,
        pause: (i <= RUNNERS).then_some(r.1), // the runners, and the tests job after them
    };
    ROWS.iter().enumerate().map(row).collect()
}

/// The build lanes' builders 2 up: as many as `sessions` (state/sessions.json) says, and any builder over that count among
/// the tmux `panes` already seen (it ends after its item, and is watched till then)
pub fn builders(sessions: &str, panes: &[(String, String)]) -> Vec<Lane> {
    let mut all = Vec::new();
    for r in ROWS.iter().take(RUNNERS).filter(|r| BUILD_LANES.contains(&r.0)) {
        let count = builders_of(sessions, r.0);
        let mut ns: Vec<u32> = (2..=count).collect();
        ns.extend(panes.iter().filter_map(|(tmux, _)| of_tmux(tmux)).filter(|(row, n)| row.0 == r.0 && *n > count).map(|(_, n)| n));
        ns.sort_unstable();
        ns.dedup();
        all.extend(ns.into_iter().map(|n| Lane { key: kept(marks("", r.1, n)), name: kept(name(r.3, n)), tmux: kept(tmux(r.4, n)), runner: true, pause: Some(r.1) }));
    }
    all
}

/// The lane by its key
pub fn lane(key: &str) -> Option<Lane> {
    lanes().into_iter().find(|l| l.key == key)
}

/// A lane the watchdog leaves to you: a runner paused by either Pause (`top`: the header's), the tests job by its own only
/// (under the top one its suite still runs to its end)
pub fn left_to_you(l: &Lane, top: bool, own: bool) -> bool {
    l.pause.is_some() && ((l.runner && top) || own)
}

/// Each lane's own lines (its tag taken off), by its key; the health loop writes none
pub fn lane_lines(log: &[String]) -> Vec<(&'static str, Vec<String>)> {
    watched(log).into_iter().map(|(key, lines)| (if key == "queue" { "runner" } else { key }, lines)).collect()
}

/// That lane's lines among `own` (`lane_lines`'s)
pub fn lines_of<'a>(own: &'a [(&'static str, Vec<String>)], key: &str) -> &'a [String] {
    own.iter().find(|(k, _)| *k == key).map_or(&[], |(_, lines)| lines.as_slice())
}
