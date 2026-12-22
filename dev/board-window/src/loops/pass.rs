use super::gate::GateAsk;
use super::lanequeue::LaneQueue;
use super::nap::Nap;
use super::passworld::PassWorld;
use super::starts::LaneStart;
use crate::cmds::devhome::DevHome;
use crate::control::holds::{Holds, Kind};
use crate::control::originlock::Origin;
use crate::control::worker::LaneWorker;
use crate::control::{HostSessions, SessionHost};
use crate::session::{
    clock::Clock,
    flags::Flags,
    sources::SessionSources,
    state::SessionState,
    waits::{Ready, Wait, Waits},
    world::Real as SessionWorld,
};
use crate::ship::lane::Lane;
use crate::standing::{self, Stage, Standing, Stop, WaitWhy};
use jiff::Zoned;
use regex::Regex;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::LazyLock;

pub struct Pass {
    pub waits: SessionWorld,
    refused: String,
    start_sha: String,
    last_stamp: String,
    effective_code: String,
    standing_path: Option<PathBuf>,
}

impl Pass {
    fn head_sha(tools: &Path) -> String {
        let repo = tools.parent().unwrap_or(tools);
        Command::new("git")
            .arg("-C")
            .arg(repo)
            .args(["rev-parse", "HEAD"])
            .output()
            .ok()
            .filter(|o| o.status.success())
            .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
            .unwrap_or_default()
    }

    pub fn at(tools: &Path) -> Pass {
        let stamp = Self::own_code();
        Pass {
            waits: SessionWorld::at(tools, tools, Flags::default()),
            refused: String::new(),
            start_sha: Self::head_sha(tools),
            last_stamp: stamp.clone(),
            effective_code: stamp,
            standing_path: None,
        }
    }

    pub fn ready(&mut self) -> Ready {
        let lane = self.id();
        Waits::ready(
            &self.waits,
            &self.waits,
            &self.waits,
            &Wait {
                file: &lane,
                held: "",
                item: "",
                wait_only: false,
            },
            &mut || false,
        )
    }

