use super::autoscale::{LaneInfo, PRIORITY_LANES};
use super::state::WatchState;
use super::watch::{UP, UP_FRESH};
use crate::cmds::setsetting::SetSetting;
use crate::cmds::testsweep::TestSweep;
use crate::control::holds::ALL;
use crate::progress::Progress;
use crate::reader::procs::{self, Proc};
use crate::reader::sessions::work_of;
use crate::snapshot::Snapshot;
use std::collections::HashMap;
use std::fmt::Write as _;
use std::path::Path;
use std::time::SystemTime;

pub const PROC_WHY: &str = "process count high";
pub const CROWDED_WHY: &str =
    "process count high: no session or cargo run starts until it is below 50 %";
const POLL: u64 = 30;
const LEVEL: &str = ".process-high";
const KEPT: &str = ".process-workers";
const TOP: usize = 10;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Level {
    Calm,
    High,
    Severe,
}

impl Level {
    fn text(self) -> &'static str {
        match self {
            Level::Calm => "",
            Level::High => "high",
            Level::Severe => "severe",
        }
    }

    fn of(text: &str) -> Level {
        [Level::High, Level::Severe]
            .into_iter()
            .find(|level| level.text() == text.trim())
            .unwrap_or(Level::Calm)
    }
}

fn percent(count: u32, max: u32) -> u64 {
    u64::from(count) * 100 / u64::from(max.max(1))
}

pub fn level(count: u32, max: u32, was: Level) -> Level {
    if max == 0 {
        return was;
    }
    match percent(count, max) {
        80.. => Level::Severe,
        60.. => was.max(Level::High),
        50.. => was,
        _ => Level::Calm,
    }
}

pub fn top_of(table: &[Proc]) -> String {
    let mut names: HashMap<&str, HashMap<&str, usize>> = HashMap::new();
    for p in table {
        let program = p.command.split(' ').next().unwrap_or_default();
        let name = program.rsplit('/').next().unwrap_or_default();
        *names.entry(name).or_default().entry(&p.ppid).or_default() += 1;
    }
    let mut counted: Vec<(usize, &str, &str, usize)> = names
        .into_iter()
        .filter_map(|(name, parents)| {
            let total = parents.values().sum();
            let (ppid, most) = parents.into_iter().max_by_key(|&(ppid, n)| (n, ppid))?;
            Some((total, name, ppid, most))
        })
        .collect();
    counted.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(b.1)));
    counted
        .iter()
        .take(TOP)
        .map(|(total, name, ppid, most)| format!("{name} {total} (ppid {ppid} x{most})"))
        .collect::<Vec<_>>()
        .join(", ")
}

pub trait PressureWorld {
    fn count(&self) -> Option<(u32, u32)>;
    fn top(&self) -> String;
    fn workers(&self) -> Vec<(LaneInfo, u32)>;
    fn set_workers(&self, lane: LaneInfo, workers: u32);
    fn sweep(&self);
}

pub fn held(state: &dyn WatchState) -> bool {
    Level::of(&state.read(LEVEL)) != Level::Calm
}

pub fn held_in(state: &Path) -> bool {
    Level::of(&std::fs::read_to_string(state.join(LEVEL)).unwrap_or_default()) != Level::Calm
        && looked_lately(state)
}

fn looked_lately(state: &Path) -> bool {
    std::fs::metadata(state.join(UP))
        .and_then(|m| m.modified())
        .is_ok_and(|at| {
            SystemTime::now()
                .duration_since(at)
                .ok()
                .is_none_or(|age| age <= UP_FRESH)
        })
}

pub fn wait_for_room(
    held: &dyn Fn() -> bool,
    stopped: &dyn Fn() -> bool,
    say: &dyn Fn(&str),
    sleep: &dyn Fn(u64),
) {
    let mut said = false;
    while held() && !stopped() {
        if !said {
            say(CROWDED_WHY);
            said = true;
        }
        sleep(POLL);
    }
}

pub fn tick(state: &dyn WatchState, world: &dyn PressureWorld) {
    let Some((count, max)) = world.count() else {
        return;
    };
    let was = Level::of(&state.read(LEVEL));
    let now = level(count, max, was);
    if now == was {
        return;
    }
    let pct = percent(count, max);
    if was == Level::Calm {
        cap(state, world);
        state.say(&format!(
            "watchdog: process count {pct} % ({count} of {max}): workers capped to 1, no new sessions; top: {}",
            world.top()
        ));
    }
    if now == Level::Severe {
        if !state.holds().paused.contains_key(ALL) {
            state.set_pause(ALL, Some(PROC_WHY));
        }
        world.sweep();
        state.say(&format!(
            "watchdog: process count {pct} %: runners paused ({PROC_WHY}), test leftovers swept"
        ));
    }
    if now == Level::Calm {
        resume(state, world, pct);
    }
    state.write(LEVEL, now.text());
}

