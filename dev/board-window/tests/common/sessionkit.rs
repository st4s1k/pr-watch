// A made-up world for one runner session (src/session/): the runs of claude it has, the settings said, the Pause, the stop and
// the health check at each look, and what the session did to it. Used by session.rs and sessionwaits.rs.
#![allow(dead_code)] // each test file uses some of these

use jiff::Timestamp;
use prw_dev::reader::agy::AgyCatalog;
use prw_dev::reader::settings::Source;
use prw_dev::reader::sources::{EqualRow, Orders, Step};
use prw_dev::session::chain::Chain;
use prw_dev::session::masters::Masters;
use prw_dev::session::pool::Pool;
use prw_dev::session::quota::Quota;
use prw_dev::session::{Settings, World};
use prw_dev::ship::macwait::Hold;
use std::collections::{BTreeMap, HashMap, VecDeque};

pub const ANSWER: &str = "/t/sessions/20261007-104100-build.txt";
pub const MCP: &str = r#"{"mcpServers":{"idea":{}}}"#;
pub const GUARD: &str = r#"{"hooks":"the screen guard"}"#;
pub const NOW: &str = "2026-10-07T10:41:00.250Z";

/// What one run of claude or agy leaves: its answer, its stderr, its session id, the model live saw, an agy run's tokens
#[derive(Clone, Default)]
pub struct Run {
    pub answer: &'static str,
    pub err: &'static str,
    pub sid: &'static str,
    pub model: &'static str,
    pub tokens: u64,
    pub opens_api: bool, // after this run the API credit can run (a source that opens while a session runs)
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

/// A made-up world: `runs`, one a run of claude; the settings said; the Pause at each look; what each pool runs on
pub struct Fake {
    pub runs: VecDeque<Run>,
    pub settings: &'static str,
    pub lane: &'static str,
    pub pauses: &'static str,
    pub charter: &'static str,
    pub looks: VecDeque<bool>, // the Pause at each look, then `paused`
    pub paused: bool,
    pub source: fn(Pool) -> &'static str, // what each Antigravity pool runs on: its step is ready when it says "antigravity"
    pub pick: Option<Source>, // the row's pick; none: Antigravity when a pool is on, else the subscription
    pub api_ready: bool,      // the API credit can run
    pub api_back: usize,      // after this many sleeps the API credit can run again
    pub quota: fn(Pool) -> Option<Quota>,
    pub commit: fn(&str) -> String,
    pub came: fn(&str, usize) -> bool, // the stop, and how many sleeps so far
    pub misses: u32,
    pub keys: VecDeque<bool>, // whether the keychain holds the Gemini key at each look, then it does
    pub signed_in: VecDeque<bool>,
    pub login: String,
    pub files: HashMap<String, String>,
    pub said: Vec<String>,
    pub slept: Vec<u64>,
    pub calls: Vec<Call>,
    pub begun: Vec<String>,
    pub asked: Vec<(String, String)>,
    pub refusals: Vec<(String, i64, Pool)>,
    pub skipped: Vec<(Pool, u8)>,
    pub oks: u32,
    pub stopped: &'static str,               // state/STOPPED's text
    pub red: VecDeque<Option<&'static str>>, // the health check at each look, then green
    pub macs: VecDeque<bool>,                // a ticket session waits for the Mac, at each look
    pub waits: Vec<String>,                  // each wait given to the runner's holds
    pub order: Option<Vec<Step>>, // the stage's order; none: the default Plan or Build order
    pub excluded: Option<BTreeMap<String, Vec<String>>>, // models excluded per source; none: the seed
    pub equal: Option<Vec<EqualRow>>,                    // equal levels; none: the seed
    pub catalog: Option<AgyCatalog>, // agy models and efforts; none: the fallback list
    pub no_room: bool,               // the usage gate has no room in the Claude week
    pub held: &'static str,
    pub week_full_looks: usize, // the Claude week reads 100 % until this many sleeps have passed
    pub refill: usize,          // after this many sleeps a pool's refusal and low quota are over
    pub room_waits: Vec<Option<i64>>, // each wait for room, with the earliest refill it said
    pub item_parked: fn(&str, usize, usize) -> bool,
}

pub fn world(runs: &[Run]) -> Fake {
    Fake {
        runs: runs.iter().cloned().collect(),
        settings: "opus max off",
        lane: "",
        pauses: "queue",
        charter: "",
        looks: VecDeque::new(),
        paused: false,
        source: |_| "subscription",
        pick: None,
        api_ready: false,
        api_back: usize::MAX,
        quota: |_| None,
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
        skipped: vec![],
        oks: 0,
        stopped: "",
        red: VecDeque::new(),
        macs: VecDeque::new(),
        waits: vec![],
        order: None,
        excluded: None,
        equal: None,
        catalog: None,
        no_room: false,
        held: "",
        week_full_looks: 0,
        refill: usize::MAX,
        room_waits: vec![],
        item_parked: |_, _, _| false,
    }
}

/// Neon's pool, then the subscription: the order of a lane that crawls on Neon
pub fn neon_order() -> Vec<Step> {
    vec![Step::Agy("gemini-4-neon".into()), Step::Subscription]
}

/// Every Antigravity pool on; `gemini` has Neon's pool alone
pub fn both(_: Pool) -> &'static str {
    "antigravity"
}

