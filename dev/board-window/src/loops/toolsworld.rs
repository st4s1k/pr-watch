// The tools loop's world (tools.rs), read and written for real (it was runner/ts/toolsworld.mjs, with the pass's half of
// waitsworld.mjs): the landing's world (toolsland/world.rs: git in the pr-watch repo, the item's worktree, the queue folder,
// tools-flight, the check, the push) and a session's (session/world.rs: the holds, the health check, the login). On top of
// them: the usage gate, asked through node's part `gate-ask` until the build loop's slice; the lock on origin; the queue's
// first item by the queue rule (reader/order.rs, the rule the board shows) and the VIP marks; the groom, the old inbox, the
// plan files. The landing, the groom, the old inbox's add and the flight run in this process. Its code stamp is this program's
// file: a new build of it is new code.
use super::pass::PassWorld;
use super::plan::Ask;
use super::tools::{Pick, ToolsWorld};
use crate::cmds::{groom, lanemark, queueadd, queuedir};
use crate::control::holds::{self, Kind};
use crate::control::originlock::{self, Origin};
use crate::control::{self, runners};
use crate::queue::text::title_of_text;
use crate::queue::{vip, Queue};
use crate::reader::items::{self, Item};
use crate::reader::lanes::{room_at, GATE_NOTE};
use crate::reader::queue::{known, text_in, At};
use crate::reader::{order, parts, vipneeds, Kept};
use crate::session::agy::Pool;
use crate::session::world::{Flags, Real as Waits};
use crate::session::{cmd::start, settingsline, waits, End, Opts, World as _};
use crate::ship::macwait::{self, Hold};
use crate::ship::world::{more_parts, Real as Ship};
use crate::toolsland::world::Real as Land;
use crate::toolsland::{self, LandWorld};
use jiff::{Timestamp, Zoned};
use serde_json::Value;
use std::fs;
use std::path::Path;
use std::process::Stdio;

const LANE: &str = "tools"; // the lane's id, its queue folder and its state name
const IDLE: &str = ".tools-idle"; // the empty queue was said
const SEEN: &str = "queue-seen-tools.json"; // the files the groom has looked at

/// The real world of the tools loop: one landing's world for every landing, a session's for the waits, and queue.log's size
/// before the gate's last ask (its note came after)
pub struct Real {
    land: Land,
    waits: Waits,
    asked: u64,
}

/// The queued tools items that wait for no need, in file order (reader/queue.rs holds back the same rows)
fn buildable(ship: &Ship, kept: &mut Kept) -> Vec<Item> {
    let queue = &ship.q.root;
    let found: Vec<Item> = items::folder(kept, queue, LANE).rows.into_iter().map(|(item, ..)| item).collect();
    let known = found.iter().any(|item| !item.needs.is_empty()).then(|| known(kept, queue)); // a lane with no needs reads nothing more
    let Some(known) = known else { return found };
    let done = |id: &str| known.get(id).is_some_and(|(_, at)| *at == At::Done);
    found.into_iter().filter(|item| parts::unmet(&item.needs, done, |id| text_in(kept, queue, &known, id)).is_empty()).collect()
}

/// The item as the loop takes it: its file, its title, its whole text and its size
fn pick_of(ship: &Ship, item: &Item) -> Pick {
    Pick { name: format!("{}.json", item.id), title: item.title.clone(), text: ship.words(LANE, &item.id).unwrap_or_default(), size: item.size.word().to_string() }
}

/// The first item of the queue folder by the queue rule, at the lane's saved turn; none when no item can be built now
pub fn first_item(ship: &Ship) -> Option<Pick> {
    let mut kept = Kept::default();
    let free = buildable(ship, &mut kept);
    let turn = order::turn(&mut kept, &ship.q.tools.join("state"), LANE, LANE);
    let first = *order::order(&free, turn, Timestamp::now()).first()?;
    Some(pick_of(ship, &free[first]))
}

/// The first file of the queue folder that cannot be read as an item, in the read's own words; "" when each reads
pub fn unread_line(ship: &Ship) -> String {
    items::folder(&mut Kept::default(), &ship.q.root, LANE).bad.into_iter().next().unwrap_or_default()
}

