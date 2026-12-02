use super::builder::{LaneBuilder, BUILD_LANES};
use super::holds::{Holds, ALL, OFF_WHY, WATCHDOG_KEY};
use super::runners::{LoopSessions, HEALTH, WATCHDOG};
use super::World;
use crate::buildsdisk::{BuildsDisk, COMPACTED_MARK, WASTE_GB};
use crate::cmds::devhome::DevHome;
use crate::cmds::told::Told;
use crate::diskfull::{DiskFull, LOW_GB};
use crate::reader::doctors::LANES;
use crate::reader::lanes::{self, stamp_at, text as said};
use crate::reader::{holds::iso, Kept};
use jiff::{Timestamp, Zoned};
use num_traits::ToPrimitive;
use regex::Regex;
use serde::Serialize;
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::LazyLock;

const DAY: u64 = 24 * 3600;

pub struct Facts {
    pub now: Zoned,
    pub watchdog_look: Option<Timestamp>,
    pub up: BTreeSet<String>,
    pub holds: Holds,
    pub stopped: bool,
    pub restarts: BTreeSet<String>,
    pub lines: Vec<String>,
    pub last_look: Option<Timestamp>,
    pub health: Value,
    pub logs_day: String,
    pub folders: BTreeMap<String, usize>,
    pub sessions: String,
    pub board: Value,
    pub builds_mounted: bool,
    pub builds_waste_gb: f64,
    pub builds_compacted: Option<u64>,
    pub free_gb: f64,
}

#[derive(Serialize, Clone)]
pub struct Problem {
    pub rule: String,
    pub what: String,
    pub since: String,
    pub owner: String,
    pub line: String,
}

impl Problem {
    fn new(rule: &str, what: String, owner: &str, since: String) -> Problem {
        let line = format!(
            "{what}{} · {owner}",
            if since.is_empty() {
                String::new()
            } else {
                format!(" since {since}")
            }
        );
        Problem {
            rule: rule.into(),
            what,
            since,
            owner: owner.into(),
            line,
        }
    }
}

#[derive(Serialize)]
struct Answer<'a> {
    green: bool,
    problems: &'a [Problem],
}

struct Lane {
    key: &'static str,
    name: &'static str,
    tmux: &'static str,
    runner: bool,
    pause: Option<&'static str>,
}

impl Lane {
    fn table(sessions: &str) -> Vec<Lane> {
        let mut all: Vec<Lane> = LANES
            .iter()
            .enumerate()
            .map(|(i, l)| Lane {
                key: l.1,
                name: l.3,
                tmux: l.4,
                runner: i < 5,
                pause: (i < 6).then_some(l.0),
            })
            .collect();
        for l in LANES.iter().take(5).filter(|l| BUILD_LANES.contains(&l.0)) {
            all.extend((2..=LaneBuilder::builders_of(sessions, l.0)).map(|n| Lane {
                key: LaneBuilder::kept(LaneBuilder::marks("", l.1, n)),
                name: LaneBuilder::kept(LaneBuilder::name(l.3, n)),
                tmux: LaneBuilder::kept(LaneBuilder::tmux(l.4, n)),
                runner: true,
                pause: Some(l.0),
            }));
        }
        all
    }
}

struct Shown {
    count: Option<i64>,
    running: bool,
    item: String,
    flying: bool,
}

impl Shown {
    fn of(board: &Value, id: &str) -> Option<Shown> {
        let block = match id {
            "app" => board,
            "tests" => &board["testfix"],
            _ => &board[id],
        };
        if block.is_null() {
            return None;
        }
        let tools = id == "tools";
        let item = if tools {
            &block["runner"]["item"]
        } else {
            &block["building"]["item"]
        };
        Some(Shown {
            count: block["queue"]["count"].as_i64(),
            running: block["runner"]["running"].as_bool().unwrap_or(false),
            item: item.as_str().unwrap_or("").to_string(),
            flying: tools && !block["flight"].is_null(),
        })
    }
}

static LEFT: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"(?:left for the maintainer|queue folder: \S+: .* → parked .* by the runner$|the clone takes it later: (?:your edits|the clone has commits))",
    )
    .expect("a fixed pattern")
});

