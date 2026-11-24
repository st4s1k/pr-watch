// `health [--json]` (twin of runner/ts/devhealth.ts, now gone): the dev side's "am I healthy?" answered from the facts and no AI
// (the maintainer, 2026-10-28: "the dev board checks its own numbers"). Green, or one line per problem: what, since when, who must
// answer. Six rules, each a method of `Facts`; `Facts::read` reads them for real and read only. The board's own read is made in this
// process (`Progress::data`), so it can fail no more.
use crate::cmds::devhome::DevHome;
use super::builder::{LaneBuilder, BUILD_LANES};
use super::holds::{Holds, ALL, OFF_WHY, WATCHDOG_KEY};
use super::runners::{LoopSessions, HEALTH, WATCHDOG};
use super::World;
use crate::cmds::told::Told;
use crate::reader::doctors::LANES;
use crate::reader::lanes::{self, stamp_at, text as said};
use crate::reader::{holds::iso, Kept};
use jiff::{Timestamp, Zoned};
use regex::Regex;
use serde::Serialize;
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::LazyLock;

/// What the rules read
pub struct Facts {
    pub now: Zoned,
    pub watchdog_look: Option<Timestamp>, // state/.watchdog-up's time: the watchdog's last look
    pub up: BTreeSet<String>,             // the tmux sessions that run
    pub holds: Holds,                     // state/holds.json
    pub stopped: bool,                    // the board's Stop (state/STOPPED)
    pub restarts: BTreeSet<String>,       // the tmux sessions whose restart waits (state/.restart-<tmux>)
    pub lines: Vec<String>,               // queue.log
    pub last_look: Option<Timestamp>,     // state/.progress-seen: when the maintainer last saw the board
    pub health: Value,                    // state/health.json
    pub logs_day: String,                 // state/.logs-day: the day of the last log cleanup, "" when none
    pub folders: BTreeMap<String, usize>, // the items waiting in dev/queue/<lane id>/
    pub sessions: String,                 // state/sessions.json's text: each build lane's builders
    pub board: Value,                     // the board's data (progress --json --peek)
}

/// One thing wrong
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
        let line = format!("{what}{} · {owner}", if since.is_empty() { String::new() } else { format!(" since {since}") });
        Problem { rule: rule.into(), what, since, owner: owner.into(), line }
    }
}

/// The answer as JSON
#[derive(Serialize)]
struct Answer<'a> {
    green: bool,
    problems: &'a [Problem],
}

/// A lane the watchdog watches: its key in `watched`, its name, tmux session, whether it is a runner, and the id of the Pause
/// that holds it (a runner or the tests job)
struct Lane {
    key: &'static str,
    name: &'static str,
    tmux: &'static str,
    runner: bool,
    pause: Option<&'static str>,
}

impl Lane {
    /// The eight lanes of the table, then the build lanes' builders 2 up (`sessions`: state/sessions.json)
    fn table(sessions: &str) -> Vec<Lane> {
        let mut all: Vec<Lane> = LANES.iter().enumerate().map(|(i, l)| Lane { key: l.1, name: l.3, tmux: l.4, runner: i < 5, pause: (i < 6).then_some(l.0) }).collect();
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

/// What the board shows of one runner
struct Shown {
    count: Option<i64>,
    running: bool,
    item: String,
    flying: bool, // an item in flight: its file is still in the folder
}

impl Shown {
    /// A runner's block of the board's data by its lane id; none when the block is null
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
        let item = if tools { &block["runner"]["item"] } else { &block["building"]["item"] };
        Some(Shown {
            count: block["queue"]["count"].as_i64(),
            running: block["runner"]["running"].as_bool().unwrap_or(false),
            item: item.as_str().unwrap_or("").to_string(),
            flying: tools && !block["flight"].is_null(),
        })
    }
}

static LEFT: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?:left for the maintainer|queue folder: \S+: .* → parked .* by the runner$)").expect("a fixed pattern"));

impl Facts {
    /// A time as "14:05", in the zone of now
    fn hm(&self, at: Timestamp) -> String {
        at.to_zoned(self.now.time_zone().clone()).strftime("%H:%M").to_string()
    }

    fn minutes_since(&self, at: Timestamp) -> f64 {
        (self.now.timestamp().as_millisecond() - at.as_millisecond()) as f64 / 60000.0
    }

