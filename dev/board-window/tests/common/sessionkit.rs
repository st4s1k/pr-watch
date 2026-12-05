#![allow(dead_code)]

use jiff::Timestamp;
use prw_dev::reader::agy::AgyCatalog;
use prw_dev::reader::settings::Source;
use prw_dev::reader::sources::{Orders, Pool, Step, Way};
use prw_dev::session::chain::Chain;
use prw_dev::session::cloudstart::{CloudStart, StartEnd};
use prw_dev::session::masters::Masters;
use prw_dev::session::{Settings, World};
use prw_dev::ship::macwait::Hold;
use std::collections::{BTreeMap, HashMap, VecDeque};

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
    pub paused: bool,
    pub resting: bool,
}

#[derive(Default)]
pub struct ItemFlags {
    pub company: bool,
    pub urgent: bool,
}

pub struct Fake {
    pub runs: VecDeque<Run>,
    pub settings: &'static str,
    pub lane: &'static str,
    pub pauses: &'static str,
    pub charter: &'static str,
    pub looks: VecDeque<bool>,
    pub hold: HoldFlags,
    pub agy: bool,
    pub pick: Option<Source>,
    pub api_ready: bool,
    pub api_back: usize,
    pub commit: fn(&str) -> String,
    pub came: fn(&str, usize) -> bool,
    pub misses: u32,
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
    pub oks: u32,
    pub stopped: &'static str,
    pub red: VecDeque<Option<&'static str>>,
    pub macs: VecDeque<bool>,
    pub waits: Vec<String>,
    pub order: Option<Vec<Step>>,
    pub excluded: Option<BTreeMap<String, Vec<String>>>,
    pub cells: Vec<(Step, &'static str)>,
    pub catalog: Option<AgyCatalog>,
    pub no_room: bool,
    pub no_room_looks: usize,
    pub full_waits: Vec<bool>,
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
        pick: None,
        api_ready: false,
        api_back: usize::MAX,
        commit: |sha| sha.to_string(),
        came: |_, _| false,
        misses: 0,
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
        oks: 0,
        stopped: "",
        red: VecDeque::new(),
        macs: VecDeque::new(),
        waits: vec![],
        order: None,
        excluded: None,
        cells: vec![],
        catalog: None,
        no_room: false,
        no_room_looks: 0,
        full_waits: vec![],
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
        self.slept.len() < self.refill && (self.hold.resting || self.rested.contains(&step))
    }
}

