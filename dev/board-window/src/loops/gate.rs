// A runner's ask at the usage gate before its next build, `prw-dev run gate-ask` (it was runner/ts/gateask.mjs and
// devboard/hooks/gateroom.ts): `usage --gate` with that build's cost and what the other runners' builds still spend, from the
// dev board's own typed read (`Progress::read`) by the board's own rule (room::running), so the runners and the board never differ. The room (the maintainer, 2026-10-13: "how
// about hysteresis, in devboard and pr watch?", then "yes" to room for the next build rather than a fixed band): a build starts
// only when the week used, what the builds running still spend and its own cost fit under the pause line. The runners ask one at
// a time (state/.gate-ask), and one the gate lets go leaves a claim (state/.gate-claims.json) that the others count until its
// build shows: three runners woken at once never all start. A read that fails is said and the gate looks at the week alone;
// when builds may use the whole week (gate.json's mode) there is no read. The tools loop asks in its own process (`ask_at`).
use super::cmd::LoopCmd;
use crate::cmds::devhome::DevHome;
use crate::reader::gaterule::{Gate, Mode};
use crate::ship::world::Real as Ship;
use crate::ship::World as _;
use crate::Error;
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
const LOCK: &str = ".gate-ask";
const CLAIMS: &str = ".gate-claims.json";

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
    fn board(&mut self) -> Result<Value, Error>;
    fn usage(&mut self, figures: &[String]) -> bool;
    fn now(&mut self) -> Timestamp;
}

/// The ask's lock, gone when its holder ends, a panic too
struct Turn(PathBuf);

impl Drop for Turn {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// The usage gate's ask: its figures, its claims, its turn, its answer
pub struct GateAsk;

impl GateAsk {
    /// What a runner hands `usage --gate` before its next build, in % of the week: that build's cost (its item's figure in the
    /// board's typed read `read`; one part of an item built in parts) and what the builds running in the other runners still spend,
    /// their claims too (room::running; a runner on Antigravity adds none); and the claim it leaves when the gate lets it go. No
    /// figures when the week's unit is not known: the gate looks at the week alone
    pub fn room(
        read: &Value,
        lane: &str,
        claims: &Value,
        now: Timestamp,
    ) -> (Vec<String>, Option<Claim>) {
        let Some(unit) = crate::read::usage(read)
            .week_unit
            .filter(|unit| *unit != 0.0)
        else {
            return (vec![], None);
        };
        let running = crate::room::Room::running(read, Some(lane), claims, now);
        let pct = |units: f64| format!("{}", (units / unit * 1000.0).round() / 1000.0 + 0.0); // + 0.0: no builds at all sum to -0, said "0"
        let rows = crate::read::queue(read, lane).rows;
        let next = rows.iter().find(|i| !i.building);
        let cost = next.and_then(|i| i.cost).unwrap_or(0.0);
        let claim = next.map(|i| Claim {
            title: i.title.clone(),
            cost,
            at: now.strftime("%Y-%m-%dT%H:%M:%S%.3fZ").to_string(),
        });
        (
            [
                "--cost".to_string(),
                pct(cost),
                "--running".to_string(),
                pct(running),
            ]
            .to_vec(),
            claim,
        )
    }

    /// A JSON record in state/, empty when there is none or it cannot be read
    fn record(state: &Path, name: &str) -> Map<String, Value> {
        let read: Option<Value> = fs::read_to_string(state.join(name))
            .ok()
            .and_then(|text| serde_json::from_str(&text).ok());
        read.and_then(|read| read.as_object().cloned())
            .unwrap_or_default()
    }

    /// The runner's claim kept when the gate let it go with an item, else taken away; `ok` back
    fn settle(state: &Path, lane: &str, ok: bool, claim: Option<Claim>) -> bool {
        let mut claims = Self::record(state, CLAIMS);
        match claim.filter(|_| ok) {
            Some(claim) => claims.insert(lane.to_string(), json!(claim)),
            None => claims.remove(lane),
        };
        let _ = fs::write(state.join(CLAIMS), Value::Object(claims).to_string()); // not written: the others count no claim of it
        ok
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
            let age = fs::metadata(&lock)
                .and_then(|at| at.modified())
                .ok()
                .map(|at| at.elapsed().unwrap_or_default());
            if !age.is_some_and(|age| age > STALE) {
                w.sleep(LOOK);
            } else if fs::remove_dir_all(&lock)
                .or_else(|_| fs::remove_file(&lock))
                .is_err()
            {
                return None; // a dead lock that cannot be taken away: on its own, never a wait for ever
            }
        }
    }