    fn of<'a>(own: &'a [(&'static str, Vec<String>)], key: &str) -> &'a [String] {
        own.iter().find(|(k, _)| *k == key).map_or(&[], |(_, lines)| lines.as_slice())
    }

    /// A line that says a runner stopped (a line that starts with a space is a note)
    fn is_stop(words: &str) -> bool {
        !words.starts_with(' ') && ["stopping", "stopped (STOP", "the queue is empty", "no progress on"].iter().any(|w| words.contains(w))
    }

    /// The maintainer's stop, or the end: no trouble
    fn is_maintainers(words: &str) -> bool {
        words.contains("stopped (STOP") || words.contains("the queue is empty")
    }

    /// A start line's title: no "(while the item before is tested)", no end dots or spaces
    fn title_of(start: &str) -> &str {
        start.strip_suffix(" (while the item before is tested)").unwrap_or(start).trim_end_matches(['.', ' '])
    }

    fn cut(text: &str) -> String {
        text.chars().take(60).collect()
    }

    /// Whether the maintainer's own switch holds this lane: off, a restart that waits, its stop or a Pause, or its last stop was
    /// the maintainer's with no start since
    fn left_to_you(&self, l: &Lane, mine: &[String]) -> bool {
        let key = LoopSessions::key_of(l.tmux);
        let stop_at = mine.iter().rposition(|x| Self::is_stop(said(x)));
        let ended = |i: usize| Self::is_maintainers(said(&mine[i])) && !mine[i..].iter().any(|x| said(x).starts_with("start: "));
        self.holds.waiting.get(key).is_some_and(|w| w == OFF_WHY)
            || self.restarts.contains(l.tmux)
            || (l.runner && self.holds.held(false, key).held == "stopped")
            || l.pause.is_some_and(|p| (l.runner && self.holds.paused.contains_key(ALL)) || self.holds.paused.contains_key(p))
            || (l.runner && stop_at.is_some_and(ended))
    }

    /// 1. The watchdog looked in the last 10 min (not when the maintainer turned it off or stopped everything)
    pub fn watchdog_looks(&self) -> Vec<Problem> {
        if self.stopped || self.holds.waiting.get(WATCHDOG_KEY).is_some_and(|w| w == OFF_WHY) {
            return vec![];
        }
        if !self.up.contains(WATCHDOG) {
            return vec![Problem::new("watchdog", "watchdog: its tmux session is gone".into(), "dev session", String::new())];
        }
        if self.watchdog_look.is_some_and(|at| self.minutes_since(at) <= 10.0) {
            return vec![];
        }
        vec![Problem::new("watchdog", "watchdog: no look in 10 min".into(), "dev session", self.watchdog_look.map_or(String::new(), |at| self.hm(at)))]
    }

    /// 2. Every lane that should run runs: a stop or a pause of the maintainer's is no problem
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
                Some(Problem::new("lane", format!("{} is not running", l.name), "watchdog", at.map_or(String::new(), |t| self.hm(t))))
            })
            .collect()
    }

    /// 3. Nothing "left for the maintainer", no item parked by the runner, since the maintainer last saw the board (else the last 2 h)
    pub fn left_for_you(&self) -> Vec<Problem> {
        let from = self.last_look.unwrap_or_else(|| self.now.timestamp() - jiff::SignedDuration::from_mins(120));
        self.lines
            .iter()
            .filter_map(|line| {
                let at = stamp_at(line).filter(|at| *at > from)?;
                LEFT.is_match(said(line)).then(|| Problem::new("left", said(line).chars().take(120).collect(), "maintainer", self.hm(at)))
            })
            .collect()
    }

    /// 4. The board's numbers agree with the folders, the tmux sessions and the log, lane by lane
    pub fn board_agrees(&self) -> Vec<Problem> {
        let own = lanes::watched(&self.lines);
        LANES
            .iter()
            .take(5)
            .flat_map(|l| {
                let wrong = |what: String| Problem::new("board", format!("board: {} {what}", l.3), "tools", String::new());
                let Some(shown) = Shown::of(&self.board, l.0) else { return vec![wrong("is missing".into())] };
                let (there, folder) = (self.up.contains(l.4), self.folders.get(l.0).copied().unwrap_or(0) as i64);
                let mut found = vec![];
                let held = shown.flying && shown.count.is_some_and(|c| c + 1 == folder); // past its check the board drops it, the folder keeps it until the push
                if shown.count != Some(folder) && !held {
                    let count = shown.count.map_or("unknown".to_string(), |c| c.to_string());
                    found.push(wrong(format!("shows {count} waiting, its folder holds {folder}")));
                }
                if shown.running != there && !self.restarts.contains(l.4) {
                    // a restart that waits counts as running
                    let state = |on| if on { "running" } else { "not running" };
                    found.push(wrong(format!("shows {}, its tmux session is {}", state(shown.running), state(there))));
                }
                let start = Self::of(&own, l.1).iter().rfind(|x| said(x).starts_with("start: "));
                let last = start.map_or("none", |x| Self::title_of(&said(x)["start: ".len()..]));
                if !shown.item.is_empty() && Self::title_of(&shown.item) != last {
                    found.push(wrong(format!("shows building \"{}\", the log's last start is \"{}\"", Self::cut(&shown.item), Self::cut(last))));
                }
                found
            })
            .collect()
    }

    /// 5. The runners' health check (state/health.json) is not red over 30 min
    pub fn health_green(&self) -> Vec<Problem> {
        let h = &self.health;
        if self.stopped {
            return vec![]; // the health loop ended with the rest
        }
        if h["at"].as_str().is_none_or(str::is_empty) {
            return vec![Problem::new("health", "runners' health check: health.json unreadable".into(), "watchdog", String::new())];
        }
        let Some(since) = h["red_since"].as_str().and_then(iso) else { return vec![] };
        if h["green"] != json!(false) || self.minutes_since(since) <= 30.0 {
            return vec![];
        }
        let failing: Vec<&str> = h["failing"].as_array().map_or(vec![], |a| a.iter().filter_map(Value::as_str).collect());
        vec![Problem::new("health", format!("runners' health check red since {}: {}", self.hm(since), failing.join(", ")), "maintainer", String::new())]
    }

    /// 6. The log cleanup ran today or yesterday (while the health loop runs; it does the cleanup)
    pub fn logs_clean(&self) -> Vec<Problem> {
        if self.stopped || !self.up.contains(HEALTH) {
            return vec![];
        }
        let yesterday = self.now.date().yesterday().map_or(String::new(), |d| d.to_string());
        if self.logs_day >= yesterday {
            return vec![];
        }
        let what = if self.logs_day.is_empty() { "log cleanup never ran: state/.logs-day is missing".to_string() } else { format!("log cleanup stopped: last ran {}", self.logs_day) };
        vec![Problem::new("logs", what, "tools", String::new())]
    }

    /// Every problem, rule by rule
    pub fn problems(&self) -> Vec<Problem> {
        [Facts::watchdog_looks, Facts::lanes_run, Facts::left_for_you, Facts::board_agrees, Facts::health_green, Facts::logs_clean].iter().flat_map(|rule| rule(self)).collect()
    }

    /// The answer: its text (or JSON) and exit status, 0 green, 1 not
    pub fn answer(&self, json: bool) -> (String, i32) {
        let found = self.problems();
        let green = found.is_empty();
        let text = if json {
            serde_json::to_string(&Answer { green, problems: &found }).unwrap_or_default()
        } else if green {
            "dev: green".to_string()
        } else {
            found.iter().map(|p| p.line.as_str()).collect::<Vec<_>>().join("\n")
        };
        (text, if green { 0 } else { 1 })
    }

    /// The items waiting in dev/queue/<id>/
    fn waiting(w: &World, id: &str) -> usize {
        let files = std::fs::read_dir(DevHome::of(&w.tools).join("queue").join(id));
        files.map_or(0, |d| d.flatten().filter(|e| e.file_name().to_string_lossy().ends_with(".json")).count())
    }

    /// The facts, for real and read only. The board first, tmux and the folders right after: they change least in between
    pub(crate) fn read(w: &World) -> Facts {
        let board = crate::progress::Progress::data(w.tools);
        let sessions = w.read("sessions.json");
        let table = Lane::table(&sessions);
        let up = [WATCHDOG, HEALTH].into_iter().chain(table.iter().map(|l| l.tmux)).filter(|name| w.tmux.has(name)).map(String::from).collect();
        let folders = LANES.iter().take(5).map(|l| (l.0.to_string(), Self::waiting(w, l.0))).collect();
        let restarts = w.named(super::runners::MARK).iter().filter_map(|n| n.strip_prefix(super::runners::MARK)).map(String::from).collect();
        let today = w.now.strftime("%Y-%m-%d").to_string();
        let modified = std::fs::metadata(w.state(".watchdog-up")).and_then(|m| m.modified());
        Facts {
            now: w.now.clone(),
            watchdog_look: modified.ok().and_then(|t| Timestamp::try_from(t).ok()),
            up,
            holds: Holds::read(&w.dir()),
            stopped: w.there("STOPPED"),
            restarts,
            lines: crate::reader::log::PastLog { path: &w.state("queue.log") }.lines(&mut Kept::default(), &today),
            last_look: iso(&w.read(".progress-seen")),
            health: serde_json::from_str(&w.read("health.json")).unwrap_or(json!({})),
            logs_day: w.read(".logs-day").trim().to_string(),
            folders,
            sessions,
            board,
        }
    }

    /// prw-dev run health [--json]
    pub(crate) fn told(w: &World, first: &str) -> Told {
        if !first.is_empty() && first != "--json" {
            return Told::failed(2, "usage: prw-dev run health [--json]".into());
        }
        let (text, code) = Self::read(w).answer(first == "--json");
        Told { code, out: format!("{text}\n"), err: String::new() }
    }
}