/// The first VIP item this lane can build now: a mark of its own or an item a mark of any lane needs (reader/vipneeds.rs), with
/// no need of its own left. The marks whose item left the queue are dropped first
pub fn vip_item(ship: &Ship) -> Option<Pick> {
    let q = &ship.q;
    let queued: Vec<String> = q.items_in("queued", LANE).into_iter().map(|item| item.name).collect();
    vip::live(q, LANE, &queued);
    let mut kept = Kept::default();
    let lifted = vipneeds::lifted(&mut kept, &q.tools);
    if lifted.is_empty() {
        return None;
    }
    let free = buildable(ship, &mut kept);
    lifted.iter().find_map(|id| free.iter().find(|item| item.id == *id)).map(|item| pick_of(ship, item))
}

/// That item's build ended: its mark is gone, unless its text says more parts are to build
pub fn vip_done(ship: &Ship, name: &str) {
    let id = name.strip_suffix(".json").unwrap_or(name);
    if !ship.words(LANE, id).is_some_and(|text| more_parts(&text)) {
        let _ = vip::done(&ship.q, LANE, id); // not written: the mark of an item gone is dropped at the next look
    }
}

/// The titles of the items added since the last look (hand-written ones committed first, the queue branch pulled and pushed);
/// the first look only notes the files there are
pub fn new_items(ship: &Ship) -> Vec<String> {
    let q = &ship.q;
    if let Err(why) = queuedir::run_on(q, &["sync".to_string()]) {
        q.say(&why);
    }
    let all = q.items_in("queued", LANE);
    let file = ship.state(SEEN);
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
    let from = usize::try_from(asked).ok().filter(|from| *from <= log.len()).unwrap_or(0);
    let text = String::from_utf8_lossy(&log[from..]);
    let note = text.lines().rev().find(|line| GATE_NOTE.is_match(line));
    room_at(note.unwrap_or(""))
}

/// The gate's answer from how node's part `gate-ask` ended: exit 0 is room, 1 waits; any other end is why it could not be asked
pub fn gate_answer(code: Option<i32>) -> Result<bool, String> {
    match code {
        Some(0) => Ok(true),
        Some(1) => Ok(false),
        other => Err(format!("the usage gate could not be asked (exit {}): no build starts", other.map_or("none".to_string(), |code| code.to_string()))),
    }
}

/// The lane's "pause here" title from its own marks file only (state/lane-tools.json, kind pause-here); "" when none
pub fn pause_mark(state: &Path) -> String {
    let marks: Option<Value> = fs::read_to_string(state.join(lanemark::file_name(state, LANE))).ok().and_then(|text| serde_json::from_str(&text).ok());
    marks.as_ref().and_then(|marks| marks["pause-here"].as_str()).unwrap_or("").to_string()
}

/// A program's file as one stamp, its path, time and size: a new build of it is new code
pub fn stamp_of(program: &Path) -> String {
    let stamp = fs::metadata(program).ok().map(|file| (file.modified().ok(), file.len()));
    format!("{}:{stamp:?}", program.display())
}

/// The *.item files left in the old tools inbox (`dir`: inbox/tools/), by name: each with its title
pub fn old_inbox(dir: &Path) -> Vec<(String, String)> {
    let mut names: Vec<String> = fs::read_dir(dir).into_iter().flatten().filter_map(|entry| entry.ok()?.file_name().into_string().ok()).collect();
    names.retain(|name| name.ends_with(".item"));
    names.sort();
    let titled = |name: String| {
        let title = title_of_text(&fs::read_to_string(dir.join(&name)).unwrap_or_default());
        (name, title)
    };
    names.into_iter().map(titled).collect()
}

