// What every runner's real world shares (the tools loop's toolsworld.rs and the build loop's buildworld.rs; it was the pass's
// half of runner/ts/waitsworld.mjs): a pass's world read and written for real, and the lane's queue as a loop reads it: the
// items it can build now by the queue rule (reader/order.rs, the rule the board shows), the VIP marks, the items added since
// the last look. The lane is the ship world's (`ship.lane`): its id is its queue folder, its stop and its key in the holds;
// its state name is the usage gate's, the turn's and the marks file's. The code stamp is this program's file.
use super::gate;
use super::pass::PassWorld;
use super::tools::Pick;
use crate::cmds::lanemark::LaneMark;
use crate::cmds::queuedir;
use crate::control::holds::{Holds, Kind};
use crate::control::originlock::Origin;
use crate::queue::vip::Vip;
use crate::reader::doctors::LANES;
use crate::reader::items::{self, Item};
use crate::reader::queue::{known, text_in, At};
use crate::reader::order::Order;
use crate::reader::parts::Parts;
use crate::reader::{parts, vipneeds, Kept};
use crate::session::world::{Flags, Real as Waits};
use crate::session::World as _;
use crate::ship::lane::Lane;
use crate::ship::world::Real as Ship;
use jiff::{Timestamp, Zoned};
use serde_json::Value;
use regex::Regex;
use std::fs;
use std::sync::LazyLock;
use std::path::Path;

/// A pass's real world: a session's world for the waits (its ship world has the lane), and queue.log's size before the gate's
/// last ask (its note came after)
pub struct Pass {
    pub waits: Waits,
    asked: u64,
}

/// The queued items of the lane that wait for no need, in file order (reader/queue.rs holds back the same rows)
pub fn buildable(ship: &Ship, kept: &mut Kept) -> Vec<Item> {
    let queue = &ship.q.pairs.root;
    let found: Vec<Item> = items::folder(kept, queue, &ship.lane.folder).rows.into_iter().map(|(item, ..)| item).collect();
    let known = found.iter().any(|item| !item.needs.is_empty()).then(|| known(kept, queue)); // a lane with no needs reads nothing more
    let Some(known) = known else { return found };
    let done = |id: &str| known.get(id).is_some_and(|(_, at)| *at == At::Done);
    found.into_iter().filter(|item| parts::unmet(&item.needs, done, |id| text_in(kept, queue, &known, id)).is_empty()).collect()
}

/// The item as a loop takes it: its file, its title, its whole text and its size
pub fn pick_of(ship: &Ship, item: &Item) -> Pick {
    Pick { name: format!("{}.json", item.id), title: item.title.clone(), text: ship.words(&ship.lane.folder, &item.id).unwrap_or_default(), size: item.size.word().to_string() }
}

/// `free` in the order the runner picks them, at the lane's saved turn
pub fn ordered(ship: &Ship, kept: &mut Kept, free: &[Item]) -> Vec<Pick> {
    let turn = Order::saved_turn(kept, &ship.q.tools.join("state"), &ship.lane.folder, Lane::state_of(&ship.lane.env));
    Order { items: free, turn, now: Timestamp::now() }.picks().into_iter().map(|at| pick_of(ship, &free[at])).collect()
}

/// The first item of the queue folder by the queue rule; none when no item can be built now
pub fn first_item(ship: &Ship) -> Option<Pick> {
    let mut kept = Kept::default();
    let free = buildable(ship, &mut kept);
    ordered(ship, &mut kept, &free).into_iter().next()
}

/// The first file of the queue folder that cannot be read as an item, in the read's own words; "" when each reads
pub fn unread_line(ship: &Ship) -> String {
    items::folder(&mut Kept::default(), &ship.q.pairs.root, &ship.lane.folder).bad.into_iter().next().unwrap_or_default()
}

/// The first VIP item this lane can build now: a mark of its own or an item a mark of any lane needs (reader/vipneeds.rs), with
/// no need of its own left and not one `skip` names by its title (being shipped, or the other builder's). The marks whose item
/// left the queue are dropped first
pub fn vip_item(ship: &Ship, skip: &dyn Fn(&str) -> bool) -> Option<Pick> {
    let (q, lane) = (&ship.q, ship.lane.folder.as_str());
    let queued: Vec<String> = q.items_in("queued", lane).into_iter().map(|item| item.name).collect();
    Vip(q).live(lane, &queued);
    let mut kept = Kept::default();
    let lifted = vipneeds::lifted(&mut kept, &q.tools);
    if lifted.is_empty() {
        return None;
    }
    let free = buildable(ship, &mut kept);
    lifted.iter().find_map(|id| free.iter().find(|item| item.id == *id && !skip(&item.title))).map(|item| pick_of(ship, item))
}

/// That item's build ended: its mark is gone, unless its text says more parts are to build
pub fn vip_done(ship: &Ship, name: &str) {
    let (id, lane) = (name.strip_suffix(".json").unwrap_or(name), ship.lane.folder.as_str());
    if !ship.words(lane, id).is_some_and(|text| Parts::more(&text)) {
        let _ = Vip(&ship.q).done(lane, id); // not written: the mark of an item gone is dropped at the next look
    }
}

