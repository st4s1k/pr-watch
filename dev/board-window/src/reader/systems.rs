// A system the check of the three systems found red on main's head, read from queue.log's lines of the last day:
// "[refactor] systems abc1234: fails on windows, linux" (src/cmds/systemsday.rs, once a sha); it was devboard/hooks/reader/
// redsystems.ts (the read in Rust, part 11). The maintainer, 2026-10-29: "I wanna see as much progress as possible on mac
// first": news for the Notifications card, no fix item queued. One row for each system and sha, however many lines say it.
use super::jobclock::DAY;
use super::lanes::{stamp_at, text};
use jiff::Zoned;
use regex::Regex;
use serde::{Deserialize, Serialize};
use std::sync::LazyLock;

static RED: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^(?:\[\w+\] )?systems (\w{7}): fails on (.+)$").expect("a fixed pattern")
});

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct RedSystem {
    pub system: String,
    pub sha: String,
    /// Seconds since 1970: the newest queue.log line that says it
    #[serde(default)]
    pub at: Option<i64>,
}

/// The red systems of the last 24 hours, in the order the lines tell them
pub fn read(log: &[String], now: &Zoned) -> Vec<RedSystem> {
    let since = now.timestamp().as_second() - DAY;
    let mut out: Vec<RedSystem> = vec![];
    for line in log {
        let Some(stamp) = stamp_at(line).filter(|at| at.as_second() > since) else {
            continue;
        };
        let Some(m) = RED.captures(text(line)) else {
            continue;
        };
        let at = Some(stamp.as_second());
        for system in m[2].split(", ") {
            match out.iter_mut().find(|r| r.system == system && r.sha == m[1]) {
                Some(red) => red.at = at, // a later line for the same pair: its time wins
                None => out.push(RedSystem {
                    system: system.to_string(),
                    sha: m[1].to_string(),
                    at,
                }),
            }
        }
    }
    out
}
