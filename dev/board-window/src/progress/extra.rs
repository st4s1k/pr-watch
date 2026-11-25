// What only /progress prints, read from the files the window's read is made of (the TypeScript reader's progress.ts read(), the
// part of it the window did not make): the releases since the look, what shipped past a flaky test or was parked since it, the
// tests that failed since the last good suite, the items a runner could not queue, the item built and next to ship, the
// feature runner's last line, the watchdog's lines since the look and the tools runner's item in flight.
use super::look::Look;
use crate::cmds::devhome::DevHome;
use crate::reader::lanes::{self, stamp_at, NotApplied};
use crate::reader::releases::{self, Release};
use crate::reader::tools::{self, Record};
use crate::reader::{ship::ShipTimes, stuck, Kept, Moment};
use crate::{read, Error};
use serde_json::Value;
use std::path::Path;

pub struct Extra {
    pub released: Vec<Release>,
    /// Lines of the feature runner since the look that parked an item or let a flaky test pass
    pub settled: Vec<String>,
    /// Each test that failed after the last suite that passed, a push or a park, with the latest words kept
    pub failing: Vec<(String, String)>,
    pub not_applied: Vec<NotApplied>,
    /// The feature runner's last line, its date taken off
    pub last: String,
    waiting: Vec<(&'static str, Option<String>)>,
    /// The watchdog's lines since the look: "<what it said> (11:10)"
    pub watchdog_since: Vec<String>,
    /// The tools runner's item in flight (state/tools-flight.json), none once it is done
    pub tools_record: Result<Option<Record>, Error>,
    /// What git could not say of the releases
    pub bad: Vec<String>,
}

impl Extra {
    /// The item a runner built and has not shipped yet, while it builds nothing
    pub fn waiting_for(&self, key: &str) -> Option<&str> {
        self.waiting.iter().find(|(k, _)| *k == key)?.1.as_deref()
    }

    /// The extra: `read` is the overlay's read (what each runner builds), `log` queue.log's lines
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
        let building = |key: &str| {
            read::runner(r, key)
                .ok()
                .is_some_and(|x| x.building.is_some())
        };
        let waiting = ["queue", "bugs", "testfix", "refactor"]
            .into_iter()
            .map(|key| (key, ShipTimes(lines(key)).built_waiting(building(key), "")))
            .collect();
        Extra {
            released,
            settled,
            failing: stuck::failing(own),
            not_applied: lanes::not_applied(log, at.zoned.timestamp()),
            last: own
                .last()
                .map_or(String::new(), |l| l.get(11..).unwrap_or("").to_string()),
            waiting,
            watchdog_since,
            tools_record: tools::record(kept, &DevHome::of(&tools).join("state")),
            bad,
        }
    }
}