    pub fn room_of(words: &str) -> String {
        static GATE_NOTE: LazyLock<&'static Regex> =
            LazyLock::new(|| lazy_regex::regex!(r"^Build waits for room:"));
        static ROOM: LazyLock<&'static Regex> = LazyLock::new(|| {
            lazy_regex::regex!(
                r"(?:Room about|On pace again about|No pause from) ((?:\w+ )?\d\d:\d\d)"
            )
        });
        let note = words.lines().rev().find(|line| GATE_NOTE.is_match(line));
        note.and_then(|note| ROOM.captures(note))
            .map_or(String::new(), |c| c[1].to_string())
    }

    pub fn stamp_of(program: &Path) -> String {
        let stamp = fs::metadata(program)
            .ok()
            .map(|file| (file.modified().ok(), file.len()));
        format!("{}:{stamp:?}", program.display())
    }

    pub fn own_code() -> String {
        std::env::current_exe().map_or(String::new(), |program| Self::stamp_of(&program))
    }

    fn state(&self) -> std::path::PathBuf {
        DevHome::of(&self.waits.ship.q.tools).join("state")
    }

    fn id(&self) -> String {
        self.waits.ship.lane.folder.clone()
    }

    fn name(&self) -> &str {
        Lane::state_of(&self.waits.ship.lane.env)
    }

    pub fn say(&mut self, line: &str) {
        self.waits.say(line);
    }

    pub fn sleep(&mut self, seconds: u64) {
        self.waits.nap(seconds);
    }

    pub fn came(&mut self) -> bool {
        let id = self.id();
        self.waits.came(&id)
    }

    pub fn restart_held(&mut self) -> bool {
        let id = self.id();
        self.waits.restart_held(&id)
    }

    pub fn last_of_lane(own: &str, up: &[String]) -> bool {
        let row = LaneWorker::of_tmux(own).map(|worker| worker.row);
        !up.iter().any(|name| {
            name != own && LaneWorker::of_tmux(name).is_some_and(|worker| Some(worker.row) == row)
        })
    }

    pub fn may_unstop(own: &str, host: &dyn SessionHost) -> bool {
        host.listed().is_ok_and(|up| Self::last_of_lane(own, &up))
    }

    pub fn unstop(&mut self) {
        let host = HostSessions::for_tools(&self.waits.ship.q.tools);
        if Self::may_unstop(&self.waits.ship.lane.tmux(), &host) {
            let id = self.id();
            if let Err(why) = Holds::set_text(&self.state(), Kind::Stopped, &id, "") {
                self.say(&format!("holds: {id} stop not saved: {why}"));
            }
        }
    }

    pub fn gate(&mut self) -> bool {
        let (tools, name) = (self.waits.ship.q.tools.clone(), self.name().to_string());
        let (open, refused) = GateAsk::ask_at(&tools, &name, &mut |line| self.waits.say(line));
        self.refused = refused;
        open
    }

    pub fn week_full(&mut self) -> bool {
        self.waits.week_full()
    }

    pub fn now(&mut self) -> Zoned {
        Zoned::now()
    }

    pub fn room(&mut self) -> String {
        Self::room_of(&self.refused)
    }

    pub fn gate_file(&mut self) -> String {
        let off = LaneStart(&self.waits.ship).off_subscription();
        fs::read_to_string(self.state().join("gate.json")).unwrap_or_default()
            + &LaneQueue(&self.waits.ship).urgent_ids().join(",")
            + if off { "\noff the subscription" } else { "" }
    }

    pub fn lock(&mut self) -> String {
        Origin::real(&self.waits.ship.q.tools).take()
    }

    fn idle_mark(&self) -> std::path::PathBuf {
        self.state().join(format!(".{}-idle", self.name()))
    }

    pub fn idle(&mut self) -> bool {
        self.idle_mark().exists()
    }

    pub fn set_idle(&mut self, on: bool) {
        let mark = self.idle_mark();
        let _ = if on {
            fs::write(mark, "")
        } else {
            fs::remove_file(mark)
        };
    }

    pub fn pause_mark(&mut self) -> String {
        LaneQueue(&self.waits.ship).pause_mark()
    }

    pub fn wait_now(&mut self) -> String {
        Holds::read(&self.state())
            .waiting
            .get(&self.id())
            .cloned()
            .unwrap_or_default()
    }

    pub fn waiting(&mut self, why: &str) {
        self.waits.waiting(why);
    }

    fn code_diff(&mut self) -> Option<Vec<String>> {
        if self.start_sha.is_empty() {
            return None;
        }
        let repo = self
            .waits
            .ship
            .q
            .tools
            .parent()
            .unwrap_or(&self.waits.ship.q.tools);
        let range = format!("{}..HEAD", self.start_sha);
        let out = Command::new("git")
            .arg("-C")
            .arg(repo)
            .args(["diff", "--name-only", &range])
            .output()
            .ok()?;
        if !out.status.success() {
            return None;
        }
        Some(
            String::from_utf8_lossy(&out.stdout)
                .lines()
                .map(String::from)
                .collect(),
        )
    }

    pub fn code(&mut self) -> String {
        let stamp = Self::own_code();
        if stamp == self.last_stamp {
            return self.effective_code.clone();
        }
        self.last_stamp = stamp.clone();
        let changed = if self.name() == "tools" {
            None
        } else {
            self.code_diff()
        };
        if !Self::stamp_counts(self.name(), changed.as_deref()) {
            self.start_sha = Self::head_sha(&self.waits.ship.q.tools);
            return self.effective_code.clone();
        }
        self.effective_code = stamp;
        self.effective_code.clone()
    }

    pub fn stamp_counts(lane: &str, changed: Option<&[String]>) -> bool {
        changed.is_none_or(|files| Nap::code_matters(lane, files))
    }

    pub fn restart_me(&mut self) {
        let tmux = self.waits.ship.lane.tmux();
        crate::control::World::ask_restart(&self.waits.ship.q.tools, &[&tmux]);
    }

    pub fn standing_init(&mut self) {
        let worker = Standing::worker_for(self.name(), self.waits.ship.lane.worker);
        let path = self.state().join(Standing::worker_file(&worker));
        let mut s = Standing::new(self.name(), &worker, Stage::Idle, standing::now_seconds());
        if self.name() == "tools" {
            if let Some(prev) = Standing::read(&path).filter(|p| p.stage == Stage::Live) {
                s.item = prev.item;
                s.stage = Stage::Live;
                s.since = prev.since;
                s.tools = prev.tools;
            }
        }
        let _ = s.write(&path);
        standing::set_process_env(&path);
        self.standing_path = Some(path);
    }

    fn update_standing(&mut self, f: impl FnOnce(&mut Standing, i64)) {
        let Some(path) = self.standing_path.clone() else {
            return;
        };
        let now = standing::now_seconds();
        let worker = Standing::worker_for(self.name(), self.waits.ship.lane.worker);
        let first = Standing::new(self.name(), &worker, Stage::Idle, now);
        let _ = Standing::update(&path, Some(first), now, f);
    }

    pub fn standing_stage(&mut self, stage: Stage, item: &str) {
        let is_tools = self.name() == "tools";
        self.update_standing(|s, now| {
            if is_tools && s.stage == Stage::Live && stage == Stage::Idle {
                return;
            }
            s.set_stage(stage, item, now);
        });
    }

    pub fn standing_wait(&mut self, why: Option<WaitWhy>, until: Option<i64>) {
        self.update_standing(|s, now| match why {
            Some(why) => s.set_wait(why, until, now),
            None => s.clear_wait(now),
        });
    }

    pub fn standing_stop(&mut self, stop: Stop) {
        self.update_standing(|s, now| s.set_stop(stop, now));
    }
}

