use jiff::tz::TimeZone;
use jiff::Timestamp;
use prw_dev::control::health::Problem;
use prw_dev::control::holds::{Holds, Pause, Stop};
use prw_dev::reader::procs::Proc;
use prw_dev::session::end::Cutoff;
use prw_dev::session::limitwait::LimitWait;
use prw_dev::session::End;
use prw_dev::watchdog::autoscale::LaneInfo;
use prw_dev::watchdog::clock::Clock;
use prw_dev::watchdog::daily::Daily;
use prw_dev::watchdog::flowlook::FlowLook;
use prw_dev::watchdog::health::Health;
use prw_dev::watchdog::healthlook::HealthLook;
use prw_dev::watchdog::pressure::PressureWorld;
use prw_dev::watchdog::releases::Releases;
use prw_dev::watchdog::sessions::Sessions;
use prw_dev::watchdog::state::WatchState;
use prw_dev::watchdog::watch::Watch;
use prw_dev::Error;
use serde_json::{json, Value};
use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet, VecDeque};

pub const NOW: i64 = 1_800_000_000;
pub const OFF: &str = "switched off: start turns it on";

pub fn at(seconds: i64) -> Timestamp {
    Timestamp::from_second(seconds).unwrap()
}

fn local(seconds: i64, format: &str) -> String {
    at(seconds)
        .to_zoned(TimeZone::system())
        .strftime(format)
        .to_string()
}

pub fn ago(minutes: i64, words: &str) -> String {
    format!("{} {words}", local(NOW - minutes * 60, "%Y-%m-%d %H:%M"))
}

pub fn hm_ago(minutes: i64) -> String {
    local(NOW - minutes * 60, "%H:%M")
}

pub fn step(minutes: i64, words: &str) -> String {
    format!("{} {words}", hm_ago(minutes))
}

pub fn proc(pid: &str, ppid: &str, minutes: u64, command: &str) -> Proc {
    Proc {
        pid: pid.into(),
        ppid: ppid.into(),
        secs: minutes * 60,
        command: command.into(),
    }
}

pub type Change = Box<dyn Fn(&mut Made)>;

pub struct Doc {
    pub result: String,
    pub limited: bool,
    pub login: bool,
    pub wait: LimitWait,
    pub then: Option<Change>,
}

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

fn id_of(tmux: &str) -> &'static str {
    match tmux {
        "pr-watch-queue" => "app",
        "pr-watch-bugs" => "bugs",
        "pr-watch-testfix" => "tests",
        "pr-watch-tools-runner" => "tools",
        _ => "refactor",
    }
}

#[derive(Default)]
pub struct Dig {
    pub queued: bool,
    pub room: bool,
}

#[derive(Default)]
pub struct Fails {
    pub start: bool,
    pub tables: bool,
    pub spawn: bool,
}

#[derive(Default)]
pub struct Mode {
    pub dark: bool,
    pub manual: bool,
}

pub struct Made {
    pub files: BTreeMap<String, String>,
    pub wrote: Vec<String>,
    pub marks: BTreeMap<(String, String), String>,
    pub tmux: BTreeSet<String>,
    pub holds: Result<Holds, String>,
    pub log: Vec<String>,
    pub now: i64,
    pub results: VecDeque<Doc>,
    pub stop_at: usize,
    pub looks: usize,
    pub at_first_look: Option<Change>,
    pub hand: fn(&Made) -> bool,
    pub procs: Vec<Proc>,
    pub processes: Option<(u32, u32)>,
    pub panes: Vec<(String, String)>,
    pub held: bool,
    pub yields: bool,
    pub cargo: Vec<String>,
    pub steps: BTreeMap<String, String>,
    pub mtimes: BTreeMap<String, i64>,
    pub asleep: Option<i64>,
    pub claude: Option<f64>,
    pub mode: Mode,
    pub code: String,
    pub tag_at: i64,
    pub unreleased: bool,
    pub fix_at: Option<i64>,
    pub cut_waits: Option<String>,
    pub tagged: Vec<String>,
    pub tables: Result<Value, String>,
    pub moves: Result<Value, String>,
    pub dev: Vec<Problem>,
    pub app: Result<Value, String>,
    pub groom: String,
    pub dig: Dig,
    pub fails: Fails,
    pub started: Vec<String>,
    pub killed: Vec<String>,
    pub ended: Vec<String>,
    pub said: Vec<String>,
    pub tasks: Vec<String>,
    pub prompts: Vec<String>,
    pub napped: Vec<u64>,
    pub restarts: usize,
    pub sinces: Vec<String>,
    pub ticks: usize,
}

