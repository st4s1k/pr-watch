// A runner's ask at the usage gate before its next build, `prw-dev run gate-ask` (it was runner/ts/gateask.mjs and
// devboard/hooks/gateroom.ts): `usage --gate` with that build's cost and what the other runners' builds still spend, from the
// dev board's own read (progress::data), so the runners and the board never differ. The room (the maintainer, 2026-10-13: "how
// about hysteresis, in devboard and pr watch?", then "yes" to room for the next build rather than a fixed band): a build starts
// only when the week used, what the builds running still spend and its own cost fit under the pause line. The runners ask one at
// a time (state/.gate-ask), and one the gate lets go leaves a claim (state/.gate-claims.json) that the others count until its
// build shows: three runners woken at once never all start. A read that fails is said and the gate looks at the week alone;
// when builds may use the whole week (gate.json's mode) there is no read. The tools loop asks in its own process (`ask_at`).
use super::cmd::panic_line;
use crate::reader::gaterule::{Gate, Mode};
use crate::ship::world::Real as Ship;
use crate::ship::World as _;
use jiff::Timestamp;
use serde::Serialize;
use serde_json::{json, Map, Value};
use std::fs;
use std::io::Write as _;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::path::{Path, PathBuf};
use std::time::Duration;

const STALE: Duration = Duration::from_secs(180); // an ask's lock older than this: its runner died mid-ask
const LOOK: u64 = 1; // seconds between two looks at a lock another runner holds
const CLAIM_MINUTES: i64 = 60; // a claim counts this long at most
const LOCK: &str = ".gate-ask";
const CLAIMS: &str = ".gate-claims.json";
const QUEUES: [&str; 5] = ["queue", "bugs", "testfix", "tools", "refactor"]; // the five runners, by their state names

/// A runner's claim on room: the item its gate let go, its cost (M units) and when (ISO). Between the gate and its build session
/// the runner grooms, fetches and waits for its ship, minutes in which no build of it shows: the claim counts for the other
/// runners until that item builds or leaves its list, at most an hour
#[derive(Debug, Serialize)]
pub struct Claim {
    pub title: String,
    pub cost: f64,
    pub at: String,
}

/// What an ask reads and does: the runner's say and sleep, the board's read (why not, when it cannot be read), the usage tool's
/// answer to the figures (true: there is room) and the clock
pub trait GateWorld {
    fn say(&mut self, line: &str);
    fn sleep(&mut self, seconds: u64);
    fn board(&mut self) -> Result<Value, String>;
    fn usage(&mut self, figures: &[String]) -> bool;
    fn now(&mut self) -> Timestamp;
}

/// A runner's queued items in the board's read; the feature runner's are at the top
fn items<'a>(board: &'a Value, lane: &str) -> &'a [Value] {
    let queue = if lane == "queue" { &board["queue"] } else { &board[lane]["queue"] };
    crate::read::list(&queue["next"])
}

/// An Antigravity build spends nothing of the Claude week: the runner picked it, its switch is on and no refusal wait is ahead
fn on_agy(board: &Value, lane: &str, now: Timestamp) -> bool {
    let env = if lane == "queue" { "" } else { lane };
    let ahead = board["antigravity_until"].as_f64().unwrap_or(0.0) * 1000.0 > now.as_millisecond() as f64;
    board["settings"][env]["source"] == "antigravity" && board["antigravity_on"] == true && !ahead
}

/// What a build in flight still spends, M units
fn still(item: &Value) -> f64 {
    crate::room::still(item["cost"].as_f64().unwrap_or(0.0), item["spent"].as_f64().unwrap_or(0.0))
}

/// A claim another runner's build does not show yet, M units: under an hour old, its item still listed and not building
fn waiting(claim: &Value, items: &[Value], now: Timestamp) -> f64 {
    let fresh = claim["at"].as_str().and_then(|at| at.parse::<Timestamp>().ok()).is_some_and(|at| now.duration_since(at).as_mins() < CLAIM_MINUTES);
    let listed = items.iter().any(|i| i["title"] == claim["title"] && i["building"] != true);
    if fresh && claim["title"].is_string() && listed { claim["cost"].as_f64().unwrap_or(0.0) } else { 0.0 }
}

