// A made-up world for the watchdog's tests (src/watchdog/): state/'s files in a map, the tmux sessions that run in a set,
// queue.log's lines, the processes and the tmux panes, the doctors' results one a session, Stop at a given look, its code's
// stamp, its sessions' steps, the Mac's sleep, PR Watch's tables and moves, and what it started, killed, said and told in
// lists. It was runner/ts/tests/watchkit.mjs, controlkit.mjs and flowkit.mjs. Used by watchlook.rs, flowlook.rs and watchdaily.rs.
#![allow(dead_code)] // each test file uses some of these

use jiff::tz::TimeZone;
use jiff::Timestamp;
use prw_dev::control::health::Problem;
use prw_dev::control::holds::{Holds, Stop};
use prw_dev::reader::procs::Proc;
use prw_dev::session::limitwait::LimitWait;
use prw_dev::session::End;
use prw_dev::watchdog::WatchWorld;
use prw_dev::Error;
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet, VecDeque};

pub const NOW: i64 = 1_800_000_000; // seconds since 1970: the watchdog's clock
pub const OFF: &str = "switched off: start turns it on"; // what a loop switched off waits for

pub fn at(seconds: i64) -> Timestamp {
    Timestamp::from_second(seconds).unwrap()
}

fn local(seconds: i64, format: &str) -> String {
    at(seconds)
        .to_zoned(TimeZone::system())
        .strftime(format)
        .to_string()
}

/// A queue.log line written `minutes` before now
pub fn ago(minutes: i64, words: &str) -> String {
    format!("{} {words}", local(NOW - minutes * 60, "%Y-%m-%d %H:%M"))
}

/// "HH:MM" of `minutes` before now, this Mac's time
pub fn hm_ago(minutes: i64) -> String {
    local(NOW - minutes * 60, "%H:%M")
}

/// A session's step, as live writes it in <answer>.live, `minutes` before now
pub fn step(minutes: i64, words: &str) -> String {
    format!("{} {words}", hm_ago(minutes))
}

/// A process: its pid, its parent, how long it runs (minutes), its command
pub fn proc(pid: &str, ppid: &str, minutes: u64, command: &str) -> Proc {
    Proc {
        pid: pid.into(),
        ppid: ppid.into(),
        secs: minutes * 60,
        command: command.into(),
    }
}

/// Something that happens in the world: while a doctor runs, at the first look
pub type Change = Box<dyn Fn(&mut Made)>;

/// How one doctor session ends, and what happens in the world while it runs
pub struct Doc {
    pub result: String,
    pub limited: bool,
    pub login: bool,
    pub wait: LimitWait,
    pub then: Option<Change>,
}

/// A doctor that ends with that result line
pub fn doc(result: &str) -> Doc {
    Doc {
        result: result.into(),
        limited: false,
        login: false,
        wait: LimitWait::none(),
        then: None,
    }
}

impl Doc {
    pub fn then(self, change: impl Fn(&mut Made) + 'static) -> Doc {
        Doc {
            then: Some(Box::new(change)),
            ..self
        }
    }
}

/// The lane id of a runner's tmux session
fn id_of(tmux: &str) -> &'static str {
    match tmux {
        "pr-watch-queue" => "app",
        "pr-watch-bugs" => "bugs",
        "pr-watch-testfix" => "tests",
        "pr-watch-tools-runner" => "tools",
        _ => "refactor",
    }
}

pub struct Made {
    pub files: BTreeMap<String, String>,
    pub marks: BTreeMap<(String, String), String>, // each lane's marks, by its key and kind
    pub tmux: BTreeSet<String>,
    pub holds: Holds,
    pub log: Vec<String>,
    pub now: i64,
    pub results: VecDeque<Doc>,
    pub stop_at: usize, // Stop at that look; 0: never
    pub looks: usize,
    pub at_first_look: Option<Change>, // the world changes at its first look
    pub hand: fn(&Made) -> bool,       // a step by hand runs
    pub procs: Vec<Proc>,
    pub panes: Vec<(String, String)>,
    pub held: bool,
    pub yields: bool,
    pub cargo: Vec<String>,
    pub steps: BTreeMap<String, String>, // each session's <answer>.live text, by its answer file
    pub mtimes: BTreeMap<String, i64>,
    pub asleep: Option<i64>,
    pub claude: Option<f64>,
    pub dark: bool,
    pub code: String,
    pub tag_at: i64,
    pub unreleased: bool,
    pub fix_at: Option<i64>,
    pub cut_waits: Option<String>,
    pub tagged: Vec<String>,
    pub manual: bool,
    pub tables: Result<Value, String>,
    pub moves: Result<Value, String>,
    pub dev: Vec<Problem>,               // the dev health's problems
    pub app: Result<Value, String>,      // what prw health --json gave
    pub tells: VecDeque<Option<String>>, // what the dev chat answers, one a message; none left: sent
    pub groom: String,
    pub start_fails: bool, // tmux is gone: a start panics
    pub tables_fail: bool, // the tables read panics
    // what it did
    pub started: Vec<String>,
    pub killed: Vec<String>,
    pub ended: Vec<String>,
    pub said: Vec<String>,
    pub told: Vec<String>,
    pub tasks: Vec<String>,
    pub prompts: Vec<String>,
    pub napped: Vec<u64>,
    pub restarts: usize,
    pub sinces: Vec<String>,
    pub ticks: usize,
}

