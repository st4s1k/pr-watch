use super::holds::{Holds, ALL, OFF_WHY, WATCHDOG_KEY};
use super::runners::{LoopSessions, HEALTH, WATCHDOG};
use super::serving::Serving;
use super::worker::{LaneWorker, BUILD_LANES};
use super::World;
use crate::buildsdisk::{BuildsDisk, COMPACTED_MARK, WASTE_GB};
use crate::cmds::devhome::DevHome;
use crate::cmds::devsetup::compilers::CompilerLimit;
use crate::cmds::told::Told;
use crate::diskfull::{DiskFull, LOW_GB};
use crate::queue::Queue;
use crate::reader::doctors::LANES;
use crate::reader::lanes::{self, stamp_at, text as said};
use crate::reader::{holds::iso, Kept};
use crate::standing::{self, Standing, Stop, Verdict};
use jiff::{Timestamp, Zoned};
use num_traits::ToPrimitive;
use prw_types::statedir::StateDir;
use regex::Regex;
use serde::Serialize;
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::LazyLock;

const DAY: u64 = 24 * 3600;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum AgyTelemetry {
    Off,
    NotOff,
}

impl AgyTelemetry {
    pub fn read(home: &std::path::Path) -> AgyTelemetry {
        let Some(path) = prw_core::cli::Cli::Agy
            .provider()
            .info()
            .settings_file_in(home)
        else {
            return AgyTelemetry::NotOff;
        };
        let Ok(text) = std::fs::read_to_string(path) else {
            return AgyTelemetry::NotOff;
        };
        if serde_json::from_str::<Value>(&text)
            .ok()
            .and_then(|v| v.get("telemetryEnabled").and_then(Value::as_bool))
            == Some(false)
        {
            AgyTelemetry::Off
        } else {
            AgyTelemetry::NotOff
        }
    }
}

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
    pub builds_free_gb: Option<f64>,
    pub builds_waste_gb: f64,
    pub builds_compacted: Option<u64>,
    pub builds_compact_failed: Option<String>,
    pub builds_compact_runs: u32,
    pub free_gb: f64,
    pub compiler_gone: Option<std::path::PathBuf>,
    pub parked: Vec<(String, String)>,
    pub clone_behind: bool,
    pub agy_telemetry: AgyTelemetry,
    pub sources_out: Option<Timestamp>,
    pub serve: Serving,
    pub standings: BTreeMap<String, Standing>,
}