pub(crate) fn watchdog_dead(
    now: &Zoned,
    stopped: bool,
    holds: &Holds,
    up: bool,
    look: Option<Timestamp>,
) -> Option<&'static str> {
    if stopped
        || holds
            .waiting
            .get(WATCHDOG_KEY)
            .is_some_and(|w| w == OFF_WHY)
    {
        return None;
    }
    if !up {
        return Some("its tmux session is gone");
    }
    let fresh = look
        .is_some_and(|at| (now.timestamp().as_millisecond() - at.as_millisecond()) <= 10 * 60000);
    (!fresh).then_some("no look in 10 min")
}

pub(crate) fn watchdog_look_of(w: &World) -> Option<Timestamp> {
    let modified = std::fs::metadata(w.state(".watchdog-up")).and_then(|m| m.modified());
    modified.ok().and_then(|t| Timestamp::try_from(t).ok())
}

impl Facts {
    fn hm(&self, at: Timestamp) -> String {
        at.to_zoned(self.now.time_zone().clone())
            .strftime("%H:%M")
            .to_string()
    }

    fn minutes_since(&self, at: Timestamp) -> f64 {
        (self.now.timestamp().as_millisecond() - at.as_millisecond())
            .to_f64()
            .unwrap_or_default()
            / 60000.0
    }