fn cap(state: &dyn WatchState, world: &dyn PressureWorld) {
    let mut lanes = world.workers();
    lanes.retain(|&(_, workers)| workers > 1);
    let mut kept = String::new();
    for (lane, workers) in &lanes {
        let _ = writeln!(kept, "{}={workers}", lane.id);
    }
    state.write(KEPT, &kept);
    state.write(LEVEL, Level::High.text());
    for (lane, _) in lanes {
        world.set_workers(lane, 1);
    }
}

fn resume(state: &dyn WatchState, world: &dyn PressureWorld, pct: u64) {
    let ours: Vec<String> = state
        .holds()
        .paused
        .into_iter()
        .filter(|(_, pause)| pause.why == PROC_WHY)
        .map(|(key, _)| key)
        .collect();
    for key in &ours {
        state.set_pause(key, None);
    }
    for line in state.read(KEPT).lines() {
        let Some((id, workers)) = line.split_once('=') else {
            continue;
        };
        let lane = PRIORITY_LANES.iter().find(|lane| lane.id == id);
        if let (Some(&lane), Ok(workers)) = (lane, workers.parse()) {
            world.set_workers(lane, workers);
        }
    }
    state.write(KEPT, "");
    let what = if ours.is_empty() {
        "workers restored"
    } else {
        "runners resumed"
    };
    state.say(&format!("watchdog: process count back to {pct} %: {what}"));
}

pub struct RealPressure<'a> {
    tools: &'a Path,
}

impl<'a> RealPressure<'a> {
    pub fn at(tools: &'a Path) -> Self {
        Self { tools }
    }
}

#[cfg(target_os = "macos")]
fn user_processes() -> Option<(u32, u32)> {
    const PROC_UID_ONLY: u32 = 4;
    let uid = unsafe { libc::getuid() };
    let list = |buffer: *mut libc::pid_t, bytes: usize| {
        let bytes = libc::c_int::try_from(bytes).ok()?;
        let filled = unsafe { libc::proc_listpids(PROC_UID_ONLY, uid, buffer.cast(), bytes) };
        usize::try_from(filled).ok().filter(|&filled| filled > 0)
    };
    let pid = std::mem::size_of::<libc::pid_t>();
    let mut pids = vec![0; list(std::ptr::null_mut(), 0)? / pid];
    let filled = list(pids.as_mut_ptr(), pids.len() * pid)? / pid;
    let count = pids.iter().take(filled).filter(|&&p| p != 0).count();

    let mut max: libc::c_int = 0;
    let mut size = std::mem::size_of::<libc::c_int>();
    let failed = unsafe {
        libc::sysctlbyname(
            c"kern.maxprocperuid".as_ptr(),
            std::ptr::addr_of_mut!(max).cast(),
            &raw mut size,
            std::ptr::null_mut(),
            0,
        )
    };
    if failed != 0 {
        return None;
    }
    Some((u32::try_from(count).ok()?, u32::try_from(max).ok()?))
}

#[cfg(not(target_os = "macos"))]
fn user_processes() -> Option<(u32, u32)> {
    None
}

impl PressureWorld for RealPressure<'_> {
    fn count(&self) -> Option<(u32, u32)> {
        user_processes()
    }

    fn top(&self) -> String {
        procs::ps().map_or_else(|why| why.to_string(), |table| top_of(&table))
    }

    fn workers(&self) -> Vec<(LaneInfo, u32)> {
        let settings = Snapshot::settings_of(&Progress::read(self.tools));
        PRIORITY_LANES
            .iter()
            .map(|&lane| (lane, lane.workers(&settings)))
            .collect()
    }

    fn set_workers(&self, lane: LaneInfo, workers: u32) {
        let _ = SetSetting::set_workers(self.tools, lane.setting, workers);
    }

    fn sweep(&self) {
        let test = work_of(self.tools).join("test").display().to_string();
        let _ = TestSweep::run(self.tools, &[test]);
    }
}

#[cfg(test)]
#[path = "tests/pressure.rs"]
mod tests;
