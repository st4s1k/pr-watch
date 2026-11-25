// What every runner's real world shares (the tools loop's toolsworld.rs and the build loop's buildworld.rs; it was the pass's
// half of runner/ts/waitsworld.mjs): a pass's world read and written for real. The lane's queue as a loop reads it is
// lanequeue.rs. The lane is the ship world's (`ship.lane`): its id is its queue folder, its stop and its key in the holds; its
// state name is the usage gate's, the turn's and the marks file's. The code stamp is this program's file.
use super::gate::GateAsk;
use super::lanequeue::LaneQueue;
use super::passworld::PassWorld;
use super::starts::LaneStart;
use crate::cmds::devhome::DevHome;
use crate::control::holds::{Holds, Kind};
use crate::control::originlock::Origin;
use crate::queue::vip::Vip;
use crate::reader::doctors::LANES;
use crate::session::flags::Flags;
use crate::session::waits::Waits;
use crate::session::world::Real as SessionWorld;
use crate::session::World as _;
use crate::ship::lane::Lane;
use jiff::Zoned;
use regex::Regex;
use std::fs;
use std::path::Path;
use std::sync::LazyLock;

/// A pass's real world: a session's world for the waits (its ship world has the lane), and queue.log's size before the gate's
/// last ask (its note came after)
pub struct Pass {
    pub waits: SessionWorld,
    asked: u64,
}

impl Pass {
    /// The pass's world of this tools folder; LANE says the runner
    pub fn at(tools: &Path) -> Pass {
        Pass {
            waits: SessionWorld::at(tools, tools, Flags::default()),
            asked: 0,
        }
    }

    /// Returns once a Claude session may start: true; false when the lane's stop came first
    pub fn ready(&mut self) -> bool {
        let lane = self.id();
        Waits::ready(&mut self.waits, &lane, "", "", false, &mut || false)
    }

    /// The room time in the gate's note that came after `asked` bytes of queue.log (`log`), as the board reads it; "" when it left
    /// none. A log moved at midnight starts over
    pub fn room_after(log: &[u8], asked: u64) -> String {
        static GATE_NOTE: LazyLock<Regex> =
            LazyLock::new(|| Regex::new(r"^Build waits for room:").expect("a fixed pattern"));
        static ROOM: LazyLock<Regex> = LazyLock::new(|| {
            Regex::new(r"(?:Room about|On pace again about|No pause from) ((?:\w+ )?\d\d:\d\d)")
                .expect("a fixed pattern")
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

    /// A program's file as one stamp, its path, time and size: a new build of it is new code
    pub fn stamp_of(program: &Path) -> String {
        let stamp = fs::metadata(program)
            .ok()
            .map(|file| (file.modified().ok(), file.len()));
        format!("{}:{stamp:?}", program.display())
    }

    fn state(&self) -> std::path::PathBuf {
        DevHome::of(&self.waits.ship.q.tools).join("state")
    }

    /// The lane's id: its queue folder, its stop and its key in the holds
    fn id(&self) -> String {
        self.waits.ship.lane.folder.clone()
    }

    /// The lane's state name: the usage gate's, and its idle mark's (.queue-idle, .bugs-idle, .tools-idle)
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

    pub fn unstop(&mut self) {
        Holds::set_text(&self.state(), Kind::Stopped, &self.id(), "");
    }

    /// The gate's ask (gate.rs: the build's cost, the other runners' claims, then `usage --gate`), in this process
    pub fn gate(&mut self) -> bool {
        self.asked = fs::metadata(self.state().join("queue.log")).map_or(0, |log| log.len());
        let (tools, name) = (self.waits.ship.q.tools.clone(), self.name().to_string());
        GateAsk::ask_at(&tools, &name, &mut |line| self.waits.say(line))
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

    /// The board's Gate box writes gate.json; a new VIP mark ends the wait too, and so does a source that opens (the credit, an
    /// Antigravity pool, a new order) so the lane runs off the subscription: no wait decided in an earlier pass holds on
    pub fn gate_file(&mut self) -> String {
        let off = LaneStart(&self.waits.ship).off_subscription();
        fs::read_to_string(self.state().join("gate.json")).unwrap_or_default()
            + &Vip(&self.waits.ship.q).text(&self.id())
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

    /// This program's own file
    pub fn code(&mut self) -> String {
        std::env::current_exe().map_or(String::new(), |program| Self::stamp_of(&program))
    }

    /// The lane's own tmux session is asked to start again
    pub fn restart_me(&mut self) {
        let tmux = LANES
            .iter()
            .find(|lane| lane.1 == self.name())
            .map_or(LANES[0].4, |lane| lane.4);
        crate::control::World::ask_restart(&self.waits.ship.q.tools, &[tmux]);
    }
}

/// A real world that has a pass's: it is a `PassWorld` by it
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
    fn unstop(&mut self) {
        self.pass().unstop();
    }
    fn gate(&mut self) -> bool {
        self.pass().gate()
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
