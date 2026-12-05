use super::gate::GateAsk;
use super::lanequeue::LaneQueue;
use super::passworld::PassWorld;
use super::starts::LaneStart;
use crate::cmds::devhome::DevHome;
use crate::control::holds::{Holds, Kind};
use crate::control::originlock::Origin;
use crate::reader::doctors::LANES;
use crate::session::{
    clock::Clock,
    flags::Flags,
    sources::SessionSources,
    state::SessionState,
    waits::{Wait, Waits},
    world::Real as SessionWorld,
};
use crate::ship::lane::Lane;
use jiff::Zoned;
use regex::Regex;
use std::fs;
use std::path::Path;
use std::sync::LazyLock;

pub struct Pass {
    pub waits: SessionWorld,
    asked: u64,
}

impl Pass {
    pub fn at(tools: &Path) -> Pass {
        Pass {
            waits: SessionWorld::at(tools, tools, Flags::default()),
            asked: 0,
        }
    }

    pub fn ready(&mut self) -> bool {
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

    pub fn room_after(log: &[u8], asked: u64) -> String {
        static GATE_NOTE: LazyLock<&'static Regex> =
            LazyLock::new(|| lazy_regex::regex!(r"^Build waits for room:"));
        static ROOM: LazyLock<&'static Regex> = LazyLock::new(|| {
            lazy_regex::regex!(
                r"(?:Room about|On pace again about|No pause from) ((?:\w+ )?\d\d:\d\d)"
            )
        });
        let from = usize::try_from(asked)
            .ok()
            .filter(|from| *from <= log.len())
            .unwrap_or(0);
        let text = String::from_utf8_lossy(&log[from..]);
        let note = text.lines().rev().find(|line| GATE_NOTE.is_match(line));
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
        self.waits.sleep(seconds);
    }

    pub fn came(&mut self) -> bool {
        let id = self.id();
        self.waits.came(&id)
    }

    pub fn restart_held(&mut self) -> bool {
        let id = self.id();
        self.waits.restart_held(&id)
    }

    pub fn unstop(&mut self) {
        Holds::set_text(&self.state(), Kind::Stopped, &self.id(), "");
    }

    pub fn gate(&mut self) -> bool {
        self.asked = fs::metadata(self.state().join("queue.log")).map_or(0, |log| log.len());
        let (tools, name) = (self.waits.ship.q.tools.clone(), self.name().to_string());
        GateAsk::ask_at(&tools, &name, &mut |line| self.waits.say(line))
    }

    pub fn week_full(&mut self) -> bool {
        self.waits.week_full()
    }

    pub fn now(&mut self) -> Zoned {
        Zoned::now()
    }

    pub fn room(&mut self) -> String {
        Self::room_after(
            &fs::read(self.state().join("queue.log")).unwrap_or_default(),
            self.asked,
        )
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

    pub fn code(&mut self) -> String {
        Self::own_code()
    }

    pub fn restart_me(&mut self) {
        let tmux = LANES
            .iter()
            .find(|lane| lane.1 == self.name())
            .map_or(LANES[0].4, |lane| lane.4);
        crate::control::World::ask_restart(&self.waits.ship.q.tools, &[tmux]);
    }
}

pub trait HasPass {
    fn pass(&mut self) -> &mut Pass;
}

impl<T: HasPass> PassWorld for T {
    fn say(&mut self, line: &str) {
        self.pass().say(line);
    }
    fn sleep(&mut self, seconds: u64) {
        self.pass().sleep(seconds);
    }
    fn came(&mut self) -> bool {
        self.pass().came()
    }
    fn restart_held(&mut self) -> bool {
        self.pass().restart_held()
    }
    fn unstop(&mut self) {
        self.pass().unstop();
    }
    fn gate(&mut self) -> bool {
        self.pass().gate()
    }
    fn week_full(&mut self) -> bool {
        self.pass().week_full()
    }
    fn room(&mut self) -> String {
        self.pass().room()
    }
    fn now(&mut self) -> Zoned {
        self.pass().now()
    }
    fn gate_file(&mut self) -> String {
        self.pass().gate_file()
    }
    fn lock(&mut self) -> String {
        self.pass().lock()
    }
    fn idle(&mut self) -> bool {
        self.pass().idle()
    }
    fn set_idle(&mut self, on: bool) {
        self.pass().set_idle(on);
    }
    fn pause_mark(&mut self) -> String {
        self.pass().pause_mark()
    }
    fn wait_now(&mut self) -> String {
        self.pass().wait_now()
    }
    fn waiting(&mut self, why: &str) {
        self.pass().waiting(why);
    }
    fn code(&mut self) -> String {
        self.pass().code()
    }
    fn restart_me(&mut self) {
        self.pass().restart_me();
    }
}

#[cfg(test)]
#[path = "tests/pass.rs"]
mod tests;
