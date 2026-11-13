// What only /progress prints, read from the files the window's read is made of (the TypeScript reader's progress.ts read(), the
// part of it the window did not make): the releases since the look, what shipped past a flaky test or was parked since it, the
// tests that failed since the last good suite, the inbox files a runner could not apply, the item built and next to ship, the
// feature runner's last line, the watchdog's lines since the look, the inbox's titles and the tools runner's item in flight.
use crate::reader::lanes::{self, stamp_at, NotApplied};
use crate::reader::releases::{self, Release};
use crate::reader::tools::{self, Record};
use crate::reader::{holds::iso, ship, stuck, Kept, Moment};
use crate::{read, Error};
use jiff::{SignedDuration, Timestamp, Zoned};
use serde_json::Value;
use std::path::Path;

/// When "since the last look" begins, and from when Released is told
pub struct Look {
    /// --all (12 h ago), --since, the look kept in state/.progress-seen, else 2 h ago
    pub start: Timestamp,
    /// Released is today's, from midnight: /progress with no --since and no --all (the window's read counts since the look)
    pub today: bool,
    pub from: Timestamp,
}

/// The look for these flags at `now`; `seen`: the text of state/.progress-seen
pub fn look(seen: Option<&str>, all: bool, since: Option<&str>, json: bool, now: &Zoned) -> Look {
    let ago = |hours: i64| now.timestamp() - SignedDuration::from_hours(hours);
    let start = if all {
        ago(12)
    } else {
        since.and_then(iso).or_else(|| seen.and_then(iso)).unwrap_or_else(|| ago(2))
    };
    let today = !(json || since.is_some() || all);
    let from = if today { now.start_of_day().map_or(start, |d| d.timestamp()) } else { start };
    Look { start, today, from }
}

/// What /progress says of where Released is told from: "today", "since 08:00", "since yesterday 22:00"
pub fn from_words(look: &Look, now: &Zoned) -> String {
    if look.today { "today".into() } else { format!("since {}", crate::reader::when::said(look.from, now)) }
}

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
    inbox: Vec<(&'static str, Vec<String>)>,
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

    /// How many files wait in a runner's inbox
    pub fn inbox_of(&self, key: &str) -> usize {
        self.inbox.iter().find(|(k, _)| *k == key).map_or(0, |(_, titles)| titles.len())
    }
}

/// The titles of the *.item files of a folder, in name order, newest name first: the first bold words of each
fn inbox(folder: &Path) -> Vec<String> {
    let mut names: Vec<String> = std::fs::read_dir(folder).into_iter().flatten().flatten().filter_map(|e| e.file_name().into_string().ok()).collect();
    names.retain(|n| n.ends_with(".item") && !n.starts_with('.'));
    names.sort_by(|a, b| b.cmp(a));
    names.iter().map(|n| std::fs::read_to_string(folder.join(n)).unwrap_or_default().split("**").nth(1).unwrap_or("").to_string()).collect()
}

/// The extra: `read` is the overlay's read (what each runner builds), `log` queue.log's lines
pub fn read(kept: &mut Kept, tools: &Path, at: &Moment, log: &[String], look: &Look, r: &Value) -> Extra {
    let apart = lanes::split(log);
    let lines = |key: &str| apart.iter().find(|(k, _)| *k == key).map_or(&[][..], |(_, l)| l.as_slice());
    let own = lines("queue");
    let (released, bad) = releases::since(tools, log, look.from, look.today, &at.zoned);
    let after = |l: &String| stamp_at(l).is_some_and(|t| t > look.start);
    let settled = own.iter().filter(|l| after(l) && (l.contains("  parked \"") || l.contains("  flaky: "))).map(|l| l.get(16..).unwrap_or("").trim().to_string()).collect();
    let watchdog_since = log
        .iter()
        .filter(|l| l.contains(" watchdog: ") && after(l))
        .map(|l| {
            let text = l.get(11..).unwrap_or("");
            format!("{} ({})", text.split_once("watchdog: ").map_or("", |(_, rest)| rest), l.get(11..16).unwrap_or(""))
        })
        .collect();
    let building = |key: &str| read::runner(r, key).ok().is_some_and(|x| x.building.is_some());
    let waiting = ["queue", "bugs", "testfix", "refactor"].into_iter().map(|key| (key, ship::built_waiting(lines(key), building(key), ""))).collect();
    let folder = |sub: &str| inbox(&tools.join("inbox").join(sub));
    let inbox_all = vec![("queue", inbox(&tools.join("inbox"))), ("bugs", folder("bugs")), ("testfix", folder("tests")), ("refactor", folder("refactor"))];
    Extra {
        released,
        settled,
        failing: stuck::failing(own),
        not_applied: lanes::not_applied(log, at.zoned.timestamp()),
        last: own.last().map_or(String::new(), |l| l.get(11..).unwrap_or("").to_string()),
        waiting,
        watchdog_since,
        inbox: inbox_all,
        tools_record: tools::record(kept, &tools.join("state")),
        bad,
    }
}