/// One of them through queue-add (no fold question: a runner's add asks none), then to done/ there, as <name>.failed when it
/// was refused. "" when queued, else the why: its last line of errors
pub fn take_old(q: &Queue, dir: &Path, name: &str) -> String {
    let stem = name.strip_suffix(".item").unwrap_or(name);
    let added = queueadd::add_on(q, &[stem.to_string(), dir.join(name).display().to_string(), "--lane".to_string(), LANE.to_string()]);
    let last = added.err.trim().lines().last().unwrap_or("").trim().to_string();
    let why = match (added.code, last.is_empty()) {
        (0, _) => String::new(),
        (_, true) => "queue-add failed".to_string(),
        (_, false) => last,
    };
    let _ = fs::create_dir_all(dir.join("done"));
    let _ = fs::rename(dir.join(name), dir.join("done").join(if why.is_empty() { name.to_string() } else { format!("{name}.failed") }));
    why
}

impl Real {
    /// The world of this tools folder; LANE says the runner (cmd.rs sets tools)
    pub fn at(tools: &Path) -> Real {
        Real { land: Land::at(tools), waits: Waits::at(tools, tools, Flags::default()), asked: 0 }
    }

    fn ship(&self) -> &Ship {
        &self.land.ship
    }

    fn tools(&self) -> &Path {
        &self.land.ship.q.tools
    }

    fn state(&self) -> std::path::PathBuf {
        self.tools().join("state")
    }

    fn inbox(&self) -> std::path::PathBuf {
        self.tools().join("inbox").join(LANE)
    }
}

impl PassWorld for Real {
    fn say(&mut self, line: &str) {
        self.waits.say(line);
    }

    fn sleep(&mut self, seconds: u64) {
        self.waits.sleep(seconds);
    }

    fn came(&mut self) -> bool {
        self.waits.came(LANE)
    }

    fn unstop(&mut self) {
        holds::set_text(&self.state(), Kind::Stopped, LANE, "");
    }

    /// Node's part `gate-ask` (gateask.mjs: the build's cost, the other runners' claims, then `usage --gate`). An ask that
    /// failed: no build starts, said
    fn gate(&mut self) -> bool {
        self.asked = fs::metadata(self.ship().state("queue.log")).map_or(0, |log| log.len());
        let ended = self.ship().node_part(&["gate-ask"]).stdin(Stdio::null()).status();
        gate_answer(ended.ok().and_then(|status| status.code())).unwrap_or_else(|why| {
            self.say(&why);
            false
        })
    }

    fn room(&mut self) -> String {
        room_after(&fs::read(self.ship().state("queue.log")).unwrap_or_default(), self.asked)
    }

    fn now(&mut self) -> Zoned {
        Zoned::now()
    }

    /// The board's Gate box writes gate.json; a new VIP mark ends the wait too
    fn gate_file(&mut self) -> String {
        fs::read_to_string(self.ship().state("gate.json")).unwrap_or_default() + &vip::text(&self.ship().q, LANE)
    }

    fn lock(&mut self) -> String {
        originlock::take(&Origin::real(self.tools()))
    }

    fn idle(&mut self) -> bool {
        self.ship().state(IDLE).exists()
    }

    fn set_idle(&mut self, on: bool) {
        let mark = self.ship().state(IDLE);
        let _ = if on { fs::write(mark, "") } else { fs::remove_file(mark) };
    }

    fn pause_mark(&mut self) -> String {
        pause_mark(&self.state())
    }

    fn wait_now(&mut self) -> String {
        holds::read(&self.state()).waiting.get(LANE).cloned().unwrap_or_default()
    }

    fn waiting(&mut self, why: &str) {
        self.waits.waiting(why);
    }

    /// This program's own file
    fn code(&mut self) -> String {
        std::env::current_exe().map_or(String::new(), |program| stamp_of(&program))
    }

    fn restart_me(&mut self) {
        control::ask_restart(self.tools(), &[runners::TOOLS]);
    }
}

impl ToolsWorld for Real {
    fn t(&self) -> String {
        self.land.t()
    }

    fn wt(&self) -> String {
        self.land.wt()
    }

    fn flight(&mut self, args: &[&str]) {
        self.land.flight(args);
    }

    /// In the worktree's tools: its paths as here
    fn session(&mut self, task: &str, label: &str, size: &str, ask: &Ask) -> End {
        let opts = Opts { size: size.to_string(), retry: ask.retry, plans: ask.plans.clone(), before: ask.before.clone(), ends: LANE.to_string(), ..Opts::default() };
        start(self.tools(), &self.land.in_tree(), task, label, opts)
    }