#[derive(Serialize, Clone)]
pub struct Problem {
    pub rule: String,
    pub what: String,
    pub since: String,
    pub owner: String,
    pub line: String,
    #[serde(skip)]
    pub at: Option<Timestamp>,
    pub clears: bool,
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
            at: None,
            clears: false,
        }
    }

    fn began(mut self, at: Timestamp) -> Problem {
        self.at = Some(at);
        self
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
            all.extend((2..=LaneWorker::workers_of(sessions, l.0)).map(|n| Lane {
                key: LaneWorker::kept(LaneWorker::marks("", l.1, n)),
                name: LaneWorker::kept(LaneWorker::name(l.3, n)),
                tmux: LaneWorker::kept(LaneWorker::tmux(l.4, n)),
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

static LEFT: LazyLock<&'static Regex> = LazyLock::new(|| {
    lazy_regex::regex!(
        r"(?:left for the maintainer|queue folder: \S+: .* → parked .* by the runner$|the clone takes it later: (?:your edits|the clone has commits))"
    )
});
static PARKED: LazyLock<&'static Regex> =
    LazyLock::new(|| lazy_regex::regex!(r"^queue folder: (\S+): (.*): \S+ → parked \("));

static STOPPED: LazyLock<&'static Regex> = LazyLock::new(|| {
    lazy_regex::regex!(r"^watchdog: (?:worker (\d+) of )?(the [\w ]*?runner) stopped with no word")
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

struct WatchdogLeft {
    lane_key: String,
    lane_name: String,
    kind: String,
}

impl WatchdogLeft {
    fn parse(said: &str) -> Option<WatchdogLeft> {
        let rest = said.strip_prefix("watchdog: ")?;
        let (before, _) = rest
            .split_once(": left for the maintainer")
            .or_else(|| rest.split_once(", left for the maintainer"))?;
        let (worker, after_worker) = if let Some(after) = before.strip_prefix("worker ") {
            let (num, tail) = after.split_once(" of ")?;
            (Some(num.parse::<u32>().ok()?), tail)
        } else {
            (None, before)
        };
        let lane = LANES.iter().find(|l| {
            after_worker
                .strip_prefix(l.3)
                .is_some_and(|r| r.starts_with(' '))
        })?;
        let what = after_worker[lane.3.len() + 1..].trim();
        let lane_key = match worker {
            Some(n) if n >= 2 => LaneWorker::marks("", lane.1, n),
            _ => lane.1.to_string(),
        };
        let lane_name = match worker {
            Some(n) if n >= 2 => LaneWorker::name(lane.3, n),
            _ => lane.3.to_string(),
        };
        let kind = if let Some((prefix, _)) = what.split_once(" stuck ") {
            format!("{prefix} stuck")
        } else if what.starts_with("stuck ") {
            "stuck".to_string()
        } else {
            what.to_string()
        };
        Some(WatchdogLeft {
            lane_key,
            lane_name,
            kind,
        })
    }

    fn key(&self) -> String {
        format!("watchdog {} {}", self.lane_key, self.kind)
    }

    fn recovered_in(&self, after: &[String]) -> bool {
        after
            .iter()
            .any(|line| self.lane_progressed(line) || self.watchdog_recovered(line))
    }

    fn lane_progressed(&self, line: &str) -> bool {
        let words = said(line);
        let rest = if self.lane_key == "queue" {
            if words.starts_with('[')
                || words.starts_with("errors: ")
                || words.starts_with("watchdog: ")
                || words.starts_with("groom: ")
                || words.starts_with("docs sweep: ")
            {
                return false;
            }
            words
        } else if self.lane_key == "errors" {
            let Some(r) = words.strip_prefix("errors: ") else {
                return false;
            };
            r
        } else if let Some((state, n)) = self
            .lane_key
            .rsplit_once('-')
            .filter(|(_, n)| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()))
        {
            let tag = format!("[{state} {n}] ");
            let Some(r) = words.strip_prefix(&tag) else {
                return false;
            };
            r
        } else {
            let tag = format!("[{}] ", self.lane_key);
            let Some(r) = words.strip_prefix(&tag) else {
                return false;
            };
            r
        };
        let trimmed = rest.trim_start();
        trimmed.starts_with("start: ")
            || trimmed.starts_with("pushed ")
            || trimmed.starts_with("READY ")
            || rest.contains(" pushed ")
            || rest.contains(" READY ")
    }

    fn watchdog_recovered(&self, line: &str) -> bool {
        let Some(rest) = said(line)
            .strip_prefix("watchdog: ")
            .and_then(|r| r.strip_prefix(&self.lane_name))
            .and_then(|r| r.strip_prefix(' '))
        else {
            return false;
        };
        !rest.contains("left for the maintainer")
            && (rest.contains("unstuck")
                || rest.contains("since released")
                || rest.contains("started it again")
                || rest.contains("it goes on with")
                || rest.contains("recovered"))
    }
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
        let standing_left = if l.runner {
            Standing::usable(
                self.standings.get(&Standing::worker_file(l.key)),
                standing::runner_start(mine),
            )
            .map(|s| s.stop.is_some_and(Stop::is_maintainers))
        } else {
            None
        };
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
            || standing_left.unwrap_or_else(|| l.runner && stop_at.is_some_and(ended))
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
            .chain(self.workers_short())
            .collect()
    }

    fn workers_short(&self) -> Vec<Problem> {
        LANES
            .iter()
            .take(5)
            .filter(|l| BUILD_LANES.contains(&l.0))
            .filter_map(|l| {
                let set = LaneWorker::workers_of(&self.sessions, l.0);
                let tmuxes: Vec<String> = (1..=set).map(|n| LaneWorker::tmux(l.4, n)).collect();
                let down: Vec<&String> = tmuxes.iter().filter(|t| !self.up.contains(*t)).collect();
                let paused =
                    self.holds.paused.contains_key(ALL) || self.holds.paused.contains_key(l.0);
                if set < 2 || down.is_empty() || down.len() == tmuxes.len() || paused {
                    return None;
                }
                let held = |t: &String| self.holds.held(false, LoopSessions::key_of(t));
                if down.iter().any(|t| {
                    let h = held(t);
                    h.held == "stopped" && h.by_you
                }) {
                    return None;
                }
                if !down.iter().all(|t| self.restarts.contains(*t)) {
                    return None;
                }
                let mut p = Problem::new(
                    "workers",
                    format!(
                        "{}: {} of {set} workers running",
                        l.5,
                        tmuxes.len() - down.len()
                    ),
                    "watchdog",
                    String::new(),
                );
                p.clears = true;
                Some(p)
            })
            .collect()
    }

    fn still_true(&self, said: &str, after: &[String]) -> bool {
        if let Some(m) = PARKED.captures(said) {
            let title = crate::queue::text::no_dots(&m[2]);
            return self
                .parked
                .iter()
                .any(|(lane, t)| lane == &m[1] && crate::queue::text::no_dots(t) == title);
        }
        if let Some(m) = STOPPED.captures(said) {
            let n = m.get(1).map_or(1, |n| n.as_str().parse().unwrap_or(1));
            if let Some(l) = LANES.iter().take(5).find(|l| l.3 == &m[2]) {
                let worker = Standing::worker_for(l.1, n);
                if let Some(s) =
                    Standing::usable(self.standings.get(&Standing::worker_file(&worker)), None)
                {
                    let verdict = s.judge(
                        &crate::reader::hang::Usual::default(),
                        &[],
                        None,
                        self.worker_runs(n, &m[2]),
                        self.now.timestamp(),
                    );
                    if !matches!(verdict, Verdict::Stopped) {
                        return false;
                    }
                }
            }
            if self.worker_runs(n, &m[2]) {
                return false;
            }
        }
        if let Some(left) = WatchdogLeft::parse(said) {
            if left.recovered_in(after) {
                return false;
            }
        }
        !said.contains("the clone takes it later") || self.clone_behind
    }

    fn worker_runs(&self, n: u32, lane_name: &str) -> bool {
        LANES
            .iter()
            .take(5)
            .find(|l| l.3 == lane_name)
            .is_some_and(|l| {
                n > LaneWorker::workers_of(&self.sessions, l.0).max(1)
                    || self.up.contains(&LaneWorker::tmux(l.4, n))
            })
    }

    pub fn left_for_you(&self) -> Vec<Problem> {
        let from = self
            .last_look
            .unwrap_or_else(|| self.now.timestamp() - jiff::SignedDuration::from_mins(120));
        let mut out: Vec<(String, Problem)> = vec![];
        for (idx, line) in self.lines.iter().enumerate() {
            let Some(at) = stamp_at(line) else { continue };
            let said = said(line);
            let (key, state) = match PARKED.captures(said) {
                Some(m) => (
                    format!("parked {} {}", &m[1], crate::queue::text::no_dots(&m[2])),
                    true,
                ),
                None if said.contains("the clone takes it later") => ("clone".to_string(), true),
                None => match WatchdogLeft::parse(said) {
                    Some(left) => (left.key(), false),
                    None => (said.to_string(), false),
                },
            };
            if !((state || at > from)
                && LEFT.is_match(said)
                && self.still_true(said, &self.lines[idx + 1..]))
            {
                continue;
            }
            let p = Problem::new("left", said.to_string(), "maintainer", self.hm(at)).began(at);
            match out.iter_mut().find(|(k, _)| *k == key) {
                Some(slot) => slot.1 = p,
                None => out.push((key, p)),
            }
        }
        out.into_iter().map(|(_, p)| p).collect()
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
        let mut out = vec![];
        if let Some(gb) = self
            .builds_free_gb
            .filter(|gb| *gb < crate::cmds::targetsweep::BUILDS_LOW_GB)
        {
            out.push(Problem::new(
                "builds",
                format!("builds disk low: {gb:.0} GB free"),
                "dev session",
                String::new(),
            ));
        }
        if let Some(err) = &self.builds_compact_failed {
            out.push(Problem::new(
                "builds",
                format!("builds disk not compacted: {err}"),
                "tools",
                String::new(),
            ));
        }
        let lately =
            self.builds_compact_runs == 0 && self.builds_compacted.is_some_and(|age| age <= DAY);
        if self.builds_waste_gb > WASTE_GB && !lately {
            let last = self
                .builds_compacted
                .map_or("never".to_string(), |age| format!("{} h ago", age / 3600));
            out.push(Problem::new(
                "builds",
                format!(
                    "builds disk image wastes {:.0} GB, last compacted {last}",
                    self.builds_waste_gb
                ),
                "tools",
                String::new(),
            ));
        }
        out
    }

    pub fn compiler_wrapper(&self) -> Vec<Problem> {
        self.compiler_gone
            .iter()
            .map(|program| {
                Problem::new(
                    "compilers",
                    format!(
                        "every build fails: cargo's compiler wrapper {} is gone (prw-dev run setup board)",
                        program.display()
                    ),
                    "dev session",
                    String::new(),
                )
            })
            .collect()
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

    pub fn agy_telemetry(&self) -> Vec<Problem> {
        if self.agy_telemetry == AgyTelemetry::Off {
            return vec![];
        }
        vec![Problem::new(
            "telemetry",
            "Antigravity telemetry is not off: set \"telemetryEnabled\": false in ~/.gemini/antigravity-cli/settings.json by hand".into(),
            "maintainer",
            String::new(),
        )]
    }

    pub fn sources_run(&self) -> Vec<Problem> {
        let Some(back) = self.sources_out else {
            return vec![];
        };
        let when = crate::reader::when::When::ends(
            back,
            self.now.timestamp(),
            self.now.time_zone(),
            "at ",
        );
        vec![Problem::new(
            "usage",
            format!("no source can run, back {when}"),
            "maintainer",
            String::new(),
        )]
    }

    pub fn serve_answers(&self) -> Vec<Problem> {
        let what = match self.serve {
            Serving::Answers(_) => return vec![],
            Serving::Silent => "prw serve: does not answer",
            Serving::Unread => "prw serve: its error list is unreadable",
        };
        vec![Problem::new(
            "serve",
            what.into(),
            "dev session",
            String::new(),
        )]
    }

    pub fn app_errors(&self) -> Vec<Problem> {
        let Serving::Answers(errors) = &self.serve else {
            return vec![];
        };
        let minutes = |e: &Value, name: &str| {
            e[name]
                .as_str()
                .and_then(iso)
                .map(|at| self.minutes_since(at))
        };
        errors
            .iter()
            .filter(|e| {
                e["recoveredAt"].is_null()
                    && !e["acknowledged"].as_bool().unwrap_or(false)
                    && minutes(e, "lastSeen").is_some_and(|m| m < 30.0)
                    && minutes(e, "failingSince").is_some_and(|m| m > 60.0)
            })
            .map(|e| {
                let said = ["detail", "message"]
                    .iter()
                    .filter_map(|name| e[*name].as_str())
                    .find(|text| !text.is_empty())
                    .unwrap_or("unknown");
                let said: String = said.replace('\n', " ").chars().take(120).collect();
                Problem::new(
                    "app error",
                    format!("app error still failing: {said}"),
                    "dev session",
                    String::new(),
                )
            })
            .collect()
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
            Facts::compiler_wrapper,
            Facts::agy_telemetry,
            Facts::sources_run,
            Facts::serve_answers,
            Facts::app_errors,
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
        (text, i32::from(!green))
    }

    fn waiting(w: &World, id: &str) -> usize {
        let files = std::fs::read_dir(DevHome::of(w.tools).join("queue").join(id));
        files.map_or(0, |d| {
            d.flatten()
                .filter(|e| e.file_name().to_string_lossy().ends_with(".json"))
                .count()
        })
    }

    fn parked_items(w: &World) -> Vec<(String, String)> {
        let queue = Queue::at(w.tools);
        ["app", "bugs", "refactor", "tests", "tools"]
            .iter()
            .flat_map(|id| {
                queue
                    .items_in("parked", id)
                    .into_iter()
                    .map(move |f| (id.to_string(), f.title))
            })
            .collect()
    }

    fn clone_behind(w: &World) -> bool {
        let queue = Queue::at(w.tools);
        !queue
            .branch
            .git_repo(&["merge-base", "--is-ancestor", "origin/main", "HEAD"])
            .ok()
    }

    fn rest_until(
        state_dir: &std::path::Path,
        step: crate::reader::sources::Step,
        now_sec: i64,
    ) -> Option<i64> {
        let file = crate::session::pool::KeyRest::until_file(step);
        let text = std::fs::read_to_string(state_dir.join(&file)).ok()?;
        let until = crate::session::pool::KeyRest::of_text(&text, &file).ok()??;
        (until > now_sec).then_some(until)
    }

    fn api_used_up_until(state_dir: &std::path::Path, now_sec: i64) -> Option<i64> {
        let text = std::fs::read_to_string(state_dir.join("api-credit.json")).ok()?;
        let json: Value = serde_json::from_str(&text).ok()?;
        let at = json
            .get("used_up_at")
            .and_then(Value::as_str)
            .and_then(|t| t.parse::<Timestamp>().ok())?
            .as_second();
        let until = at + 3600;
        (until > now_sec).then_some(until)
    }

    pub fn read_sources_out(state_dir: &std::path::Path, now: Timestamp) -> Option<Timestamp> {
        if !crate::session::masters::Masters::of(state_dir).any_agy() {
            return None;
        }
        let quota = crate::reader::quota::read_file(state_dir)?;
        let now_sec = now.as_second();
        let mut backs = Vec::new();
        for pool in [
            crate::reader::sources::Pool::Claude,
            crate::reader::sources::Pool::Gemini,
        ] {
            let step =
                crate::reader::sources::Step::Agy(pool, crate::reader::sources::Way::Subscription);
            let until = crate::session::quota::PoolQuota::refill_at(&quota, pool, now)
                .into_iter()
                .chain(Self::rest_until(state_dir, step, now_sec))
                .max()?;
            backs.push(until);
        }
        if crate::session::masters::Masters::of(state_dir).is_on(crate::reader::sources::Step::Api)
        {
            let until = Self::api_used_up_until(state_dir, now_sec)?;
            backs.push(until);
        }
        backs
            .into_iter()
            .min()
            .and_then(|s| Timestamp::from_second(s).ok())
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
            builds_free_gb: builds.free_gb(),
            builds_waste_gb: builds.waste_gb(),
            builds_compacted: BuildsDisk::age_of(&w.state(COMPACTED_MARK)),
            builds_compact_failed: {
                let text = w.read(crate::cmds::targetsweep::COMPACT_FAILED);
                let trimmed = text.trim();
                (!trimmed.is_empty()).then(|| trimmed.to_string())
            },
            builds_compact_runs: w
                .read(crate::cmds::targetsweep::COMPACT_STUCK)
                .trim()
                .parse()
                .unwrap_or(0),
            free_gb: DiskFull::main_free_gb(),
            compiler_gone: CompilerLimit::gone(&crate::reader::sessions::work_of(w.tools)),
            parked: Self::parked_items(w),
            clone_behind: Self::clone_behind(w),
            agy_telemetry: AgyTelemetry::read(
                &std::env::var_os("HOME")
                    .map(std::path::PathBuf::from)
                    .unwrap_or_default(),
            ),
            sources_out: Self::read_sources_out(&w.dir(), w.now.timestamp()),
            serve: StateDir::find(None).map_or(Serving::Silent, |state| {
                Serving::read(crate::reader::procs::ps().ok().as_deref(), &state)
            }),
            standings: Self::read_standings(w, &table),
        }
    }

    fn read_standings(w: &World, table: &[Lane]) -> BTreeMap<String, Standing> {
        let mut standings = BTreeMap::new();
        let mut read = |name: &str| w.read(name);
        for l in table {
            standing::load_worker_standings(&mut standings, l.key, &mut read);
        }
        standings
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