/// A world where the tests job runs, nothing is held, and the two daily jobs were started just now, so only a test of them sees
/// them due
pub fn world() -> Made {
    let files = [
        (".watchdog-systems", format!("{NOW}\n")),
        (".watchdog-finder", format!("{NOW}\n")),
    ]
    .map(|(name, text)| (name.to_string(), text));
    Made {
        files: files.into(),
        marks: BTreeMap::new(),
        tmux: ["pr-watch-tests".to_string()].into(),
        holds: Holds::default(),
        log: vec![],
        now: NOW,
        results: VecDeque::new(),
        stop_at: 0,
        looks: 0,
        at_first_look: None,
        hand: |_| false,
        procs: vec![],
        panes: vec![],
        held: false,
        yields: false,
        cargo: vec![],
        steps: BTreeMap::new(),
        mtimes: BTreeMap::new(),
        asleep: Some(0),
        claude: None,
        dark: false,
        code: "v1".into(),
        tag_at: 0,
        unreleased: false,
        fix_at: None,
        cut_waits: None,
        tagged: vec![],
        manual: false,
        tables: Ok(json!({"version": 1, "tables": []})),
        moves: Ok(json!({"version": 1, "moves": []})),
        dev: vec![],
        app: Ok(json!({"version": 1, "green": true, "checks": []})),
        tells: VecDeque::new(),
        groom: String::new(),
        start_fails: false,
        tables_fail: false,
        started: vec![],
        killed: vec![],
        ended: vec![],
        said: vec![],
        told: vec![],
        tasks: vec![],
        prompts: vec![],
        napped: vec![],
        restarts: 0,
        sinces: vec![],
        ticks: 0,
    }
}

impl Made {
    pub fn file(&self, name: &str) -> String {
        self.files.get(name).cloned().unwrap_or_default()
    }
    pub fn set(&mut self, name: &str, text: &str) {
        self.files.insert(name.into(), text.into());
    }
    pub fn mark(&self, key: &str, kind: &str) -> String {
        self.marks
            .get(&(key.to_string(), kind.to_string()))
            .cloned()
            .unwrap_or_default()
    }
    pub fn set_mark(&mut self, key: &str, kind: &str, text: &str) {
        self.marks.insert((key.into(), kind.into()), text.into());
    }
    /// Those tmux sessions run, and no other
    pub fn alive(&mut self, names: &[&str]) {
        self.tmux = names.iter().map(|name| name.to_string()).collect();
    }
    pub fn pane(&mut self, session: &str, pid: &str) {
        self.panes.push((session.into(), pid.into()));
    }
    /// state/healthlook.json as saved
    pub fn healthlook(&self) -> Value {
        serde_json::from_str(&self.file("healthlook.json")).unwrap_or(Value::Null)
    }
    /// state/flow.json as saved
    pub fn flow(&self) -> Value {
        serde_json::from_str(&self.file("flow.json")).unwrap_or(Value::Null)
    }
}

