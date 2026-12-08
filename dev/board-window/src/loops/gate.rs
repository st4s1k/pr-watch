use super::cmd::LoopCmd;
use crate::cmds::devhome::DevHome;
use crate::reader::gaterule::{Gate, Mode};
use crate::reader::items::Size;
use crate::reader::queue::QueueRow;
use crate::reader::sources::Step;
use crate::ship::release::ShipRelease as _;
use crate::ship::world::Real as Ship;
use crate::Error;
use jiff::Timestamp;
use serde::Serialize;
use serde_json::{json, Map, Value};
use std::fs;
use std::io::Write as _;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::path::{Path, PathBuf};
use std::time::Duration;

const STALE: Duration = Duration::from_secs(180);
const LOOK: u64 = 1;
const LOCK: &str = ".gate-ask";
const CLAIMS: &str = ".gate-claims.json";

#[derive(Debug, Serialize)]
pub struct Claim {
    pub title: String,
    pub cost: f64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub part: Option<u32>,
    pub at: String,
}

pub trait GateWorld {
    fn say(&mut self, line: &str);
    fn sleep(&mut self, seconds: u64);
    fn board(&mut self) -> Result<Value, Error>;
    fn usage(&mut self, figures: &[String]) -> bool;
    fn now(&mut self) -> Timestamp;
}

struct Turn(PathBuf);

impl Drop for Turn {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

pub struct GateAsk;

impl GateAsk {
    fn pct(units: f64, unit: f64) -> String {
        format!("{}", (units / unit * 1000.0).round() / 1000.0 + 0.0)
    }

    fn stages_off_subscription(board: &Value, lane: &str, row: &QueueRow, now: Timestamp) -> bool {
        if row.on_subscription() || board["settings"].is_null() {
            return false;
        }
        let set = crate::read::settings(board);
        let size = row.size.map_or("", Size::word);
        ["plan", "build", "review"]
            .iter()
            .all(|stage| set.first_step(lane, stage, size, now).0 != Step::Subscription)
    }

    fn running_figures(read: &Value, lane: &str, claims: &Value, now: Timestamp) -> Vec<String> {
        let Some(unit) = crate::read::usage(read)
            .week_unit
            .filter(|unit| *unit != 0.0)
        else {
            return vec![];
        };
        let running = crate::room::Room::running(read, Some(lane), claims, now);
        [
            "--cost".to_string(),
            "0".to_string(),
            "--running".to_string(),
            Self::pct(running, unit),
        ]
        .to_vec()
    }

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
        let next = crate::room::Room::claimable(read, lane);
        if next.as_ref().is_some_and(|(row, _)| !row.on_subscription()) {
            return (vec![], None);
        }
        let running = crate::room::Room::running(read, Some(lane), claims, now);
        let cost = next.as_ref().map_or(0.0, |(i, _)| i.claim_cost());
        let claim = next.map(|(i, part)| Claim {
            title: i.title,
            cost,
            part,
            at: now.strftime("%Y-%m-%dT%H:%M:%S%.3fZ").to_string(),
        });
        (
            [
                "--cost".to_string(),
                Self::pct(cost, unit),
                "--running".to_string(),
                Self::pct(running, unit),
            ]
            .to_vec(),
            claim,
        )
    }

    fn record(state: &Path, name: &str) -> Map<String, Value> {
        let read: Option<Value> = fs::read_to_string(state.join(name))
            .ok()
            .and_then(|text| serde_json::from_str(&text).ok());
        read.and_then(|read| read.as_object().cloned())
            .unwrap_or_default()
    }