pub trait HasPass {
    fn with_pass<R>(&mut self, f: impl FnOnce(&mut Pass) -> R) -> R;
}

impl<T: HasPass> PassWorld for T {
    fn say(&mut self, line: &str) {
        self.with_pass(|pass| pass.say(line));
    }
    fn sleep(&mut self, seconds: u64) {
        self.with_pass(|pass| pass.sleep(seconds));
    }
    fn came(&mut self) -> bool {
        self.with_pass(Pass::came)
    }
    fn restart_held(&mut self) -> bool {
        self.with_pass(Pass::restart_held)
    }
    fn unstop(&mut self) {
        self.with_pass(Pass::unstop);
    }
    fn gate(&mut self) -> bool {
        self.with_pass(Pass::gate)
    }
    fn week_full(&mut self) -> bool {
        self.with_pass(Pass::week_full)
    }
    fn room(&mut self) -> String {
        self.with_pass(Pass::room)
    }
    fn now(&mut self) -> Zoned {
        self.with_pass(Pass::now)
    }
    fn gate_file(&mut self) -> String {
        self.with_pass(Pass::gate_file)
    }
    fn lock(&mut self) -> String {
        self.with_pass(Pass::lock)
    }
    fn idle(&mut self) -> bool {
        self.with_pass(Pass::idle)
    }
    fn set_idle(&mut self, on: bool) {
        self.with_pass(|pass| pass.set_idle(on));
    }
    fn pause_mark(&mut self) -> String {
        self.with_pass(Pass::pause_mark)
    }
    fn wait_now(&mut self) -> String {
        self.with_pass(Pass::wait_now)
    }
    fn waiting(&mut self, why: &str) {
        self.with_pass(|pass| pass.waiting(why));
    }
    fn code(&mut self) -> String {
        self.with_pass(Pass::code)
    }
    fn restart_me(&mut self) {
        self.with_pass(Pass::restart_me);
    }
    fn standing_init(&mut self) {
        self.with_pass(Pass::standing_init);
    }
    fn standing_stage(&mut self, stage: Stage, item: &str) {
        self.with_pass(|pass| pass.standing_stage(stage, item));
    }
    fn standing_wait(&mut self, why: Option<WaitWhy>, until: Option<i64>) {
        self.with_pass(|pass| pass.standing_wait(why, until));
    }
    fn standing_stop(&mut self, stop: Stop) {
        self.with_pass(|pass| pass.standing_stop(stop));
    }
}

#[cfg(test)]
#[path = "tests/pass.rs"]
mod tests;
