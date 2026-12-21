use super::cmd::LoopCmd;
use crate::cmds::devhome::DevHome;
use crate::cmds::files;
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
    fn usage(&mut self, figures: &[String]) -> Option<String>;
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

    fn chain(board: &Value, lane: &str, next: Option<&QueueRow>, now: Timestamp) -> Vec<Step> {
        let priced = next.and_then(|row| row.source);
        if board["settings"].is_null() {
            return vec![priced.unwrap_or(Step::Subscription)];
        }
        let size = next.and_then(|row| row.size).map_or("", Size::word);
        let steps =
            crate::snapshot::Snapshot::settings_of(board).ready_steps(lane, "build", size, now);
        if steps.is_empty() {
            return priced.into_iter().collect();
        }
        steps
    }

    fn paced(chain: Vec<Step>, gate_fallback: bool) -> Vec<Step> {
        if chain.first().is_some_and(|first| !first.paced()) {
            return vec![];
        }
        let iter = chain.into_iter().filter(Step::paced);
        if gate_fallback {
            iter.collect()
        } else {
            iter.take(1).collect()
        }
    }

    pub fn room(
        read: &Value,
        lane: &str,
        claims: &Value,
        now: Timestamp,
    ) -> (Vec<String>, Option<Claim>) {
        let Some(unit) = crate::snapshot::Snapshot::usage_of(read)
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
        let _ = files::put_unique(&state.join(CLAIMS), &Value::Object(claims).to_string());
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
        Self::answer(state, lane, w, true, None).is_some()
    }

    pub fn has_room(state: &Path, lane: &str, w: &mut dyn GateWorld) -> bool {
        Self::answer(state, lane, w, false, None).is_some()
    }

    pub fn room_on(
        state: &Path,
        lane: &str,
        w: &mut dyn GateWorld,
        pools: &[Step],
    ) -> Option<Step> {
        let word = Self::answer(state, lane, w, false, Some(pools))?;
        if word.is_empty() {
            return pools.first().copied();
        }
        Step::parse(&word)
    }

    fn pool_figures(paced: &[Step]) -> Vec<String> {
        if paced == [Step::Subscription] {
            return vec![];
        }
        let words: Vec<&str> = paced.iter().map(Step::word).collect();
        vec!["--pool".to_string(), words.join(",")]
    }

    fn answer(
        state: &Path,
        lane: &str,
        w: &mut dyn GateWorld,
        claims: bool,
        pools: Option<&[Step]>,
    ) -> Option<String> {
        let settle = |word: Option<String>, claim: Option<Claim>| {
            if claims {
                Self::settle(state, lane, word.is_some(), claim);
            }
            word
        };
        if Gate::read(Some(&Value::Object(Self::record(state, "gate.json")))).mode == Mode::Whole {
            let _ = fs::remove_file(state.join("gate-held.json"));
            return settle(Some(String::new()), None);
        }
        let _turn = Self::turn(state, w);
        let (paced, mut figures, claim) = match w.board() {
            Ok(board) => {
                let now = w.now();
                let recorded = Value::Object(Self::record(state, CLAIMS));
                let next = crate::room::Room::claimable(&board, lane);
                let chain = pools.map_or_else(
                    || Self::chain(&board, lane, next.as_ref().map(|(row, _)| row), now),
                    <[Step]>::to_vec,
                );
                let gate_fallback = !board["settings"].is_null()
                    && crate::snapshot::Snapshot::settings_of(&board)
                        .orders
                        .gate_fallback;
                let paced = if pools.is_some() {
                    chain.into_iter().filter(Step::paced).collect()
                } else {
                    Self::paced(chain, gate_fallback)
                };
                let (figures, claim) = if paced.contains(&Step::Subscription) {
                    Self::room(&board, lane, &recorded, now)
                } else {
                    (vec![], None)
                };
                (paced, figures, claim)
            }
            Err(why) => {
                w.say(&format!("the usage gate could not read the dev board ({why}): it looks at the week alone this time"));
                let paced = pools.map_or_else(|| vec![Step::Subscription], <[Step]>::to_vec);
                (paced, vec![], None)
            }
        };
        if paced.is_empty() {
            return settle(Some(String::new()), None);
        }
        figures.extend(Self::pool_figures(&paced));
        let word = w.usage(&figures);
        settle(word, claim)
    }

    pub fn log_wait(tools: &Path, why: &str) {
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
            board: &crate::progress::Progress::read,
            run_usage: &crate::cmds::usage::World::run,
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

    #[cfg(test)]
    fn has_room_quiet_with(
        tools: &Path,
        lane: &str,
        say: &mut dyn FnMut(&str),
        board: BoardReader<'_>,
        run_usage: UsageRunner<'_>,
    ) -> bool {
        Self::has_room(
            &DevHome::of(tools).join("state"),
            lane,
            &mut Real {
                tools,
                lane,
                say,
                log: false,
                refused: String::new(),
                board,
                run_usage,
            },
        )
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
                board: &crate::progress::Progress::read,
                run_usage: &crate::cmds::usage::World::run,
            },
        )
    }

    pub fn room_on_at(
        tools: &Path,
        lane: &str,
        pools: &[Step],
        say: &mut dyn FnMut(&str),
    ) -> (Option<Step>, String) {
        let mut world = Real {
            tools,
            lane,
            say,
            log: false,
            refused: String::new(),
            board: &crate::progress::Progress::read,
            run_usage: &crate::cmds::usage::World::run,
        };
        let state = DevHome::of(tools).join("state");
        let picked = Self::room_check(&state, lane, &mut world, pools, |world| {
            world.refused.clear();
        });
        (picked, world.refused)
    }

    pub fn room_check<W: GateWorld>(
        state: &Path,
        lane: &str,
        w: &mut W,
        pools: &[Step],
        again: impl FnOnce(&mut W),
    ) -> Option<Step> {
        let mut once = ReadOnce { w, board: None };
        let picked = Self::room_on(state, lane, &mut once, pools);
        if picked.is_some_and(|s| s != Step::Subscription) && pools.contains(&Step::Subscription) {
            again(once.w);
            let _ = Self::room_on(state, lane, &mut once, &[Step::Subscription]);
        }
        picked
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

struct ReadOnce<'w, W> {
    w: &'w mut W,
    board: Option<Result<Value, String>>,
}