    fn of<'a>(own: &'a [(&'static str, Vec<String>)], key: &str) -> &'a [String] {
        own.iter()
            .find(|(k, _)| *k == key)
            .map_or(&[], |(_, lines)| lines.as_slice())
    }

    fn is_stop(words: &str) -> bool {
        !words.starts_with(' ')
            && [
                "stopping",
                "stopped (STOP",
                "the queue is empty",
                "no progress on",
            ]
            .iter()
            .any(|w| words.contains(w))
    }

    fn is_maintainers(words: &str) -> bool {
        words.contains("stopped (STOP") || words.contains("the queue is empty")
    }

    fn title_of(start: &str) -> &str {
        start
            .strip_suffix(" (while the item before is tested)")
            .unwrap_or(start)
            .trim_end_matches(['.', ' '])
    }

    fn cut(text: &str) -> String {
        text.chars().take(60).collect()
    }

    fn left_to_you(&self, l: &Lane, mine: &[String]) -> bool {
        let key = LoopSessions::key_of(l.tmux);
        let stop_at = mine.iter().rposition(|x| Self::is_stop(said(x)));
        let ended = |i: usize| {
            Self::is_maintainers(said(&mine[i]))
                && !mine[i..].iter().any(|x| said(x).starts_with("start: "))
        };
        self.holds.waiting.get(key).is_some_and(|w| w == OFF_WHY)
            || self.restarts.contains(l.tmux)
            || (l.runner && self.holds.held(false, key).held == "stopped")
            || l.pause.is_some_and(|p| {
                (l.runner && self.holds.paused.contains_key(ALL))
                    || self.holds.paused.contains_key(p)
            })
            || (l.runner && stop_at.is_some_and(ended))
    }

    pub fn watchdog_looks(&self) -> Vec<Problem> {
        let dead = watchdog_dead(
            &self.now,
            self.stopped,
            &self.holds,
            self.up.contains(WATCHDOG),
            self.watchdog_look,
        );
        match dead {
            None => vec![],
            Some(what) => vec![Problem::new(
                "watchdog",
                format!("watchdog: {what}"),
                "dev session",
                self.watchdog_look
                    .filter(|_| self.up.contains(WATCHDOG))
                    .map_or(String::new(), |at| self.hm(at)),
            )],
        }
    }

    pub fn lanes_run(&self) -> Vec<Problem> {
        if self.stopped {
            return vec![];
        }
        let own = lanes::watched(&self.lines);
        let table = Lane::table(&self.sessions);
        table
            .iter()
            .filter_map(|l| {
                let mine = Self::of(&own, l.key);
                if self.up.contains(l.tmux) || self.left_to_you(l, mine) {
                    return None;
                }
                let at = mine.last().and_then(|x| stamp_at(x));
                Some(Problem::new(
                    "lane",
                    format!("{} is not running", l.name),
                    "watchdog",
                    at.map_or(String::new(), |t| self.hm(t)),
                ))
            })
            .collect()
    }

    pub fn left_for_you(&self) -> Vec<Problem> {
        let from = self
            .last_look
            .unwrap_or_else(|| self.now.timestamp() - jiff::SignedDuration::from_mins(120));
        self.lines
            .iter()
            .filter_map(|line| {
                let at = stamp_at(line).filter(|at| *at > from)?;
                LEFT.is_match(said(line)).then(|| {
                    Problem::new(
                        "left",
                        said(line).chars().take(120).collect(),
                        "maintainer",
                        self.hm(at),
                    )
                })
            })
            .collect()
    }

    pub fn board_agrees(&self) -> Vec<Problem> {
        let own = lanes::watched(&self.lines);
        LANES
            .iter()
            .take(5)
            .flat_map(|l| {
                let wrong = |what: String| {
                    Problem::new(
                        "board",
                        format!("board: {} {what}", l.3),
                        "tools",
                        String::new(),
                    )
                };
                let Some(shown) = Shown::of(&self.board, l.0) else {
                    return vec![wrong("is missing".into())];
                };
                let (there, folder) = (
                    self.up.contains(l.4),
                    i64::try_from(self.folders.get(l.0).copied().unwrap_or(0)).unwrap_or(i64::MAX),
                );
                let mut found = vec![];
                let held = shown.flying && shown.count.is_some_and(|c| c + 1 == folder);
                if shown.count != Some(folder) && !held {
                    let count = shown.count.map_or("unknown".to_string(), |c| c.to_string());
                    found.push(wrong(format!(
                        "shows {count} waiting, its folder holds {folder}"
                    )));
                }
                if shown.running != there && !self.restarts.contains(l.4) {
                    let state = |on| if on { "running" } else { "not running" };
                    found.push(wrong(format!(
                        "shows {}, its tmux session is {}",
                        state(shown.running),
                        state(there)
                    )));
                }
                let start = Self::of(&own, l.1)
                    .iter()
                    .rfind(|x| said(x).starts_with("start: "));
                let last = start.map_or("none", |x| Self::title_of(&said(x)["start: ".len()..]));
                if !shown.item.is_empty() && Self::title_of(&shown.item) != last {
                    found.push(wrong(format!(
                        "shows building \"{}\", the log's last start is \"{}\"",
                        Self::cut(&shown.item),
                        Self::cut(last)
                    )));
                }
                found
            })
            .collect()
    }

    pub fn health_green(&self) -> Vec<Problem> {
        let h = &self.health;
        if self.stopped {
            return vec![];
        }
        if h["at"].as_str().is_none_or(str::is_empty) {
            return vec![Problem::new(
                "health",
                "runners' health check: health.json unreadable".into(),
                "watchdog",
                String::new(),
            )];
        }
        let Some(since) = h["red_since"].as_str().and_then(iso) else {
            return vec![];
        };
        if h["green"] != json!(false) || self.minutes_since(since) <= 30.0 {
            return vec![];
        }
        let failing: Vec<&str> = h["failing"]
            .as_array()
            .map_or(vec![], |a| a.iter().filter_map(Value::as_str).collect());
        vec![Problem::new(
            "health",
            format!(
                "runners' health check red since {}: {}",
                self.hm(since),
                failing.join(", ")
            ),
            "maintainer",
            String::new(),
        )]
    }

    pub fn logs_clean(&self) -> Vec<Problem> {
        if self.stopped || !self.up.contains(HEALTH) {
            return vec![];
        }
        let yesterday = self
            .now
            .date()
            .yesterday()
            .map_or(String::new(), |d| d.to_string());
        if self.logs_day >= yesterday {
            return vec![];
        }
        let what = if self.logs_day.is_empty() {
            "log cleanup never ran: state/.logs-day is missing".to_string()
        } else {
            format!("log cleanup stopped: last ran {}", self.logs_day)
        };
        vec![Problem::new("logs", what, "tools", String::new())]
    }

    pub fn builds_disk(&self) -> Vec<Problem> {
        if !self.builds_mounted {
            return vec![Problem::new(
                "builds",
                crate::buildsdisk::NOT_MOUNTED.into(),
                "dev session",
                String::new(),
            )];
        }
        let lately = self.builds_compacted.is_some_and(|age| age <= DAY);
        if self.builds_waste_gb <= WASTE_GB || lately {
            return vec![];
        }
        let last = self
            .builds_compacted
            .map_or("never".to_string(), |age| format!("{} h ago", age / 3600));
        vec![Problem::new(
            "builds",
            format!(
                "builds disk image wastes {:.0} GB, last compacted {last}",
                self.builds_waste_gb
            ),
            "tools",
            String::new(),
        )]
    }

    pub fn disk_room(&self) -> Vec<Problem> {
        if self.free_gb >= LOW_GB {
            return vec![];
        }
        vec![Problem::new(
            "disk",
            format!(
                "main disk has {:.0} GB free, under {LOW_GB:.0} GB",
                self.free_gb
            ),
            "dev session",
            String::new(),
        )]
    }

    pub fn problems(&self) -> Vec<Problem> {
        let rules = [
            Facts::watchdog_looks,
            Facts::lanes_run,
            Facts::left_for_you,
            Facts::board_agrees,
            Facts::health_green,
            Facts::logs_clean,
            Facts::builds_disk,
            Facts::disk_room,
        ];
        rules.iter().flat_map(|rule| rule(self)).collect()
    }

    pub fn answer(&self, json: bool) -> (String, i32) {
        let found = self.problems();
        let green = found.is_empty();
        let text = if json {
            serde_json::to_string(&Answer {
                green,
                problems: &found,
            })
            .unwrap_or_default()
        } else if green {
            "dev: green".to_string()
        } else {
            found
                .iter()
                .map(|p| p.line.as_str())
                .collect::<Vec<_>>()
                .join("\n")
        };
        (text, if green { 0 } else { 1 })
    }

    fn waiting(w: &World, id: &str) -> usize {
        let files = std::fs::read_dir(DevHome::of(w.tools).join("queue").join(id));
        files.map_or(0, |d| {
            d.flatten()
                .filter(|e| e.file_name().to_string_lossy().ends_with(".json"))
                .count()
        })
    }

    pub(crate) fn read(w: &World) -> Facts {
        let board = crate::progress::Progress::data(w.tools);
        let sessions = w.read("sessions.json");
        let table = Lane::table(&sessions);
        let up = [WATCHDOG, HEALTH]
            .into_iter()
            .chain(table.iter().map(|l| l.tmux))
            .filter(|name| w.tmux.has(name))
            .map(String::from)
            .collect();
        let folders = LANES
            .iter()
            .take(5)
            .map(|l| (l.0.to_string(), Self::waiting(w, l.0)))
            .collect();
        let restarts = w
            .named(super::runners::MARK)
            .iter()
            .filter_map(|n| n.strip_prefix(super::runners::MARK))
            .map(String::from)
            .collect();
        let today = w.now.strftime("%Y-%m-%d").to_string();
        let builds = BuildsDisk::here();
        Facts {
            now: w.now.clone(),
            watchdog_look: watchdog_look_of(w),
            up,
            holds: Holds::read(&w.dir()),
            stopped: w.there("STOPPED"),
            restarts,
            lines: crate::reader::log::PastLog {
                path: &w.state("queue.log"),
            }
            .lines(&mut Kept::default(), &today),
            last_look: iso(&w.read(".progress-seen")),
            health: serde_json::from_str(&w.read("health.json")).unwrap_or(json!({})),
            logs_day: w.read(".logs-day").trim().to_string(),
            folders,
            sessions,
            board,
            builds_mounted: builds.mounted(),
            builds_waste_gb: builds.waste_gb(),
            builds_compacted: BuildsDisk::age_of(&w.state(COMPACTED_MARK)),
            free_gb: DiskFull::main_free_gb(),
        }
    }

    pub(crate) fn told(w: &World, first: &str) -> Told {
        if !first.is_empty() && first != "--json" {
            return Told::failed(2, "usage: prw-dev run health [--json]".into());
        }
        let (text, code) = Self::read(w).answer(first == "--json");
        Told {
            code,
            out: format!("{text}\n"),
            err: String::new(),
        }
    }
}