/// What a runner hands `usage --gate` before its next build, in % of the week: that build's cost (its item's figure in the
/// board's read; one part of an item built in parts) and what the builds running in the other runners still spend, their
/// claims too (a runner on Antigravity adds none); and the claim it leaves when the gate lets it go. No figures when the week's
/// unit is not known: the gate looks at the week alone
pub fn gate_room(board: &Value, lane: &str, claims: &Value, now: Timestamp) -> (Vec<String>, Option<Claim>) {
    let Some(unit) = board["usage"]["week_unit"].as_f64().filter(|unit| *unit != 0.0) else { return (vec![], None) };
    let others = QUEUES.iter().filter(|other| **other != lane && !on_agy(board, other, now));
    let running: f64 = others.map(|other| {
        let listed = items(board, other);
        listed.iter().filter(|i| i["building"] == true).map(still).sum::<f64>() + waiting(&claims[*other], listed, now)
    }).sum();
    let pct = |units: f64| format!("{}", (units / unit * 1000.0).round() / 1000.0 + 0.0); // + 0.0: no builds at all sum to -0, said "0"
    let next = items(board, lane).iter().find(|i| i["building"] != true);
    let cost = next.and_then(|i| i["cost"].as_f64()).unwrap_or(0.0);
    let claim = next.map(|i| Claim { title: i["title"].as_str().unwrap_or("").to_string(), cost, at: now.strftime("%Y-%m-%dT%H:%M:%S%.3fZ").to_string() });
    (["--cost".to_string(), pct(cost), "--running".to_string(), pct(running)].to_vec(), claim)
}

/// A JSON record in state/, empty when there is none or it cannot be read
fn record(state: &Path, name: &str) -> Map<String, Value> {
    let read: Option<Value> = fs::read_to_string(state.join(name)).ok().and_then(|text| serde_json::from_str(&text).ok());
    read.and_then(|read| read.as_object().cloned()).unwrap_or_default()
}

/// The runner's claim kept when the gate let it go with an item, else taken away; `ok` back
fn settle(state: &Path, lane: &str, ok: bool, claim: Option<Claim>) -> bool {
    let mut claims = record(state, CLAIMS);
    match claim.filter(|_| ok) {
        Some(claim) => claims.insert(lane.to_string(), json!(claim)),
        None => claims.remove(lane),
    };
    let _ = fs::write(state.join(CLAIMS), Value::Object(claims).to_string()); // not written: the others count no claim of it
    ok
}

/// The ask's lock, gone when its holder ends, a panic too
struct Turn(PathBuf);

impl Drop for Turn {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// This runner's turn to ask: the lock taken, another runner's waited for; a lock left by a runner that died is taken over.
/// None with no state/ to lock in, or a dead lock that stays: it asks on its own
fn turn(state: &Path, w: &mut dyn GateWorld) -> Option<Turn> {
    let lock = state.join(LOCK);
    loop {
        match fs::create_dir(&lock) {
            Ok(()) => return Some(Turn(lock)),
            Err(why) if why.kind() != std::io::ErrorKind::AlreadyExists => return None,
            Err(_) => {}
        }
        let age = fs::metadata(&lock).and_then(|at| at.modified()).ok().map(|at| at.elapsed().unwrap_or_default());
        if !age.is_some_and(|age| age > STALE) {
            w.sleep(LOOK);
        } else if fs::remove_dir_all(&lock).or_else(|_| fs::remove_file(&lock)).is_err() {
            return None; // a dead lock that cannot be taken away: on its own, never a wait for ever
        }
    }
}

/// The usage gate's answer for the runner of `lane` (its state name), in the state folder `state`: true, there is room
pub fn ask(state: &Path, lane: &str, w: &mut dyn GateWorld) -> bool {
    if Gate::read(Some(&Value::Object(record(state, "gate.json")))).mode == Mode::Whole {
        let _ = fs::remove_file(state.join("gate-held.json")); // builds never wait: what the usage tool does for this mode
        return settle(state, lane, true, None);
    }
    let _turn = turn(state, w);
    let (figures, claim) = match w.board() {
        Ok(board) => gate_room(&board, lane, &Value::Object(record(state, CLAIMS)), w.now()),
        Err(why) => {
            w.say(&format!("the usage gate could not read the dev board ({why}): it looks at the week alone this time"));
            (vec![], None)
        }
    };
    let ok = w.usage(&figures);
    settle(state, lane, ok, claim)
}

/// A wait's words in queue.log as they are, with no time and no tag: the board and the loop read the room time there
fn log_wait(tools: &Path, why: &str) {
    if let Ok(mut log) = fs::OpenOptions::new().append(true).create(true).open(tools.join("state/queue.log")) {
        let _ = writeln!(log, "{why}");
    }
}

/// The real world of an ask in the tools folder `tools`
struct Real<'a> {
    tools: &'a Path,
    say: &'a mut dyn FnMut(&str),
}

