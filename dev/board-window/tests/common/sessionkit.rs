use jiff::Timestamp;
use prw_dev::control::holds::Bar;
use prw_dev::reader::agy::AgyCatalog;
use prw_dev::reader::settings::Source;
use prw_dev::reader::sources::{Pool, Step, Way};
use prw_dev::session::chain::Chain;
use prw_dev::session::clock::Clock;
use prw_dev::session::cloudstart::{CloudStart, StartEnd};
use prw_dev::session::config::SessionConfig;
use prw_dev::session::masters::Masters;
use prw_dev::session::sessions::Sessions;
use prw_dev::session::sources::{Room, SessionSources, StageOrder};
use prw_dev::session::state::SessionState;
use prw_dev::session::waits::{Ready, Wait, Waits};
use prw_dev::session::{End, Opts, Session, Settings};
use prw_dev::ship::macwait::Hold;
use prw_dev::watchdog::pressure::CROWDED_WHY;
use std::cell::RefCell;
use std::collections::{HashMap, VecDeque};

pub const ANSWER: &str = "/t/sessions/20261007-104100-build.txt";
pub const MCP: &str = r#"{"mcpServers":{"idea":{}}}"#;
pub const GUARD: &str = r#"{"hooks":"the screen guard"}"#;
pub const NOW: &str = "2026-10-07T10:41:00.250Z";

#[derive(Clone, Default)]
pub struct Run {
    pub answer: &'static str,
    pub err: &'static str,
    pub sid: &'static str,
    pub model: &'static str,
    pub tokens: u64,
    pub opens_api: bool,
    pub ram: u64,
    pub deaf: bool,
}

pub fn answered(answer: &'static str) -> Run {
    Run {
        answer,
        ..Run::default()
    }
}

pub fn failed(err: &'static str, sid: &'static str) -> Run {
    Run {
        err,
        sid,
        ..Run::default()
    }
}

pub struct Call {
    pub label: String,
    pub args: Vec<String>,
    pub bin: String,
}

#[derive(Default)]
pub struct HoldFlags {
    pub paused: Option<Bar>,
    pub resting: bool,
    pub crowded: VecDeque<bool>,
}

#[derive(Default)]
pub struct ItemFlags {
    pub urgent: bool,
}

pub type ReadyFn = fn(&Fake, &Step) -> Option<bool>;
pub type RoomFn = fn(&Fake, &[Step]) -> Option<Room>;