impl WatchWorld for Made {
    fn tools(&self) -> String {
        "/t".into()
    }
    fn read(&mut self, name: &str) -> String {
        self.file(name)
    }
    fn write(&mut self, name: &str, text: &str) {
        self.set(name, text);
    }
    fn there(&mut self, name: &str) -> bool {
        self.files.contains_key(name)
    }
    fn lane_mark(&mut self, key: &str, kind: &str) -> String {
        self.mark(key, kind)
    }
    fn set_lane_mark(&mut self, key: &str, kind: &str, text: &str) {
        self.set_mark(key, kind, &format!("{text}\n"));
    }
    fn say(&mut self, line: &str) {
        self.said.push(line.into());
    }
    fn lines(&mut self) -> Vec<String> {
        self.log.clone()
    }
    fn seconds(&mut self) -> i64 {
        self.now
    }
    fn sleep(&mut self, _seconds: u64) {
        self.looks += 1;
        if let Some(change) = self.at_first_look.take().filter(|_| self.looks == 1) {
            change(self);
        }
    }
    fn nap(&mut self, seconds: u64) {
        self.napped.push(seconds);
    }
    fn stopped(&mut self) -> bool {
        self.stop_at > 0 && self.looks >= self.stop_at
    }
    fn session(&mut self, task: &str, label: &str) -> End {
        self.tasks.push(label.into());
        self.prompts.push(task.into());
        let next = self.results.pop_front().unwrap_or_else(|| doc(""));
        if let Some(change) = &next.then {
            change(self);
        }
        End {
            result: next.result,
            answer: "/a".into(),
            limited: next.limited,
            fable_limit: false,
            offline: false,
            login: next.login,
            credit: false,
            limit_wait: next.wait,
            model: String::new(),
            stopped: false,
        }
    }
    fn has(&mut self, name: &str) -> bool {
        self.tmux.contains(name)
    }
    fn start(&mut self, name: &str, command: &str) {
        assert!(!self.start_fails, "tmux is gone");
        self.started.push(format!("{name} {command}"));
        self.tmux.insert(name.into());
    }
    fn kill(&mut self, name: &str) {
        self.killed.push(name.into());
        self.tmux.remove(name);
    }
    /// As the switches start one: its stop and its old wait gone first
    fn start_runner(&mut self, name: &str, first: &str) {
        self.holds.stopped.remove(id_of(name));
        self.holds.waiting.remove(id_of(name));
        self.started.push(format!("{name} FIRST={first}"));
        self.tmux.insert(name.into());
    }
    fn start_loop(&mut self, name: &str) {
        self.started.push(format!("{name} loop"));
        self.tmux.insert(name.into());
    }
    fn holds(&mut self) -> Holds {
        self.holds.clone()
    }
    fn keep_stop(&mut self, id: &str, stop: &Stop) {
        self.holds.stopped.insert(id.into(), stop.clone());
    }
    fn running(&mut self, pattern: &str) -> bool {
        assert_eq!(pattern, prw_dev::watchdog::lane::HAND);
        (self.hand)(self)
    }
    fn end(&mut self, pid: &str) {
        self.ended.push(pid.into());
    }
    fn tag_at(&mut self) -> i64 {
        self.tag_at
    }
    fn tagged(&mut self, version: &str) -> bool {
        self.tagged.iter().any(|tag| tag == version)
    }
    fn unreleased(&mut self) -> bool {
        self.unreleased
    }
    fn fix_at(&mut self) -> Option<i64> {
        self.fix_at
    }
    fn cut_waits(&mut self) -> Option<String> {
        self.cut_waits.clone()
    }
    fn table(&mut self) -> Vec<Proc> {
        self.procs.clone()
    }
    fn panes(&mut self) -> Vec<(String, String)> {
        self.panes.clone()
    }
    fn held(&mut self) -> bool {
        self.held
    }
    fn yields(&mut self) -> bool {
        self.yields
    }
    fn cargo_lock(&mut self) -> Vec<String> {
        self.cargo.clone()
    }
    fn steps(&mut self, answer: &str) -> String {
        self.steps.get(answer).cloned().unwrap_or_default()
    }
    fn mtime(&mut self, path: &str) -> Option<i64> {
        self.mtimes.get(path).copied()
    }
    fn asleep(&mut self) -> Option<i64> {
        self.asleep
    }
    fn claude_at(&mut self) -> Option<f64> {
        self.claude
    }
    fn dark(&mut self) -> bool {
        self.dark
    }
    fn code(&mut self) -> String {
        self.code.clone()
    }
    fn again(&mut self) {
        self.restarts += 1;
    }
    fn manual_checks(&mut self) -> bool {
        self.manual
    }
    fn tables(&mut self) -> Result<Value, Error> {
        assert!(!self.tables_fail, "boom");
        self.tables.clone().map_err(Error::Failed)
    }
    fn moves(&mut self, since: &str) -> Result<Value, Error> {
        self.sinces.push(since.into());
        self.moves.clone().map_err(Error::Failed)
    }
    fn dev_problems(&mut self) -> Vec<Problem> {
        self.dev.clone()
    }
    fn app_health(&mut self) -> Result<Value, Error> {
        self.app.clone().map_err(Error::Failed)
    }
    fn tell(&mut self, text: &str) -> Option<String> {
        self.told.push(text.into());
        self.tells.pop_front().flatten()
    }
    fn groom_tick(&mut self) -> String {
        self.ticks += 1;
        self.groom.clone()
    }
    fn target_net(&mut self) {}
    fn orphan_net(&mut self) {}
}