impl GateWorld for Real<'_> {
    fn say(&mut self, line: &str) {
        (self.say)(line);
    }

    fn sleep(&mut self, seconds: u64) {
        std::thread::sleep(Duration::from_secs(seconds));
    }

    /// Read in this process: a read that fails in the program is the why
    fn board(&mut self) -> Result<Value, String> {
        catch_unwind(AssertUnwindSafe(|| crate::progress::data(self.tools))).map_err(|panic| panic_line(panic.as_ref()))
    }

    /// `usage --gate <figures>`, in this process. A usage tool that fails in the program: no build starts, said
    fn usage(&mut self, figures: &[String]) -> bool {
        let args = [&["--gate".to_string()], figures].concat();
        match catch_unwind(AssertUnwindSafe(|| crate::cmds::usage::run(self.tools, &args))) {
            Ok(Ok(_)) => true,
            Ok(Err(why)) => {
                log_wait(self.tools, &why);
                false
            }
            Err(panic) => {
                self.say(&format!("the usage gate could not be asked ({}): no build starts", panic_line(panic.as_ref())));
                false
            }
        }
    }

    fn now(&mut self) -> Timestamp {
        Timestamp::now()
    }
}

/// The ask of the runner of `lane` in the tools folder `tools`, for real; `say`: the runner's line in queue.log
pub fn ask_at(tools: &Path, lane: &str, say: &mut dyn FnMut(&str)) -> bool {
    ask(&tools.join("state"), lane, &mut Real { tools, say })
}

/// `prw-dev run gate-ask`: the ask of LANE's runner. Exit 0 there is room, 1 it waits (state/queue.log says why)
pub fn main(tools: &Path) -> i32 {
    let lane = std::env::var("LANE").unwrap_or_default();
    let mut ship = Ship::at(tools, "");
    if ask_at(tools, crate::ship::state_of(&lane), &mut |line| ship.say(line)) { 0 } else { 1 }
}

#[cfg(test)]
mod tests {
    use super::log_wait;
    use crate::loops::toolsworld::room_after;
    use std::fs;

    #[test]
    fn a_waits_words_reach_queue_log_as_the_loop_reads_them() {
        let tools = std::env::temp_dir().join(format!("prw-gate-wait-{}", std::process::id()));
        fs::create_dir_all(tools.join("state")).unwrap();
        let before = "2026-11-12 02:10 [bugs] started\n";
        fs::write(tools.join("state/queue.log"), before).unwrap();
        let why = "Build paused: the week is 91% used. Room about 11:31";
        log_wait(&tools, why);
        let log = fs::read(tools.join("state/queue.log")).unwrap();
        assert_eq!(String::from_utf8_lossy(&log), format!("{before}{why}\n"));
        assert_eq!(room_after(&log, before.len() as u64), "11:31");
        fs::remove_dir_all(&tools).unwrap();
    }
}