pub fn world() -> Made {
    let files = [
        (".watchdog-finder", format!("{NOW}\n")),
        (".watchdog-optimizer", format!("{NOW}\n")),
    ]
    .map(|(name, text)| (name.to_string(), text));
    Made {
        files: files.into(),
        wrote: vec![],
        marks: BTreeMap::new(),
        tmux: ["pr-watch-tests".to_string()].into(),
        holds: Ok(Holds::default()),
        log: vec![],
        now: NOW,
        results: VecDeque::new(),
        stop_at: 0,
        looks: 0,
        at_first_look: None,
        hand: |_| false,
        procs: vec![],
        processes: None,
        panes: vec![],
        held: false,
        yields: false,
        cargo: vec![],
        steps: BTreeMap::new(),
        mtimes: [
            ("/t/state/.docswept".to_string(), NOW * 1000),
            ("/t/state/.docswept-all".to_string(), NOW * 1000),
        ]
        .into(),
        asleep: Some(0),
        claude: None,
        mode: Mode::default(),
        code: "v1".into(),
        tag_at: 0,
        unreleased: false,
        fix_at: None,
        cut_waits: None,
        tagged: vec![],
        tables: Ok(json!({"version": 1, "tables": []})),
        moves: Ok(json!({"version": 1, "moves": []})),
        dev: vec![],
        app: Ok(json!({"version": 1, "green": true, "checks": []})),
        groom: String::new(),
        dig: Dig::default(),
        fails: Fails::default(),
        started: vec![],
        killed: vec![],
        ended: vec![],
        said: vec![],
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
    pub fn alive(&mut self, names: &[&str]) {
        self.tmux = names.iter().map(std::string::ToString::to_string).collect();
    }
    pub fn pane(&mut self, session: &str, pid: &str) {
        self.panes.push((session.into(), pid.into()));
    }
    pub fn healthlook(&self) -> Value {
        serde_json::from_str(&self.file("healthlook.json")).unwrap_or(Value::Null)
    }
    pub fn flow(&self) -> Value {
        serde_json::from_str(&self.file("flow.json")).unwrap_or(Value::Null)
    }
}

pub struct Roles(pub RefCell<Made>);

impl std::ops::Deref for Roles {
    type Target = RefCell<Made>;
    fn deref(&self) -> &Self::Target {
        &self.0
    }
}

pub fn with_cell<R>(w: &mut Made, f: impl FnOnce(&Roles) -> R) -> R {
    let cell = Roles(RefCell::new(std::mem::replace(w, world())));
    let out = f(&cell);
    *w = cell.0.into_inner();
    out
}

pub fn look_once(w: &mut Made) -> bool {
    with_cell(w, |c| Watch::new(c, c, c, c, c, c).look_once())
}

pub fn run_watch(w: &mut Made) {
    with_cell(w, |c| Watch::new(c, c, c, c, c, c).run());
}

pub fn health_look(w: &mut Made) {
    with_cell(w, |c| HealthLook::run(c, c, c));
}

pub fn flow_look(w: &mut Made) {
    with_cell(w, |c| FlowLook::run(c, c, c));
}

pub fn cut_left(w: &mut Made) {
    with_cell(w, |c| Daily::cut_left(c, c, c, c));
}

pub fn finder_due(w: &mut Made) {
    with_cell(w, |c| Daily::finder_due(c, c, c, c));
}

pub fn optimizer_due(w: &mut Made) {
    with_cell(w, |c| Daily::optimizer_due(c, c, c, c));
}

pub fn docs_due(w: &mut Made) {
    with_cell(w, |c| Daily::docs_due(c, c, c, c));
}

pub fn dig_look(w: &mut Made) {
    with_cell(w, |c| Daily::dig_look(c, c, c));
}

pub fn groom_look(w: &mut Made) {
    with_cell(w, |c| Daily::groom_look(c, c, c));
}

impl Clock for Roles {
    fn seconds(&self) -> i64 {
        self.borrow().now
    }
    fn sleep(&self, _seconds: u64) {
        let change = {
            let mut w = self.borrow_mut();
            w.looks += 1;
            if w.looks == 1 {
                w.at_first_look.take()
            } else {
                None
            }
        };
        if let Some(change) = change {
            change(&mut self.borrow_mut());
        }
    }
    fn nap(&self, seconds: u64) {
        self.borrow_mut().napped.push(seconds);
    }
}

impl WatchState for Roles {
    fn tools(&self) -> String {
        "/t".into()
    }
    fn read(&self, name: &str) -> String {
        self.borrow().file(name)
    }
    fn write(&self, name: &str, text: &str) {
        let mut w = self.borrow_mut();
        w.wrote.push(name.into());
        w.set(name, text);
    }
    fn there(&self, name: &str) -> bool {
        self.borrow().files.contains_key(name)
    }
    fn lane_mark(&self, key: &str, kind: &str) -> String {
        self.borrow().mark(key, kind)
    }
    fn set_lane_mark(&self, key: &str, kind: &str, text: &str) {
        self.borrow_mut().set_mark(key, kind, &format!("{text}\n"));
    }
    fn say(&self, line: &str) {
        self.borrow_mut().said.push(line.into());
    }
    fn lines(&self) -> Vec<String> {
        self.borrow().log.clone()
    }
    fn stopped(&self) -> bool {
        let w = self.borrow();
        w.stop_at > 0 && w.looks >= w.stop_at
    }
    fn holds(&self) -> Result<Holds, Error> {
        self.borrow().holds.clone().map_err(Error::Unread)
    }
    fn keep_stop(&self, id: &str, stop: &Stop) {
        if let Ok(holds) = &mut self.borrow_mut().holds {
            holds.stopped.insert(id.into(), stop.clone());
        }
    }
    fn set_pause(&self, key: &str, why: Option<&str>) {
        let Ok(holds) = &mut self.borrow_mut().holds else {
            return;
        };
        let paused = &mut holds.paused;
        match why {
            Some(why) => {
                let pause = Pause {
                    at: "now".into(),
                    why: why.into(),
                    by_scan: false,
                };
                paused.insert(key.into(), pause);
            }
            None => {
                paused.remove(key);
            }
        }
    }
}

impl Sessions for Roles {
    fn session(&self, task: &str, label: &str) -> End {
        let next = {
            let mut w = self.borrow_mut();
            w.tasks.push(label.into());
            w.prompts.push(task.into());
            w.results.pop_front().unwrap_or_else(|| doc(""))
        };
        if let Some(change) = &next.then {
            change(&mut self.borrow_mut());
        }
        End {
            result: next.result,
            answer: "/a".into(),
            limited: next.limited,
            offline: false,
            cutoff: Cutoff {
                login: next.login,
                ..Cutoff::default()
            },
            limit_wait: next.wait,
            model: String::new(),
            stopped: false,
            ..End::default()
        }
    }
    fn has(&self, name: &str) -> bool {
        self.borrow().tmux.contains(name)
    }
    fn start(&self, name: &str, command: &str) {
        let mut w = self.borrow_mut();
        assert!(!w.fails.start, "tmux is gone");
        w.started.push(format!("{name} {command}"));
        w.tmux.insert(name.into());
    }
    fn kill(&self, name: &str) {
        let mut w = self.borrow_mut();
        w.killed.push(name.into());
        w.tmux.remove(name);
    }
    fn start_runner(&self, name: &str, first: &str) {
        let mut w = self.borrow_mut();
        if let Ok(holds) = &mut w.holds {
            holds.stopped.remove(id_of(name));
            holds.waiting.remove(id_of(name));
        }
        w.started.push(format!("{name} FIRST={first}"));
        w.tmux.insert(name.into());
    }
    fn start_loop(&self, name: &str) {
        let mut w = self.borrow_mut();
        w.started.push(format!("{name} loop"));
        w.tmux.insert(name.into());
    }
    fn running(&self, pattern: &str) -> bool {
        assert_eq!(pattern, prw_dev::watchdog::lane::HAND);
        let hand = self.borrow().hand;
        hand(&self.borrow())
    }
    fn end(&self, pid: &str) {
        self.borrow_mut().ended.push(pid.into());
    }
    fn panes(&self) -> Vec<(String, String)> {
        self.borrow().panes.clone()
    }
    fn spawn_refused(&self) -> bool {
        std::mem::take(&mut self.borrow_mut().fails.spawn)
    }
}

impl Releases for Roles {
    fn tag_at(&self) -> i64 {
        self.borrow().tag_at
    }
    fn tagged(&self, version: &str) -> bool {
        self.borrow().tagged.iter().any(|tag| tag == version)
    }
    fn unreleased(&self) -> bool {
        self.borrow().unreleased
    }
    fn fix_at(&self) -> Option<i64> {
        self.borrow().fix_at
    }
    fn cut_waits(&self) -> Option<String> {
        self.borrow().cut_waits.clone()
    }
    fn held(&self) -> bool {
        self.borrow().held
    }
    fn dig_queued(&self) -> bool {
        self.borrow().dig.queued
    }
    fn dig_room(&self) -> bool {
        self.borrow().dig.room
    }
    fn groom_tick(&self) -> String {
        let mut w = self.borrow_mut();
        w.ticks += 1;
        w.groom.clone()
    }
    fn code(&self) -> String {
        self.borrow().code.clone()
    }
    fn again(&self) {
        self.borrow_mut().restarts += 1;
    }
    fn mtime(&self, path: &str) -> Option<i64> {
        self.borrow().mtimes.get(path).copied()
    }
}

impl Health for Roles {
    fn table(&self) -> Vec<Proc> {
        self.borrow().procs.clone()
    }
    fn yields(&self) -> bool {
        self.borrow().yields
    }
    fn cargo_lock(&self) -> Vec<String> {
        self.borrow().cargo.clone()
    }
    fn steps(&self, answer: &str) -> String {
        self.borrow().steps.get(answer).cloned().unwrap_or_default()
    }
    fn asleep(&self) -> Option<i64> {
        self.borrow().asleep
    }
    fn claude_at(&self) -> Option<f64> {
        self.borrow().claude
    }
    fn dark(&self) -> bool {
        self.borrow().mode.dark
    }
    fn manual_checks(&self) -> bool {
        self.borrow().mode.manual
    }
    fn tables(&self) -> Result<Value, Error> {
        let w = self.borrow();
        assert!(!w.fails.tables, "boom");
        w.tables.clone().map_err(Error::Failed)
    }
    fn moves(&self, since: &str) -> Result<Value, Error> {
        let mut w = self.borrow_mut();
        w.sinces.push(since.into());
        w.moves.clone().map_err(Error::Failed)
    }
    fn dev_problems(&self) -> Vec<Problem> {
        self.borrow().dev.clone()
    }
    fn app_health(&self) -> Result<Value, Error> {
        self.borrow().app.clone().map_err(Error::Failed)
    }
    fn target_net(&self) {}
    fn orphan_net(&self) {}
    fn sonar_net(&self) {}
}

impl PressureWorld for Roles {
    fn count(&self) -> Option<(u32, u32)> {
        self.borrow().processes
    }
    fn top(&self) -> String {
        String::new()
    }
    fn workers(&self) -> Vec<(LaneInfo, u32)> {
        vec![]
    }
    fn set_workers(&self, _lane: LaneInfo, _workers: u32) -> Result<(), Error> {
        Ok(())
    }
    fn sweep(&self) {}
}