/// The titles of the items added since the last look (hand-written ones committed first, the queue branch pulled and pushed);
/// the first look only notes the files there are (state/queue-seen-<lane>.json)
pub fn new_items(ship: &Ship) -> Vec<String> {
    let (q, lane) = (&ship.q, ship.lane.folder.as_str());
    if let Err(why) = queuedir::run_on(q, &["sync".to_string()]) {
        q.say(&why.to_string());
    }
    let all = q.items_in("queued", lane);
    let file = ship.state(&format!("queue-seen-{lane}.json"));
    let seen: Option<Vec<String>> = fs::read_to_string(&file).ok().and_then(|text| serde_json::from_str(&text).ok());
    let names: Vec<&str> = all.iter().map(|item| item.name.as_str()).collect();
    let _ = fs::write(&file, serde_json::to_string(&names).unwrap_or_default());
    let Some(seen) = seen else { return vec![] };
    let stem = |name: &str| name.strip_suffix(".item").or_else(|| name.strip_suffix(".json")).unwrap_or(name).to_string(); // a file turned into a pair is not new
    let seen: Vec<String> = seen.iter().map(|name| stem(name)).collect();
    all.into_iter().filter(|item| !seen.contains(&item.name)).map(|item| item.title).collect()
}

/// The room time in the gate's note that came after `asked` bytes of queue.log (`log`), as the board reads it; "" when it left
/// none. A log moved at midnight starts over
pub fn room_after(log: &[u8], asked: u64) -> String {
    static GATE_NOTE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^Build waits for room:").expect("a fixed pattern"));
    static ROOM: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?:Room about|On pace again about|No pause from) ((?:\w+ )?\d\d:\d\d)").expect("a fixed pattern"));
    let from = usize::try_from(asked).ok().filter(|from| *from <= log.len()).unwrap_or(0);
    let text = String::from_utf8_lossy(&log[from..]);
    let note = text.lines().rev().find(|line| GATE_NOTE.is_match(line));
    note.and_then(|note| ROOM.captures(note)).map_or(String::new(), |c| c[1].to_string())
}

/// The lane's "pause here" title from its own marks file only (state/lane-<lane>.json, kind pause-here); "" when none
pub fn pause_mark(ship: &Ship) -> String {
    let state = ship.q.tools.join("state");
    let file = state.join(LaneMark::file_name(&state, Lane::state_of(&ship.lane.env)));
    let marks: Option<Value> = fs::read_to_string(file).ok().and_then(|text| serde_json::from_str(&text).ok());
    marks.as_ref().and_then(|marks| marks["pause-here"].as_str()).unwrap_or("").to_string()
}

/// A program's file as one stamp, its path, time and size: a new build of it is new code
pub fn stamp_of(program: &Path) -> String {
    let stamp = fs::metadata(program).ok().map(|file| (file.modified().ok(), file.len()));
    format!("{}:{stamp:?}", program.display())
}

impl Pass {
    /// The pass's world of this tools folder; LANE says the runner
    pub fn at(tools: &Path) -> Pass {
        Pass { waits: Waits::at(tools, tools, Flags::default()), asked: 0 }
    }

    fn state(&self) -> std::path::PathBuf {
        self.waits.ship.q.tools.join("state")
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
        gate::ask_at(&tools, &name, &mut |line| self.waits.say(line))
    }

    pub fn now(&mut self) -> Zoned {
        Zoned::now()
    }

    pub fn room(&mut self) -> String {
        room_after(&fs::read(self.state().join("queue.log")).unwrap_or_default(), self.asked)
    }

    /// The board's Gate box writes gate.json; a new VIP mark ends the wait too
    pub fn gate_file(&mut self) -> String {
        fs::read_to_string(self.state().join("gate.json")).unwrap_or_default() + &Vip(&self.waits.ship.q).text(&self.id())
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
        let _ = if on { fs::write(mark, "") } else { fs::remove_file(mark) };
    }

    pub fn pause_mark(&mut self) -> String {
        pause_mark(&self.waits.ship)
    }

    pub fn wait_now(&mut self) -> String {
        Holds::read(&self.state()).waiting.get(&self.id()).cloned().unwrap_or_default()
    }

    pub fn waiting(&mut self, why: &str) {
        self.waits.waiting(why);
    }

    /// This program's own file
    pub fn code(&mut self) -> String {
        std::env::current_exe().map_or(String::new(), |program| stamp_of(&program))
    }

    /// The lane's own tmux session is asked to start again
    pub fn restart_me(&mut self) {
        let tmux = LANES.iter().find(|lane| lane.1 == self.name()).map_or(LANES[0].4, |lane| lane.4);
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
mod tests {
    use super::room_after;

    #[test]
    fn the_room_time_is_the_last_gate_note_after_the_ask() {
        let before = "Build waits for room: 80% of the week used. Room about 09:00\n";
        let log = format!("{before}2026-11-11 11:10 [tools] started\nBuild waits for room: Room about Thu 14:20\nBuild waits for room: the week is 91% used. Room about 11:31\n");
        assert_eq!(room_after(log.as_bytes(), before.len() as u64), "11:31");
        assert_eq!(room_after(before.as_bytes(), before.len() as u64), ""); // the ask left no note
        assert_eq!(room_after(before.as_bytes(), 9000), "09:00"); // a log moved at midnight starts over
    }
}
