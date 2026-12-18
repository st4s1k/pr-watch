use super::look::Look;
use crate::cmds::devhome::DevHome;
use crate::control::worker::tools_flight;
use crate::loops::passworld::NEW_CODE;
use crate::reader::lanes::{self, stamp_at, NotApplied};
use crate::reader::releases::{self, Release};
use crate::reader::tools::{self, Record};
use crate::reader::{ship::ShipTimes, stuck, Kept, Moment};
use crate::ship::cicheck::{CiUnavailable, UNAVAILABLE_FILE, UNAVAILABLE_LIMIT};
use crate::{snapshot::Snapshot, Error};
use serde_json::Value;
use std::path::Path;

const WATCHDOG_RESTART_GRACE_SECS: i64 = 180;

pub struct Extra {
    pub released: Vec<Release>,
    pub settled: Vec<String>,
    pub failing: Vec<(String, String)>,
    pub not_applied: Vec<NotApplied>,
    pub cloud_blocked: Vec<NotApplied>,
    pub ci_unavailable: Option<CiUnavailable>,
    pub last: String,
    waiting: Vec<(&'static str, Option<String>)>,
    pub watchdog_since: Vec<String>,
    pub watchdog_restarting: bool,
    pub tools_record: Result<Option<Record>, Error>,
    pub bad: Vec<String>,
}

impl Extra {
    pub fn waiting_for(&self, key: &str) -> Option<&str> {
        self.waiting.iter().find(|(k, _)| *k == key)?.1.as_deref()
    }

    pub fn read(
        kept: &mut Kept,
        tools: &Path,
        at: &Moment,
        log: &[String],
        look: &Look,
        r: &Value,
    ) -> Extra {
        let apart = lanes::split(log);
        let lines = |key: &str| {
            apart
                .iter()
                .find(|(k, _)| *k == key)
                .map_or(&[][..], |(_, l)| l.as_slice())
        };
        let own = lines("queue");
        let (released, bad) = releases::since(tools, log, look.from, look.today, &at.zoned);
        let after = |l: &String| stamp_at(l).is_some_and(|t| t > look.start);
        let settled = own
            .iter()
            .filter(|l| after(l) && (l.contains("  parked \"") || l.contains("  flaky: ")))
            .map(|l| l.get(16..).unwrap_or("").trim().to_string())
            .collect();
        let watchdog_since = log
            .iter()
            .filter(|l| l.contains(" watchdog: ") && after(l))
            .map(|l| {
                let text = l.get(11..).unwrap_or("");
                format!(
                    "{} ({})",
                    text.split_once("watchdog: ").map_or("", |(_, rest)| rest),
                    l.get(11..16).unwrap_or("")
                )
            })
            .collect();
        let building = |key: &str| Snapshot::runner_of(r, key).is_ok_and(|x| x.building.is_some());
        let waiting = ["queue", "bugs", "testfix", "refactor"]
            .into_iter()
            .map(|key| (key, ShipTimes(lines(key)).built_waiting(building(key), "")))
            .collect();
        Extra {
            released,
            settled,
            failing: stuck::failing(own),
            not_applied: lanes::not_applied(log, at.zoned.timestamp()),
            cloud_blocked: lanes::cloud_blocked(log, at.zoned.timestamp()),
            ci_unavailable: kept
                .read(&DevHome::of(tools).join("state").join(UNAVAILABLE_FILE))
                .and_then(|raw| serde_json::from_str::<CiUnavailable>(&raw).ok())
                .filter(|u| u.streak >= UNAVAILABLE_LIMIT),
            last: own
                .last()
                .map_or(String::new(), |l| l.get(11..).unwrap_or("").to_string()),
            waiting,
            watchdog_since,
            watchdog_restarting: watchdog_restarting(log, at.zoned.timestamp()),
            tools_record: tools::record(kept, &DevHome::of(tools).join("state"), &tools_flight(1)),
            bad,
        }
    }
}

fn watchdog_restarting(log: &[String], now: jiff::Timestamp) -> bool {
    log.iter()
        .rfind(|l| l.contains(" watchdog: "))
        .filter(|l| l.contains(NEW_CODE))
        .and_then(|l| stamp_at(l))
        .is_some_and(|at| {
            (0..=WATCHDOG_RESTART_GRACE_SECS).contains(&(now.as_second() - at.as_second()))
        })
}