impl<W: GateWorld> GateWorld for ReadOnce<'_, W> {
    fn say(&mut self, line: &str) {
        self.w.say(line);
    }

    fn sleep(&mut self, seconds: u64) {
        self.w.sleep(seconds);
    }

    fn board(&mut self) -> Result<Value, Error> {
        let read = match self.board.take() {
            Some(read) => read,
            None => self.w.board().map_err(|why| why.to_string()),
        };
        self.board = Some(read.clone());
        read.map_err(Error::Failed)
    }

    fn usage(&mut self, figures: &[String]) -> Option<String> {
        self.w.usage(figures)
    }

    fn now(&mut self) -> Timestamp {
        self.w.now()
    }
}

type BoardReader<'a> = &'a dyn Fn(&Path) -> Value;
type UsageRunner<'a> = &'a dyn Fn(&Path, &[String]) -> Result<String, Error>;

struct Real<'a> {
    tools: &'a Path,
    lane: &'a str,
    say: &'a mut dyn FnMut(&str),
    log: bool,
    refused: String,
    board: BoardReader<'a>,
    run_usage: UsageRunner<'a>,
}

impl GateWorld for Real<'_> {
    fn say(&mut self, line: &str) {
        (self.say)(line);
    }

    fn sleep(&mut self, seconds: u64) {
        std::thread::sleep(Duration::from_secs(seconds));
    }

    fn board(&mut self) -> Result<Value, Error> {
        catch_unwind(AssertUnwindSafe(|| (self.board)(self.tools)))
            .map_err(|panic| Error::Failed(LoopCmd::panic_line(panic.as_ref())))
    }

    fn usage(&mut self, figures: &[String]) -> Option<String> {
        let args = [
            &["--gate".to_string()],
            figures,
            &["--lane".to_string(), self.lane.to_string()],
        ]
        .concat();
        match catch_unwind(AssertUnwindSafe(|| (self.run_usage)(self.tools, &args))) {
            Ok(Ok(word)) => Some(word),
            Ok(Err(why)) => {
                self.refused = why.to_string();
                if self.log {
                    GateAsk::log_wait(self.tools, &self.refused);
                }
                None
            }
            Err(panic) => {
                self.say(&format!(
                    "the usage gate could not be asked ({}): no build starts",
                    LoopCmd::panic_line(panic.as_ref())
                ));
                None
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