    fn read(&mut self, path: &str) -> String {
        self.land.read(path)
    }

    fn head(&mut self, dir: &str) -> String {
        self.land.head(dir)
    }

    fn part_path(&mut self, item: &str) -> String {
        self.land.part_path(item)
    }

    fn drop_part(&mut self, item: &str) {
        self.land.drop_part(item);
    }

    fn drop_tree(&mut self, branch: &str) {
        self.land.drop_tree(branch);
    }

    fn land(&mut self, item: &str, branch: &str) {
        toolsland::land(&mut self.land, item, branch);
    }

    fn park_item(&mut self, item: &str, branch: &str, why: &str) {
        toolsland::park_item(&mut self.land, item, branch, why);
    }

    fn settle_live(&mut self) {
        toolsland::settle_live(&mut self.land);
    }

    fn agy_on(&mut self) -> bool {
        settingsline::at(self.tools(), &[LANE.to_string(), "--source".to_string()], Pool::Claude) == "antigravity"
    }

    fn groom(&mut self, added: &[String]) {
        let words = if added.is_empty() { vec![LANE.to_string()] } else { [&[LANE.to_string(), LANE.to_string()], added].concat() };
        groom::main(self.tools(), &words);
    }

    fn turn(&mut self, item: &str) {
        let folder = self.ship().q.root.join(LANE).display().to_string();
        let (_, _, errors) = groom::run_on(&self.ship().q, &["turn".to_string(), folder, "queue".to_string(), item.to_string()]);
        self.land.errors(&errors);
    }

    fn first_item(&mut self) -> Option<Pick> {
        first_item(self.ship())
    }

    fn vip_item(&mut self) -> Option<Pick> {
        vip_item(self.ship())
    }

    fn vip_done(&mut self, name: &str) {
        vip_done(self.ship(), name);
    }

    fn unread_line(&mut self) -> String {
        unread_line(self.ship())
    }

    fn new_items(&mut self) -> Vec<String> {
        new_items(self.ship())
    }

    fn old_inbox(&mut self) -> Vec<(String, String)> {
        old_inbox(&self.inbox())
    }

    fn take_old(&mut self, name: &str) -> String {
        take_old(&self.ship().q, &self.inbox(), name)
    }

    fn branch_exists(&mut self, branch: &str) -> bool {
        self.land.branch_exists(branch)
    }

    fn fresh_tree(&mut self, branch: &str) -> bool {
        self.land.fresh_tree(branch)
    }

    fn prompt(&mut self) -> String {
        fs::read_to_string(self.tools().join("runner/prompt-tools.md")).unwrap_or_default()
    }

    fn plan_prompt(&mut self) -> String {
        fs::read_to_string(self.tools().join("runner/prompt-plan.md")).unwrap_or_default()
    }

    /// A new one: an earlier plan of the item is not read as this one
    fn plan_file(&mut self, slug: &str) -> String {
        let plans = self.ship().state("plans");
        let _ = fs::create_dir_all(&plans);
        let file = plans.join(format!("{LANE}-{slug}.md"));
        let _ = fs::remove_file(&file);
        file.display().to_string()
    }

    fn ready(&mut self) -> bool {
        waits::ready(&mut self.waits, LANE, "", false, &mut || false)
    }

    fn hold_while(&mut self) {
        macwait::hold_while(&mut self.land.ship, &mut Hold::default());
    }
}

#[cfg(test)]
mod tests {
    use super::room_after;

    #[test]
    fn the_room_time_is_the_last_gate_note_after_the_ask() {
        let before = "Build paused: 80% of the week used. Room about 09:00\n";
        let log = format!("{before}2026-11-11 11:10 [tools] started\nBuild waits for room: Room about Thu 14:20\nBuild paused: the week is 91% used. Room about 11:31\n");
        assert_eq!(room_after(log.as_bytes(), before.len() as u64), "11:31");
        assert_eq!(room_after(before.as_bytes(), before.len() as u64), ""); // the ask left no note
        assert_eq!(room_after(before.as_bytes(), 9000), "09:00"); // a log moved at midnight starts over
    }
}