    /// The usage gate's answer for the runner of `lane` (its state name), in the state folder `state`: true, there is room
    pub fn ask(state: &Path, lane: &str, w: &mut dyn GateWorld) -> bool {
        Self::answer(state, lane, w, true)
    }

    /// The same answer with no claim left or taken away: a session that asks again whether the week has room (session/mod.rs)
    /// is no runner asking for its next build
    pub fn has_room(state: &Path, lane: &str, w: &mut dyn GateWorld) -> bool {
        Self::answer(state, lane, w, false)
    }

    /// The ask's answer; `claims`: the runner's claim is settled (kept when the gate lets it go, else taken away)
    fn answer(state: &Path, lane: &str, w: &mut dyn GateWorld, claims: bool) -> bool {
        let settle = |ok: bool, claim: Option<Claim>| {
            if claims {
                Self::settle(state, lane, ok, claim)
            } else {
                ok
            }
        };
        if Gate::read(Some(&Value::Object(Self::record(state, "gate.json")))).mode == Mode::Whole {
            let _ = fs::remove_file(state.join("gate-held.json")); // builds never wait: what the usage tool does for this mode
            return settle(true, None);
        }
        let _turn = Self::turn(state, w);
        let (figures, claim) = match w.board() {
            Ok(board) => Self::room(
                &board,
                lane,
                &Value::Object(Self::record(state, CLAIMS)),
                w.now(),
            ),
            Err(why) => {
                w.say(&format!("the usage gate could not read the dev board ({why}): it looks at the week alone this time"));
                (vec![], None)
            }
        };
        let ok = w.usage(&figures);
        settle(ok, claim)
    }

    /// A wait's words in queue.log as they are, with no time and no tag: the board and the loop read the room time there
    fn log_wait(tools: &Path, why: &str) {
        if let Ok(mut log) = fs::OpenOptions::new()
            .append(true)
            .create(true)
            .open(DevHome::of(&tools).join("state/queue.log"))
        {
            let _ = writeln!(log, "{why}");
        }
    }

    /// The ask of the runner of `lane` in the tools folder `tools`, for real; `say`: the runner's line in queue.log
    pub fn ask_at(tools: &Path, lane: &str, say: &mut dyn FnMut(&str)) -> bool {
        Self::ask(
            &DevHome::of(&tools).join("state"),
            lane,
            &mut Real { tools, lane, say },
        )
    }

    /// Whether the usage gate has room now for the runner of `lane` in the tools folder `tools`, for real, and leaves no claim
    pub fn has_room_at(tools: &Path, lane: &str, say: &mut dyn FnMut(&str)) -> bool {
        Self::has_room(
            &DevHome::of(&tools).join("state"),
            lane,
            &mut Real { tools, lane, say },
        )
    }

    /// `prw-dev run gate-ask`: the ask of LANE's runner. Exit 0 there is room, 1 it waits (state/queue.log says why)
    pub fn main(tools: &Path) -> i32 {
        let lane = std::env::var("LANE").unwrap_or_default();
        let mut ship = Ship::at(tools, "");
        if Self::ask_at(
            tools,
            crate::ship::lane::Lane::state_of(&lane),
            &mut |line| ship.say(line),
        ) {
            0
        } else {
            1
        }
    }
}

/// The real world of an ask of `lane` in the tools folder `tools`
struct Real<'a> {
    tools: &'a Path,
    lane: &'a str, // whose ask it is: the line mode keeps each runner's wait apart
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
    fn board(&mut self) -> Result<Value, Error> {
        catch_unwind(AssertUnwindSafe(|| {
            crate::progress::Progress::read(self.tools)
        }))
        .map_err(|panic| Error::Failed(LoopCmd::panic_line(panic.as_ref())))
    }

    /// `usage --gate <figures> --lane <lane>`, in this process. A usage tool that fails in the program: no build starts, said
    fn usage(&mut self, figures: &[String]) -> bool {
        let args = [
            &["--gate".to_string()],
            figures,
            &["--lane".to_string(), self.lane.to_string()],
        ]
        .concat();
        match catch_unwind(AssertUnwindSafe(|| {
            crate::cmds::usage::World::run(self.tools, &args)
        })) {
            Ok(Ok(_)) => true,
            Ok(Err(why)) => {
                GateAsk::log_wait(self.tools, &why.to_string());
                false
            }
            Err(panic) => {
                self.say(&format!(
                    "the usage gate could not be asked ({}): no build starts",
                    LoopCmd::panic_line(panic.as_ref())
                ));
                false
            }
        }
    }

    fn now(&mut self) -> Timestamp {
        Timestamp::now()
    }
}

#[cfg(test)]
#[path = "tests/gate.rs"]
mod tests;
