use crate::cmds::files;
use crate::error::Error;
use crate::reader::hang::{self, Note, Usual};
use crate::reader::stages::StageName;
use crate::session::sourcepick;
use jiff::Timestamp;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::cell::RefCell;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

pub const SCHEMA_VERSION: u32 = 1;
const SAID_AGAIN_AFTER_SECS: i64 = 5 * 60;
pub const ENV_FILE: &str = "PRW_STANDING_FILE";

thread_local! {
    static CURRENT: RefCell<Option<PathBuf>> = const { RefCell::new(None) };
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Stage {
    Idle,
    Plan,
    Build,
    Review,
    Check,
    Tests,
    Push,
    Release,
    Merge,
    Live,
    Suite,
    Triage,
    HealthCheck,
    Fix,
    Rebase,
}

impl Stage {
    pub fn watchdog_name(self) -> &'static str {
        match self {
            Self::Plan => "Plan",
            Self::Build => "Build",
            Self::Review => "Review",
            Self::Check => "Check",
            Self::Tests => "Tests",
            Self::Push | Self::Rebase => "Push",
            Self::Release => "Release",
            Self::Merge => "Merge",
            Self::Live => "Live",
            Self::Suite => "suite",
            Self::Triage => "triage",
            Self::HealthCheck => "health check",
            Self::Fix => "Fix",
            Self::Idle => "Idle",
        }
    }

    pub fn board_stage(self) -> Option<StageName> {
        match self {
            Self::Plan => Some(StageName::Plan),
            Self::Build | Self::Review => Some(StageName::Build),
            Self::Check | Self::Tests | Self::Fix => Some(StageName::Check),
            Self::Push | Self::Rebase => Some(StageName::Push),
            Self::Release => Some(StageName::Release),
            Self::Merge => Some(StageName::Merge),
            Self::Live => Some(StageName::Live),
            Self::Idle | Self::Suite | Self::Triage | Self::HealthCheck => None,
        }
    }

    pub fn session_label(self) -> Option<&'static str> {
        match self {
            Self::Plan => Some("plan"),
            Self::Build => Some("build"),
            Self::Review => Some("review"),
            Self::Fix => Some("fix"),
            Self::Rebase => Some("rebase"),
            Self::Triage => Some("triage"),
            _ => None,
        }
    }

    pub fn from_plan_note(note: &str) -> Self {
        if note == "planning" {
            Self::Plan
        } else if note == "reviewing" {
            Self::Review
        } else {
            Self::Build
        }
    }

    pub fn tools_key(self) -> &'static str {
        match self {
            Self::Check | Self::Tests | Self::Fix => "check",
            Self::Merge | Self::Push | Self::Rebase => "merge",
            Self::Live | Self::Release => "live",
            _ => "build",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CheckKind {
    Parse,
    Cargo,
    LinuxCi,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WaitWhy {
    Off,
    RestingKey,
    PoolEmpty,
    CreditUsedUp,
    WeekFull,
    Gate,
    PinnedOff,
    Room,
    Lock,
    CargoSlot,
    MergeTrain,
    PushRetry,
    Paused,
    Hold,
    DiskFull,
    Login,
    Network,
}

impl WaitWhy {
    pub fn from_source_pick(why: sourcepick::WaitWhy) -> Self {
        match why {
            sourcepick::WaitWhy::Off => Self::Off,
            sourcepick::WaitWhy::RestingKey => Self::RestingKey,
            sourcepick::WaitWhy::PoolEmpty(_) => Self::PoolEmpty,
            sourcepick::WaitWhy::CreditUsedUp => Self::CreditUsedUp,
            sourcepick::WaitWhy::WeekFull => Self::WeekFull,
            sourcepick::WaitWhy::Gate => Self::Gate,
            sourcepick::WaitWhy::PinnedOff(_) => Self::PinnedOff,
        }
    }

    pub fn words(self) -> &'static str {
        match self {
            Self::CargoSlot => "waits for the cargo lock",
            Self::Lock => "waits for the ship lock",
            Self::MergeTrain => "waits for the merge train",
            Self::PushRetry => "waits for GitHub",
            Self::DiskFull => "waits for disk space",
            Self::Room
            | Self::PoolEmpty
            | Self::CreditUsedUp
            | Self::WeekFull
            | Self::RestingKey => "waits for usage room",
            Self::Login => "waits for login",
            Self::Network => "waits for network",
            Self::Hold | Self::Gate | Self::Paused | Self::Off | Self::PinnedOff => "waits",
        }
    }

    pub fn from_wait_text(why: &str) -> Self {
        let lower = why.to_lowercase();
        if lower.contains("login") {
            Self::Login
        } else if lower.contains("paused") || lower.contains("stop now") {
            Self::Paused
        } else if lower.contains("disk") || lower.contains("space") {
            Self::DiskFull
        } else if lower.contains("holds:") || lower.contains("for the mac") {
            Self::Hold
        } else if lower.contains("green") || lower.contains("network") {
            Self::Network
        } else {
            Self::Hold
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Wait {
    pub why: WaitWhy,
    pub since: i64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub until: Option<i64>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Stop {
    ByYou,
    NoProgress,
    Error,
    Restart,
    Done,
}

impl Stop {
    pub fn is_maintainers(self) -> bool {
        matches!(self, Self::ByYou | Self::Done)
    }

    pub fn words(self) -> &'static str {
        match self {
            Self::ByYou => "stopped by you",
            Self::NoProgress => "no progress twice: stopping",
            Self::Error => "stopping: error",
            Self::Restart => "restarting on new code",
            Self::Done => "done",
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ToolsFailed {
    #[serde(default)]
    pub what: String,
    #[serde(default)]
    pub at: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ToolsMeta {
    #[serde(default)]
    pub size: String,
    #[serde(default)]
    pub kind: String,
    #[serde(default)]
    pub by: String,
    #[serde(default)]
    pub note: String,
    #[serde(default)]
    pub branch: String,
    #[serde(default)]
    pub at_stages: BTreeMap<String, String>,
    #[serde(default)]
    pub held: BTreeMap<String, u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub failed: Option<ToolsFailed>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Standing {
    pub version: u32,
    #[serde(default)]
    pub lane: String,
    #[serde(default)]
    pub worker: String,
    #[serde(default)]
    pub item: String,
    pub stage: Stage,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub check_kind: Option<CheckKind>,
    #[serde(default)]
    pub since: i64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub waits: Option<Wait>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stop: Option<Stop>,
    #[serde(default)]
    pub pid: i32,
    #[serde(default)]
    pub at: i64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tools: Option<ToolsMeta>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Verdict {
    Runs,
    Waits,
    Stuck { minutes: f64, usual: f64 },
    Stopped,
}

impl Standing {
    pub fn new(lane: &str, worker: &str, stage: Stage, now: i64) -> Self {
        Self {
            version: SCHEMA_VERSION,
            lane: lane.to_string(),
            worker: Self::worker_id(worker),
            item: String::new(),
            stage,
            check_kind: None,
            since: now,
            waits: None,
            stop: None,
            pid: i32::try_from(std::process::id()).unwrap_or(0),
            at: now,
            tools: None,
        }
    }

    pub fn worker_id(key: &str) -> String {
        match key {
            "" | "runner" => "queue".to_string(),
            other => other.to_string(),
        }
    }

    pub fn worker_for(state_lane: &str, worker_n: u32) -> String {
        let base = Self::worker_id(state_lane);
        if worker_n < 2 {
            base
        } else {
            format!("{base}{worker_n}")
        }
    }

    pub fn worker_file(worker: &str) -> String {
        format!("standing-{}.json", Self::worker_id(worker))
    }

    pub fn ship_file(worker: &str) -> String {
        format!("standing-{}-ship.json", Self::worker_id(worker))
    }

    pub fn parse(text: &str) -> Option<Self> {
        let value: Value = serde_json::from_str(text).ok()?;
        let version = value.get("version").and_then(Value::as_u64)?;
        if version == 0 || version > u64::from(SCHEMA_VERSION) {
            return None;
        }
        serde_json::from_value(value).ok()
    }

    pub fn read(path: &Path) -> Option<Self> {
        std::fs::read_to_string(path)
            .ok()
            .and_then(|text| Self::parse(&text))
    }

    pub fn write(&self, path: &Path) -> Result<(), Error> {
        crate::cmds::devhome::DevHome::guard_path(path);
        if let Some(parent) = path.parent().filter(|p| !p.as_os_str().is_empty()) {
            std::fs::create_dir_all(parent)?;
        }
        let text = serde_json::to_string_pretty(self).unwrap_or_default() + "\n";
        files::put_unique(path, &text)
    }

    pub fn update(
        path: &Path,
        when_missing: Option<Self>,
        now: i64,
        change: impl FnOnce(&mut Self, i64),
    ) -> Result<(), Error> {
        crate::cmds::devhome::DevHome::guard_path(path);
        let on_file = Self::read(path);
        let Some(mut standing) = on_file.clone().or(when_missing) else {
            return Ok(());
        };
        change(&mut standing, now);
        if on_file.is_some_and(|old| !standing.is_news_after(&old)) {
            return Ok(());
        }
        standing.write(path)
    }

    fn is_news_after(&self, old: &Self) -> bool {
        let only_said_again = Self {
            at: self.at,
            ..old.clone()
        };
        *self != only_said_again || self.at - old.at >= SAID_AGAIN_AFTER_SECS
    }

    pub fn usable(standing: Option<&Self>, runner_start: Option<Timestamp>) -> Option<&Self> {
        let s = standing?;
        if s.version == 0 || s.version > SCHEMA_VERSION {
            return None;
        }
        if runner_start.is_some_and(|start| s.at + 5 < start.as_second()) {
            return None;
        }
        Some(s)
    }

    pub fn usual_for(&self, u: &Usual) -> f64 {
        match self.stage {
            Stage::Plan => u.plan,
            Stage::Build => u.build,
            Stage::Review => u.review,
            Stage::Check => match self.check_kind {
                Some(CheckKind::Cargo) => u.cargo,
                Some(CheckKind::LinuxCi) => 15.0,
                Some(CheckKind::Parse) | None => u.check,
            },
            Stage::Tests => u.tests,
            Stage::Push => u.push,
            Stage::Release => u.release,
            Stage::Fix | Stage::Rebase => u.fix,
            Stage::Suite => u.suite,
            Stage::Triage => u.triage,
            Stage::HealthCheck => 0.5,
            Stage::Idle | Stage::Merge | Stage::Live => 10.0,
        }
    }

    pub fn judge(
        &self,
        usuals: &Usual,
        asleep: &[Note],
        life: Option<Timestamp>,
        pid_alive: bool,
        now: Timestamp,
    ) -> Verdict {
        if self.stop.is_some() || (self.pid > 0 && !pid_alive) {
            return Verdict::Stopped;
        }
        if self.waits.is_some() {
            return Verdict::Waits;
        }
        if matches!(self.stage, Stage::Idle | Stage::Live) {
            return Verdict::Runs;
        }
        let since = Timestamp::from_second(self.since).unwrap_or(now);
        let usual = self.usual_for(usuals);
        if hang::stuck(now, since, life, usual, asleep) {
            Verdict::Stuck {
                minutes: hang::awake(since, now, asleep),
                usual,
            }
        } else {
            Verdict::Runs
        }
    }

    pub fn set_stage(&mut self, stage: Stage, item: &str, now: i64) {
        let same_item = item.is_empty() || self.item == item;
        if self.stage != stage || !same_item {
            self.since = now;
            self.check_kind = None;
        }
        if !item.is_empty() {
            self.item = item.to_string();
        } else if stage == Stage::Idle {
            self.item.clear();
        }
        self.stage = stage;
        self.waits = None;
        self.stop = None;
        if self.pid == 0 {
            self.pid = i32::try_from(std::process::id()).unwrap_or(0);
        }
        self.at = now;
    }

    pub fn set_check(&mut self, kind: CheckKind, now: i64) {
        if self.stage != Stage::Check || self.check_kind != Some(kind) {
            self.since = now;
        }
        self.stage = Stage::Check;
        self.check_kind = Some(kind);
        self.waits = None;
        self.stop = None;
        if self.pid == 0 {
            self.pid = i32::try_from(std::process::id()).unwrap_or(0);
        }
        self.at = now;
    }

    pub fn set_wait(&mut self, why: WaitWhy, until: Option<i64>, now: i64) {
        let since = match self.waits {
            Some(old) if old.why == why => old.since,
            _ => now,
        };
        self.waits = Some(Wait { why, since, until });
        self.at = now;
    }

    pub fn clear_wait(&mut self, now: i64) {
        if let Some(wait) = self.waits.take() {
            if wait.why == WaitWhy::Paused {
                let key = self.stage.tools_key().to_string();
                if let Some(tools) = self.tools.as_mut() {
                    let secs = u64::try_from((now - wait.since).max(0)).unwrap_or(0);
                    *tools.held.entry(key).or_insert(0) += secs;
                }
            }
            self.since = now;
        }
        self.at = now;
    }

    pub fn set_stop(&mut self, stop: Stop, now: i64) {
        self.stop = Some(stop);
        self.waits = None;
        if self.pid == 0 {
            self.pid = i32::try_from(std::process::id()).unwrap_or(0);
        }
        self.at = now;
    }
}

pub struct StandingScope {
    prev: Option<PathBuf>,
    remove_on_drop: Option<PathBuf>,
}

impl Drop for StandingScope {
    fn drop(&mut self) {
        CURRENT.with(|slot| *slot.borrow_mut() = self.prev.take());
        if let Some(path) = self.remove_on_drop.take() {
            let _ = std::fs::remove_file(path);
        }
    }
}

pub fn scope(path: PathBuf, remove_on_drop: bool) -> StandingScope {
    let remove = remove_on_drop.then(|| path.clone());
    let prev = CURRENT.with(|slot| slot.borrow_mut().replace(path));
    StandingScope {
        prev,
        remove_on_drop: remove,
    }
}

pub fn start_worker(tools: &Path, lane: &str) -> StandingScope {
    let path = crate::cmds::devhome::DevHome::of(tools)
        .join("state")
        .join(Standing::worker_file(lane));
    let _ = Standing::new(lane, lane, Stage::Idle, now_seconds()).write(&path);
    set_process_env(&path);
    scope(path, false)
}

pub fn current_path() -> Option<PathBuf> {
    let path = CURRENT.with(|slot| slot.borrow().clone()).or_else(|| {
        std::env::var_os(ENV_FILE)
            .filter(|v| !v.is_empty())
            .map(PathBuf::from)
    })?;
    crate::cmds::devhome::DevHome::guard_path(&path);
    Some(path)
}

pub fn set_process_env(path: &Path) {
    CURRENT.with(|slot| *slot.borrow_mut() = Some(path.to_path_buf()));
    std::env::set_var(ENV_FILE, path);
}

pub fn now_seconds() -> i64 {
    Timestamp::now().as_second()
}

pub fn update_current(f: impl FnOnce(&mut Standing, i64)) {
    if let Some(path) = current_path() {
        let _ = Standing::update(&path, None, now_seconds(), f);
    }
}

pub fn runner_start(lines: &[String]) -> Option<Timestamp> {
    lines
        .iter()
        .rev()
        .find(|line| {
            let said = crate::reader::lanes::text(line);
            said.starts_with("started:") || said.contains("its code changed")
        })
        .and_then(|line| crate::reader::lanes::stamp_at(line))
}

pub fn load_worker_standings(
    standings: &mut BTreeMap<String, Standing>,
    key: &str,
    read: &mut dyn FnMut(&str) -> String,
) {
    for name in [Standing::worker_file(key), Standing::ship_file(key)] {
        if let std::collections::btree_map::Entry::Vacant(e) = standings.entry(name) {
            if let Some(s) = Standing::parse(&read(e.key())) {
                e.insert(s);
            }
        }
    }
}