pub fn gemini(pool: Pool) -> &'static str {
    if pool == Pool::Gemini {
        "antigravity"
    } else {
        "subscription"
    }
}

impl Fake {
    /// A pool that refused rests until the refill (`refill` sleeps), as its wait file does
    fn rests(&self, pool: Pool) -> bool {
        self.slept.len() < self.refill
            && self.refusals.iter().any(|(_, _, refused)| *refused == pool)
    }
}

impl World for Fake {
    fn stopped(&mut self) -> String {
        self.stopped.to_string()
    }
    fn paused(&mut self) -> bool {
        self.looks.pop_front().unwrap_or(self.paused)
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
            // live: the model Claude Code started on
        }
        self.api_ready |= run.opens_api;
        if run.tokens > 0 {
            self.write(&format!("{answer}.tokens"), &format!("{}\n", run.tokens));
            // live: an agy session's total tokens
        }
    }
    fn order(&mut self, stage: &str) -> Vec<Step> {
        self.order
            .clone()
            .unwrap_or_else(|| Orders::defaults().of(Chain::stage(stage)).to_vec())
    }
    fn excluded(&mut self) -> BTreeMap<String, Vec<String>> {
        self.excluded
            .clone()
            .unwrap_or_else(Orders::default_excluded)
    }
    fn equal(&mut self) -> Vec<EqualRow> {
        self.equal.clone().unwrap_or_else(Orders::default_equal)
    }
    fn agy_catalog(&mut self) -> AgyCatalog {
        self.catalog
            .clone()
            .unwrap_or_else(|| AgyCatalog::fallback("no list was read"))
    }
    fn pick(&mut self, _: &str) -> Source {
        self.pick.unwrap_or_else(|| {
            if Pool::ALL
                .iter()
                .any(|pool| (self.source)(*pool) == "antigravity")
            {
                Source::Antigravity
            } else {
                Source::Subscription
            }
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
            Step::Agy(_) => step.pool().map_or_else(
                || {
                    Pool::ALL
                        .iter()
                        .any(|pool| (self.source)(*pool) == "antigravity")
                },
                |pool| (self.source)(pool) == "antigravity" && !self.rests(pool),
            ),
            Step::Subscription => true,
        }
    }
    fn agy_note(&mut self) -> String {
        "AGY NOTE".into()
    }
    fn agy_refused(&mut self, words: &str, until: i64, pool: Pool, _: Option<u8>) {
        self.refusals.push((words.to_string(), until, pool));
    }
    fn agy_quota(&mut self, pool: Pool) -> Option<Quota> {
        (self.quota)(pool).filter(|_| self.slept.len() < self.refill)
    }
    fn agy_until(&mut self, pool: Pool) -> Option<i64> {
        self.rests(pool).then_some(1793000000)
    }
    fn week_full(&mut self) -> bool {
        self.slept.len() < self.week_full_looks
    }
    fn no_room(&mut self) -> bool {
        self.no_room
    }
    fn waits_for_room(&mut self, back: Option<i64>) {
        self.room_waits.push(back);
    }
    fn agy_skipped(&mut self, pool: Pool, q: &Quota) {
        self.skipped.push((pool, q.percent));
    }
    fn agy_key(&mut self) -> bool {
        self.keys.pop_front().unwrap_or(true)
    }
    fn agy_signed_in(&mut self, _: &str) -> bool {
        self.signed_in.pop_front().unwrap_or(false)
    }
    fn agy_missed(&mut self, _: Pool) -> u32 {
        self.misses += 1;
        self.misses
    }
    fn agy_ok(&mut self, _: Pool) {
        self.oks += 1;
    }
    fn credit_used_up(&mut self, _: &str) {
        self.api_ready = false; // rests an hour, as Switches::used_up does in Real
        self.said.push("credit flag off".into());
    }
    fn commit_of(&mut self, sha: &str) -> String {
        (self.commit)(sha)
    }
    fn usage(&mut self, sids: &[String]) -> String {
        format!("$0.42 of [{}]", sids.join(","))
    }
}