pub struct Fake {
    pub runs: VecDeque<Run>,
    pub settings: &'static str,
    pub lane: &'static str,
    pub pauses: &'static str,
    pub charter: &'static str,
    pub looks: VecDeque<Option<Bar>>,
    pub hold: HoldFlags,
    pub agy: bool,
    pub on: VecDeque<Masters>,
    pub on_read: Masters,
    pub ready_override: Option<ReadyFn>,
    pub room_override: Option<RoomFn>,
    pub pick: Option<Source>,
    pub repick: Option<(usize, Source)>,
    pub api_ready: bool,
    pub api_back: usize,
    pub commit: fn(&str) -> String,
    pub came: fn(&str, usize) -> bool,
    pub misses: u32,
    pub misses_at: VecDeque<u32>,
    pub keys: VecDeque<bool>,
    pub signed_in: VecDeque<bool>,
    pub login: String,
    pub files: HashMap<String, String>,
    pub said: Vec<String>,
    pub slept: Vec<u64>,
    pub calls: Vec<Call>,
    pub begun: Vec<String>,
    pub asked: Vec<(String, String)>,
    pub refusals: Vec<(String, i64)>,
    pub rested: Vec<Step>,
    pub answers: Vec<Step>,
    pub stopped: &'static str,
    pub red: VecDeque<Option<&'static str>>,
    pub macs: VecDeque<bool>,
    pub waits: Vec<String>,
    pub order: Option<Vec<Step>>,
    pub reorder: Option<(usize, Vec<Step>)>,
    pub pinned: Option<Step>,
    pub unread: Option<(usize, &'static str)>,
    pub cells: Vec<(Step, &'static str)>,
    pub catalog: Option<AgyCatalog>,
    pub no_room: bool,
    pub no_room_why: &'static str,
    pub held_pools: Vec<Step>,
    pub on_gate: prw_dev::session::chain::OnGate,
    pub room_calls: usize,
    pub no_room_looks: usize,
    pub full_waits: Vec<bool>,
    pub wait_whys: Vec<String>,
    pub held: &'static str,
    pub week_full_looks: usize,
    pub refill: usize,
    pub room_waits: Vec<Option<i64>>,
    pub item_parked: fn(&str, usize, usize) -> bool,
    pub item: ItemFlags,
    pub cloud_out: VecDeque<&'static str>,
    pub cloud_timeout: Option<u64>,
    pub cloud_tips: VecDeque<Option<(&'static str, &'static str)>>,
    pub cloud_tasks: Vec<String>,
    pub cloud_blocks: Vec<String>,
    pub rams: VecDeque<u64>,
    pub guard_dirs: Vec<String>,
    pub guard_dropped: Vec<String>,
    pub agy_tasks: Vec<String>,
    pub last_given: Option<bool>,
}

pub fn world(runs: &[Run]) -> Fake {
    Fake {
        runs: runs.iter().cloned().collect(),
        settings: "opus max off",
        lane: "",
        pauses: "queue",
        charter: "",
        looks: VecDeque::new(),
        hold: HoldFlags::default(),
        agy: false,
        on: VecDeque::new(),
        on_read: Masters::ALL,
        ready_override: None,
        room_override: None,
        pick: None,
        repick: None,
        api_ready: false,
        api_back: usize::MAX,
        commit: |sha| sha.to_string(),
        came: |_, _| false,
        misses: 0,
        misses_at: VecDeque::new(),
        keys: VecDeque::new(),
        signed_in: VecDeque::new(),
        login: String::new(),
        files: HashMap::new(),
        said: vec![],
        slept: vec![],
        calls: vec![],
        begun: vec![],
        asked: vec![],
        refusals: vec![],
        rested: vec![],
        answers: vec![],
        stopped: "",
        red: VecDeque::new(),
        macs: VecDeque::new(),
        waits: vec![],
        order: None,
        reorder: None,
        pinned: None,
        unread: None,
        cells: vec![],
        catalog: None,
        no_room: false,
        no_room_why: "",
        held_pools: vec![],
        on_gate: prw_dev::session::chain::OnGate::Wait,
        room_calls: 0,
        no_room_looks: 0,
        full_waits: vec![],
        wait_whys: vec![],
        held: "",
        week_full_looks: 0,
        refill: usize::MAX,
        room_waits: vec![],
        item_parked: |_, _, _| false,
        item: ItemFlags::default(),
        cloud_out: VecDeque::new(),
        cloud_timeout: None,
        cloud_tips: VecDeque::new(),
        cloud_tasks: vec![],
        cloud_blocks: vec![],
        rams: VecDeque::new(),
        guard_dirs: vec![],
        guard_dropped: vec![],
        agy_tasks: vec![],
        last_given: None,
    }
}

pub fn neon_order() -> Vec<Step> {
    vec![
        Step::Agy(Pool::Gemini, Way::Subscription),
        Step::Subscription,
    ]
}

impl Fake {
    fn rests(&self, step: Step) -> bool {
        self.slept.len() < self.refill
            && ((step.is_agy() && self.hold.resting) || self.rested.contains(&step))
    }
}

pub struct Roles(pub RefCell<Fake>);

impl std::ops::Deref for Roles {
    type Target = RefCell<Fake>;
    fn deref(&self) -> &Self::Target {
        &self.0
    }
}

pub fn with_fake<R>(w: &mut Fake, f: impl FnOnce(&Roles) -> R) -> R {
    let cell = Roles(RefCell::new(std::mem::replace(w, world(&[]))));
    let out = f(&cell);
    *w = cell.0.into_inner();
    out
}

pub fn run_session(w: &mut Fake, task: &str, label: &str, opts: Opts) -> End {
    with_fake(w, |c| Session::new(c, c, c, c, c).run(task, label, opts))
}

pub fn waits_ready(
    w: &mut Fake,
    file: &str,
    held: &str,
    item: &str,
    wait_only: bool,
    over: &mut dyn FnMut() -> bool,
) -> bool {
    matches!(
        waits_start(w, file, held, item, wait_only, over),
        Ready::Go { .. }
    )
}

pub fn waits_start(
    w: &mut Fake,
    file: &str,
    held: &str,
    item: &str,
    wait_only: bool,
    over: &mut dyn FnMut() -> bool,
) -> Ready {
    with_fake(w, |c| {
        Waits::ready(
            c,
            c,
            c,
            &Wait {
                file,
                held,
                item,
                wait_only,
            },
            over,
        )
    })
}

pub fn waits_why_not(w: &mut Fake, held: &str) -> String {
    with_fake(w, |c| Waits::why_not(c, c, c, held))
}

pub fn waits_login_why(w: &mut Fake) -> String {
    with_fake(w, |c| Waits::login_why(c, c, c))
}

impl Clock for Roles {
    fn seconds(&self) -> i64 {
        1000
    }
    fn clock(&self) -> String {
        "17:32".into()
    }
    fn sleep(&self, seconds: u64) {
        let mut w = self.borrow_mut();
        w.slept.push(seconds);
        let len = w.slept.len();
        w.api_ready |= len >= w.api_back;
    }
    fn now(&self) -> Timestamp {
        NOW.parse().unwrap()
    }
}

impl SessionState for Roles {
    fn stopped(&self) -> String {
        self.borrow().stopped.to_string()
    }
    fn paused(&self) -> Option<Bar> {
        let mut w = self.borrow_mut();
        let default = w.hold.paused.clone();
        w.looks.pop_front().unwrap_or(default)
    }
    fn mac_wait(&self) -> Option<&'static str> {
        let mut w = self.borrow_mut();
        (w.hold.crowded.pop_front() == Some(true)).then_some(CROWDED_WHY)
    }
    fn came(&self, stop: &str) -> bool {
        let w = self.borrow();
        (w.came)(stop, w.slept.len())
    }
    fn item_parked(&self, item: &str) -> bool {
        let w = self.borrow();
        (w.item_parked)(item, w.calls.len(), w.slept.len())
    }
    fn waiting(&self, why: &str) {
        self.borrow_mut().waits.push(why.to_string());
    }
    fn red(&self) -> Option<String> {
        self.borrow_mut()
            .red
            .pop_front()
            .flatten()
            .map(String::from)
    }
    fn login_read(&self) -> String {
        self.borrow().login.clone()
    }
    fn login_write(&self, text: &str) {
        self.borrow_mut().login = text.to_string();
    }
    fn login_clear(&self) {
        self.borrow_mut().login.clear();
    }
    fn say(&self, line: &str) {
        self.borrow_mut().said.push(line.to_string());
    }
    fn write(&self, path: &str, text: &str) {
        self.borrow_mut()
            .files
            .insert(path.to_string(), text.to_string());
    }
    fn read(&self, path: &str) -> String {
        self.borrow().files.get(path).cloned().unwrap_or_default()
    }
}

impl SessionConfig for Roles {
    fn charter(&self) -> String {
        self.borrow().charter.to_string()
    }
    fn lane(&self) -> String {
        self.borrow().lane.to_string()
    }
    fn pauses(&self) -> String {
        self.borrow().pauses.to_string()
    }
    fn held(&self) -> String {
        self.borrow().held.to_string()
    }
    fn guard(&self) -> String {
        GUARD.into()
    }
    fn mcp(&self) -> String {
        MCP.into()
    }
    fn settings(&self, stage: &str, size: &str) -> Settings {
        let mut w = self.borrow_mut();
        w.asked.push((stage.to_string(), size.to_string()));
        Settings::of(w.settings)
    }
    fn answer_file(&self, label: &str) -> String {
        ANSWER.replace("build", label)
    }
    fn started(&self, answer: &str) {
        self.borrow_mut().begun.push(answer.to_string());
    }
    fn probe(&self) -> bool {
        false
    }
    fn mac_holds(&self, h: &mut Hold) -> bool {
        let waits = self.borrow_mut().macs.pop_front().unwrap_or(false);
        h.said = if waits {
            "  holds: PRJ-1 waits for the Mac since 13:17".to_string()
        } else {
            String::new()
        };
        waits
    }
    fn ram_used(&self) -> Option<u64> {
        self.borrow_mut().rams.pop_front()
    }
    fn urgent(&self, _item: &str) -> bool {
        self.borrow().item.urgent
    }
    fn gate_fallback(&self) -> bool {
        self.borrow().on_gate == prw_dev::session::chain::OnGate::Fallback
    }
}

impl SessionSources for Roles {
    fn order(&self, stage: &str) -> StageOrder {
        let w = self.borrow();
        let reordered = w
            .reorder
            .as_ref()
            .filter(|(after, _)| w.slept.len() >= *after)
            .map(|(_, steps)| steps.clone());
        let steps = reordered.or_else(|| w.order.clone()).unwrap_or_else(|| {
            if Chain::stage(stage) == "plan" {
                vec![Step::Api, Step::Subscription]
            } else {
                vec![
                    Step::Api,
                    Step::Agy(Pool::Gemini, Way::Subscription),
                    Step::Subscription,
                ]
            }
        });
        let unread = w
            .unread
            .filter(|(after, _)| w.slept.len() >= *after)
            .map(|(_, why)| why.to_string());
        StageOrder {
            steps,
            pinned: w.pinned,
            unread,
        }
    }
    fn settings_of(&self, step: &Step, _: &str, _: &str) -> Option<Settings> {
        let w = self.borrow();
        if let Some((_, line)) = w.cells.iter().find(|(own, _)| own == step) {
            return Some(Settings::of(line));
        }
        if matches!(step, Step::Agy(Pool::Gemini, _)) {
            let base = Settings::of(w.settings);
            let model = if base.model.starts_with("gemini-") {
                base.model
            } else {
                "gemini-4-neon".into()
            };
            return Some(Settings {
                model,
                effort: base.effort,
                flows: String::new(),
            });
        }
        None
    }
    fn pick(&self, _: &str) -> Source {
        let w = self.borrow();
        let repicked = w
            .repick
            .filter(|(after, _)| w.slept.len() >= *after)
            .map(|(_, pick)| pick);
        repicked.or(w.pick).unwrap_or(if w.agy {
            Source::Order
        } else {
            Source::Subscription
        })
    }
    fn masters(&self) -> Masters {
        let mut w = self.borrow_mut();
        let next = if w.on.len() > 1 {
            w.on.pop_front()
        } else {
            w.on.front().copied()
        };
        let read = next.unwrap_or(Masters::two(true, w.agy));
        w.on_read = read;
        read
    }
    fn ready(&self, step: &Step) -> bool {
        let w = self.borrow();
        if let Some(override_fn) = w.ready_override {
            if let Some(res) = override_fn(&w, step) {
                return res;
            }
        }
        match step {
            Step::Api => w.api_ready,
            Step::Agy(..) => w.agy && !w.rests(*step),
            Step::Subscription => {
                w.on.front()
                    .copied()
                    .unwrap_or(w.on_read)
                    .is_on(Step::Subscription)
                    && !w.rests(*step)
            }
        }
    }
    fn agy_key(&self, step: &Step) -> bool {
        match step {
            Step::Agy(_, Way::Api) => self.borrow_mut().keys.pop_front().unwrap_or(true),
            _ => true,
        }
    }
    fn refused(&self, step: &Step, words: &str, until: i64) {
        let mut w = self.borrow_mut();
        w.refusals.push((words.to_string(), until));
        w.rested.push(*step);
    }
    fn opens_at(&self, steps: &[Step]) -> Option<i64> {
        let w = self.borrow();
        steps
            .iter()
            .any(|step| w.rests(*step))
            .then_some(1793000000)
    }
    fn room_on(&self, pools: &[Step]) -> Room {
        let mut w = self.borrow_mut();
        w.room_calls += 1;
        if let Some(override_fn) = w.room_override {
            if let Some(room) = override_fn(&w, pools) {
                return room;
            }
        }
        let gated = w.no_room || w.slept.len() < w.no_room_looks;
        let held =
            |step: &Step| gated && (*step == Step::Subscription || w.held_pools.contains(step));
        let step = pools.iter().copied().find(|step| !held(step));
        let why = if gated {
            w.no_room_why.to_string()
        } else {
            String::new()
        };
        Room { step, why }
    }
    fn week_full(&self) -> bool {
        let w = self.borrow();
        w.slept.len() < w.week_full_looks
    }
    fn waits_for_room(&self, _label: &str, back: Option<i64>, full: bool, why: &str) {
        let mut w = self.borrow_mut();
        w.full_waits.push(full);
        w.room_waits.push(back);
        if !why.is_empty() {
            w.wait_whys.push(why.to_string());
        }
    }
    fn agy_missed(&self, _: &Step) -> u32 {
        let mut w = self.borrow_mut();
        if let Some(count) = w.misses_at.pop_front() {
            w.misses = count;
        } else {
            w.misses += 1;
        }
        w.misses
    }
    fn answered(&self, step: &Step) {
        self.borrow_mut().answers.push(*step);
    }
}

impl Sessions for Roles {
    fn claude(&self, answer: &str, label: &str, args: &[String], bin: &str) -> u64 {
        let mut w = self.borrow_mut();
        w.calls.push(Call {
            label: label.to_string(),
            args: args.to_vec(),
            bin: bin.to_string(),
        });
        let run = w.runs.pop_front().unwrap_or_default();
        w.last_given = Some(!run.deaf);
        w.files.insert(answer.to_string(), run.answer.to_string());
        w.files.insert(format!("{answer}.err"), run.err.to_string());
        w.files.insert(format!("{answer}.sid"), run.sid.to_string());
        if !run.model.is_empty() {
            w.files
                .insert(format!("{answer}.model"), format!("{}\n", run.model));
        }
        w.api_ready |= run.opens_api;
        if run.tokens > 0 {
            w.files
                .insert(format!("{answer}.tokens"), format!("{}\n", run.tokens));
        }
        run.ram
    }
    fn agy_signed_in(&self, _: &str, _: Step) -> bool {
        self.borrow_mut().signed_in.pop_front().unwrap_or(false)
    }
    fn agy_note(&self) -> String {
        "AGY NOTE".into()
    }
    fn agy_guard_dir(&self, answer: &str, reuse: &str, task: &str) -> String {
        let dir = if reuse.is_empty() {
            format!(
                "/t/agy-stages/{}",
                answer.rsplit('/').next().unwrap_or("stage")
            )
        } else {
            reuse.to_string()
        };
        let mut w = self.borrow_mut();
        w.guard_dirs.push(dir.clone());
        w.agy_tasks.push(task.to_string());
        dir
    }
    fn agy_task_given(&self, _dir: &str) -> bool {
        self.borrow().last_given.unwrap_or(true)
    }
    fn agy_guard_drop(&self, dir: &str) {
        self.borrow_mut().guard_dropped.push(dir.to_string());
    }
    fn agy_catalog(&self) -> AgyCatalog {
        self.borrow()
            .catalog
            .clone()
            .unwrap_or_else(|| AgyCatalog::fallback("no list was read"))
    }
    fn credit_used_up(&self, _: &str) {
        let mut w = self.borrow_mut();
        w.api_ready = false;
        w.said.push("credit flag off".into());
    }
    fn commit_of(&self, sha: &str) -> String {
        let commit = self.borrow().commit;
        commit(sha)
    }
    fn cloud_start(&self, task: &str) -> CloudStart {
        let mut w = self.borrow_mut();
        w.cloud_tasks.push(task.to_string());
        let said = w.cloud_out.pop_front().unwrap_or("");
        match w.cloud_timeout {
            Some(secs) => CloudStart {
                said: said.to_string(),
                ended: StartEnd::TimedOut(secs),
            },
            None => CloudStart::said(said),
        }
    }
    fn cloud_tip(&self, _: &str) -> Option<(String, String)> {
        self.borrow_mut()
            .cloud_tips
            .pop_front()
            .flatten()
            .map(|(parent, message)| (parent.to_string(), message.to_string()))
    }
    fn cloud_blocked(&self, why: &str) {
        self.borrow_mut().cloud_blocks.push(why.to_string());
    }
    fn usage(&self, sids: &[String]) -> String {
        format!("$0.42 of [{}]", sids.join(","))
    }
}
