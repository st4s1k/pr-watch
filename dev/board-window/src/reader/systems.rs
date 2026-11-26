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
    #[serde(default)]
    pub at: Option<i64>,
}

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
                Some(red) => red.at = at,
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