    fn settle(state: &Path, lane: &str, ok: bool, claim: Option<Claim>) -> bool {
        let mut claims = Self::record(state, CLAIMS);
        match claim.filter(|_| ok) {
            Some(claim) => claims.insert(lane.to_string(), json!(claim)),
            None => claims.remove(lane),
        };
        let _ = fs::write(state.join(CLAIMS), Value::Object(claims).to_string());
        ok
    }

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
            if age.is_none_or(|age| age <= STALE) {
                w.sleep(LOOK);
            } else if fs::remove_dir_all(&lock)
                .or_else(|_| fs::remove_file(&lock))
                .is_err()
            {
                return None;
            }
        }
    }

    pub fn ask(state: &Path, lane: &str, w: &mut dyn GateWorld) -> bool {
        Self::answer(state, lane, w, true)
    }

    pub fn has_room(state: &Path, lane: &str, w: &mut dyn GateWorld) -> bool {
        Self::answer(state, lane, w, false)
    }

    fn answer(state: &Path, lane: &str, w: &mut dyn GateWorld, claims: bool) -> bool {
        let settle = |ok: bool, claim: Option<Claim>| {
            if claims {
                Self::settle(state, lane, ok, claim)
            } else {
                ok
            }
        };
        if Gate::read(Some(&Value::Object(Self::record(state, "gate.json")))).mode == Mode::Whole {
            let _ = fs::remove_file(state.join("gate-held.json"));
            return settle(true, None);
        }
        let _turn = Self::turn(state, w);
        let (figures, claim) = match w.board() {
            Ok(board) => {
                let now = w.now();
                let recorded = Value::Object(Self::record(state, CLAIMS));
                let next = crate::room::Room::claimable(&board, lane);
                if let Some((row, _)) = next.as_ref().filter(|(row, _)| !row.on_subscription()) {
                    if claims && Self::stages_off_subscription(&board, lane, row, now) {
                        return settle(true, None);
                    }
                    (Self::running_figures(&board, lane, &recorded, now), None)
                } else {
                    Self::room(&board, lane, &recorded, now)
                }
            }
            Err(why) => {
                w.say(&format!("the usage gate could not read the dev board ({why}): it looks at the week alone this time"));
                (vec![], None)
            }
        };
        let ok = w.usage(&figures);
        settle(ok, claim)
    }

    fn log_wait(tools: &Path, why: &str) {
        if let Ok(mut log) = fs::OpenOptions::new()
            .append(true)
            .create(true)
            .open(DevHome::of(tools).join("state/queue.log"))
        {
            let _ = writeln!(log, "{why}");
        }
    }

    pub fn ask_at(tools: &Path, lane: &str, say: &mut dyn FnMut(&str)) -> (bool, String) {
        let mut world = Real {
            tools,
            lane,
            say,
            log: true,
            refused: String::new(),
        };
        let open = Self::ask(&DevHome::of(tools).join("state"), lane, &mut world);
        (open, world.refused)
    }

    pub fn has_room_at(tools: &Path, lane: &str, say: &mut dyn FnMut(&str)) -> bool {
        Self::room_at(tools, lane, say, true)
    }

    pub fn has_room_quiet_at(tools: &Path, lane: &str, say: &mut dyn FnMut(&str)) -> bool {
        Self::room_at(tools, lane, say, false)
    }

    fn room_at(tools: &Path, lane: &str, say: &mut dyn FnMut(&str), log: bool) -> bool {
        Self::has_room(
            &DevHome::of(tools).join("state"),
            lane,
            &mut Real {
                tools,
                lane,
                say,
                log,
                refused: String::new(),
            },
        )
    }

    pub fn main(tools: &Path) -> i32 {
        let lane = std::env::var("LANE").unwrap_or_default();
        let ship = Ship::at(tools, "");
        let (open, _) = Self::ask_at(
            tools,
            crate::ship::lane::Lane::state_of(&lane),
            &mut |line| ship.say(line),
        );
        i32::from(!open)
    }
}

struct Real<'a> {
    tools: &'a Path,
    lane: &'a str,
    say: &'a mut dyn FnMut(&str),
    log: bool,
    refused: String,
}

impl GateWorld for Real<'_> {
    fn say(&mut self, line: &str) {
        (self.say)(line);
    }

    fn sleep(&mut self, seconds: u64) {
        std::thread::sleep(Duration::from_secs(seconds));
    }

    fn board(&mut self) -> Result<Value, Error> {
        catch_unwind(AssertUnwindSafe(|| {
            crate::progress::Progress::read(self.tools)
        }))
        .map_err(|panic| Error::Failed(LoopCmd::panic_line(panic.as_ref())))
    }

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
                self.refused = why.to_string();
                if self.log {
                    GateAsk::log_wait(self.tools, &self.refused);
                }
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