impl World for Fake {
    fn stopped(&mut self) -> String {
        self.stopped.to_string()
    }
    fn paused(&mut self) -> bool {
        self.looks.pop_front().unwrap_or(self.hold.paused)
    }
    fn came(&mut self, stop: &str) -> bool {
        (self.came)(stop, self.slept.len())
    }
    fn item_parked(&mut self, item: &str) -> bool {
        (self.item_parked)(item, self.calls.len(), self.slept.len())
    }
    fn waiting(&mut self, why: &str) {
        self.waits.push(why.to_string());
    }
    fn red(&mut self) -> Option<String> {
        self.red.pop_front().flatten().map(String::from)
    }
    fn login_read(&mut self) -> String {
        self.login.clone()
    }
    fn login_write(&mut self, text: &str) {
        self.login = text.to_string();
    }
    fn login_clear(&mut self) {
        self.login.clear();
    }
    fn seconds(&mut self) -> i64 {
        1000
    }
    fn clock(&mut self) -> String {
        "17:32".into()
    }
    fn probe(&mut self) -> bool {
        false
    }
    fn mac_holds(&mut self, h: &mut Hold) -> bool {
        let waits = self.macs.pop_front().unwrap_or(false);
        h.said = if waits {
            "  holds: PRJ-1 waits for the Mac since 13:17".to_string()
        } else {
            String::new()
        };
        waits
    }
    fn say(&mut self, line: &str) {
        self.said.push(line.to_string());
    }
    fn sleep(&mut self, seconds: u64) {
        self.slept.push(seconds);
        self.api_ready |= self.slept.len() >= self.api_back;
    }
    fn charter(&mut self) -> String {
        self.charter.to_string()
    }
    fn lane(&mut self) -> String {
        self.lane.to_string()
    }
    fn pauses(&mut self) -> String {
        self.pauses.to_string()
    }
    fn held(&mut self) -> String {
        self.held.to_string()
    }
    fn guard(&mut self) -> String {
        GUARD.into()
    }
    fn mcp(&mut self) -> String {
        MCP.into()
    }
    fn now(&mut self) -> Timestamp {
        NOW.parse().unwrap()
    }
    fn settings(&mut self, stage: &str, size: &str) -> Settings {
        self.asked.push((stage.to_string(), size.to_string()));
        Settings::of(self.settings)
    }
    fn answer_file(&mut self, label: &str) -> String {
        ANSWER.replace("build", label)
    }
    fn started(&mut self, answer: &str) {
        self.begun.push(answer.to_string());
    }
    fn write(&mut self, path: &str, text: &str) {
        self.files.insert(path.to_string(), text.to_string());
    }
    fn read(&mut self, path: &str) -> String {
        self.files.get(path).cloned().unwrap_or_default()
    }
    fn claude(&mut self, answer: &str, label: &str, args: &[String], bin: &str) {
        self.calls.push(Call {
            label: label.to_string(),
            args: args.to_vec(),
            bin: bin.to_string(),
        });
        let run = self.runs.pop_front().unwrap_or_default();
        self.write(answer, run.answer);
        self.write(&format!("{answer}.err"), run.err);
        self.write(&format!("{answer}.sid"), run.sid);
        if !run.model.is_empty() {
            self.write(&format!("{answer}.model"), &format!("{}\n", run.model));
        }
        self.api_ready |= run.opens_api;
        if run.tokens > 0 {
            self.write(&format!("{answer}.tokens"), &format!("{}\n", run.tokens));
        }
    }
    fn order(&mut self, stage: &str) -> Vec<Step> {
        self.order.clone().unwrap_or_else(|| {
            if Chain::stage(stage) == "plan" {
                vec![Step::Api, Step::Subscription]
            } else {
                vec![
                    Step::Api,
                    Step::Agy(Pool::Gemini, Way::Subscription),
                    Step::Subscription,
                ]
            }
        })
    }
    fn excluded(&mut self) -> BTreeMap<String, Vec<String>> {
        self.excluded
            .clone()
            .unwrap_or_else(Orders::default_excluded)
    }
    fn settings_of(&mut self, step: &Step, _: &str, _: &str) -> Option<Settings> {
        self.cells
            .iter()
            .find(|(own, _)| own == step)
            .map(|(_, line)| Settings::of(line))
    }
    fn agy_catalog(&mut self) -> AgyCatalog {
        self.catalog
            .clone()
            .unwrap_or_else(|| AgyCatalog::fallback("no list was read"))
    }
    fn pick(&mut self, _: &str) -> Source {
        self.pick.unwrap_or(if self.agy {
            Source::Antigravity
        } else {
            Source::Subscription
        })
    }
    fn masters(&mut self) -> Masters {
        Masters {
            api: true,
            agy: true,
        }
    }
    fn ready(&mut self, step: &Step) -> bool {
        match step {
            Step::Api => self.api_ready,
            Step::Agy(..) => self.agy && !self.rests(*step),
            Step::Subscription => true,
        }
    }
    fn agy_note(&mut self) -> String {
        "AGY NOTE".into()
    }
    fn agy_guard_dir(&mut self, answer: &str) -> String {
        let dir = format!(
            "/t/agy-stages/{}",
            answer.rsplit('/').next().unwrap_or("stage")
        );
        self.guard_dirs.push(dir.clone());
        dir
    }
    fn agy_guard_drop(&mut self, dir: &str) {
        self.guard_dropped.push(dir.to_string());
    }
    fn agy_refused(&mut self, step: &Step, words: &str, until: i64) {
        self.refusals.push((words.to_string(), until));
        self.rested.push(*step);
    }
    fn agy_until(&mut self, steps: &[Step]) -> Option<i64> {
        steps
            .iter()
            .any(|step| matches!(step, Step::Agy(..)) && self.rests(*step))
            .then_some(1793000000)
    }
    fn week_full(&mut self) -> bool {
        self.slept.len() < self.week_full_looks
    }
    fn urgent(&mut self, _item: &str) -> bool {
        self.item.urgent
    }
    fn no_room(&mut self) -> bool {
        self.no_room || self.slept.len() < self.no_room_looks
    }
    fn waits_for_room(&mut self, _label: &str, back: Option<i64>, full: bool) {
        self.full_waits.push(full);
        self.room_waits.push(back);
    }
    fn agy_key(&mut self, step: &Step) -> bool {
        match step {
            Step::Agy(_, Way::Api) => self.keys.pop_front().unwrap_or(true),
            _ => true,
        }
    }
    fn agy_signed_in(&mut self, _: &str) -> bool {
        self.signed_in.pop_front().unwrap_or(false)
    }
    fn agy_missed(&mut self, _: &Step) -> u32 {
        self.misses += 1;
        self.misses
    }
    fn agy_ok(&mut self, _: &Step) {
        self.oks += 1;
    }
    fn credit_used_up(&mut self, _: &str) {
        self.api_ready = false;
        self.said.push("credit flag off".into());
    }
    fn commit_of(&mut self, sha: &str) -> String {
        (self.commit)(sha)
    }
    fn company(&mut self, _: &str) -> bool {
        self.item.company
    }
    fn cloud_start(&mut self, task: &str) -> CloudStart {
        self.cloud_tasks.push(task.to_string());
        let said = self.cloud_out.pop_front().unwrap_or("");
        match self.cloud_timeout {
            Some(secs) => CloudStart {
                said: said.to_string(),
                ended: StartEnd::TimedOut(secs),
            },
            None => CloudStart::said(said),
        }
    }
    fn cloud_tip(&mut self, _: &str) -> Option<(String, String)> {
        self.cloud_tips
            .pop_front()
            .flatten()
            .map(|(parent, message)| (parent.to_string(), message.to_string()))
    }
    fn cloud_blocked(&mut self, why: &str) {
        self.cloud_blocks.push(why.to_string());
    }
    fn ram_used(&mut self) -> Option<u64> {
        self.rams.pop_front()
    }
    fn usage(&mut self, sids: &[String]) -> String {
        format!("$0.42 of [{}]", sids.join(","))
    }
}
