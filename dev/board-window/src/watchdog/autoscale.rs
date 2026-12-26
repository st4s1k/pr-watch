use super::sessions::Sessions;
use super::trouble::CUT;
use crate::cmds::devhome::DevHome;
use crate::cmds::files::{object, Who};
use crate::cmds::releasebuild::CloudMark;
use crate::cmds::setsetting::SetSetting;
use crate::control::World as ControlWorld;
use crate::diskfull::DiskFull;
use crate::progress::Progress;
use crate::reader::items::Listed;
use crate::reader::settings::Settings;
use crate::rowstate::RowState;
use crate::ship::world::Real as Ship;
use crate::snapshot::Snapshot as BoardSnapshot;
use crate::sources::Sources;
use num_traits::ToPrimitive;
use serde_json::Value;
use std::cell::Cell;
use std::path::{Path, PathBuf};

pub const MAX_WORKERS: u32 = 8;
pub const MIN_DISK_GB: f64 = 15.0;
pub const SCALE_UP_LOAD_FACTOR: f64 = 2.5;
pub const HIGH_LOAD_FACTOR: f64 = 3.5;
pub const HIGH_LOAD_TICKS: u32 = 3;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ReleaseState {
    pub release_cut: bool,
    pub release_suite: bool,
    pub cloud_release: bool,
}

impl ReleaseState {
    pub fn busy(self) -> bool {
        self.release_suite || (self.release_cut && !self.cloud_release)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LaneInfo {
    pub id: &'static str,
    pub state: &'static str,
    pub setting: &'static str,
    pub tmux: &'static str,
}

pub const PRIORITY_LANES: [LaneInfo; 5] = [
    LaneInfo {
        id: "bugs",
        state: "bugs",
        setting: "bugs",
        tmux: "pr-watch-bugs",
    },
    LaneInfo {
        id: "tests",
        state: "testfix",
        setting: "testfix",
        tmux: "pr-watch-testfix",
    },
    LaneInfo {
        id: "app",
        state: "queue",
        setting: "runner",
        tmux: "pr-watch-queue",
    },
    LaneInfo {
        id: "tools",
        state: "tools",
        setting: "tools",
        tmux: "pr-watch-tools-runner",
    },
    LaneInfo {
        id: "refactor",
        state: "refactor",
        setting: "refactor",
        tmux: "pr-watch-refactor",
    },
];

impl LaneInfo {
    pub fn workers(&self, settings: &Settings) -> u32 {
        let own = if self.state == "queue" {
            ""
        } else {
            self.state
        };
        settings.lanes.get(own).map_or(1, |s| s.workers)
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct LaneHolds {
    pub paused: bool,
    pub stopped: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LaneSnapshot {
    pub info: LaneInfo,
    pub running: bool,
    pub holds: LaneHolds,
    pub workers: u32,
    pub buildable_waiting: u32,
    pub in_flight: u32,
    pub unread: bool,
}

impl LaneSnapshot {
    pub fn active_workers(&self) -> u32 {
        if self.running && !self.holds.paused {
            if self.buildable_waiting == 0 && self.in_flight == 0 {
                0
            } else {
                self.workers.max(self.in_flight)
            }
        } else {
            self.in_flight
        }
    }

    fn wants_more(&self) -> bool {
        self.running
            && !self.holds.paused
            && !self.holds.stopped
            && self.buildable_waiting >= 2
            && self.workers < self.buildable_waiting.min(MAX_WORKERS)
    }
}

#[derive(Clone, Debug)]
pub struct Snapshot {
    pub lanes: Vec<LaneSnapshot>,
    pub load_1m: f64,
    pub cores: usize,
    pub free_disk_gb: f64,
    pub release_busy: bool,
    pub source_gated: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DownReason {
    QueueDropped,
    HigherPriorityNeedsSlot,
    HighLoad,
}

impl DownReason {
    fn words(self) -> &'static str {
        match self {
            DownReason::QueueDropped => "waiting queue dropped",
            DownReason::HigherPriorityNeedsSlot => "higher-priority lane needs a slot",
            DownReason::HighLoad => "Mac load high",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ScaleAction {
    Up {
        lane: LaneInfo,
        workers: u32,
    },
    Down {
        lane: LaneInfo,
        workers: u32,
        reason: DownReason,
    },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Decision {
    pub actions: Vec<ScaleAction>,
    pub high_load_ticks: u32,
}

pub trait ScaleWorld {
    fn enabled(&self) -> bool;
    fn snapshot(&self) -> Option<Snapshot>;
    fn set_workers(&self, lane: LaneInfo, workers: u32) -> bool;
    fn start_lane(&self, lane: LaneInfo);
    fn say(&self, line: &str);
}

pub struct AutoScale;

impl AutoScale {
    fn priority_rank(id: &str) -> usize {
        PRIORITY_LANES
            .iter()
            .position(|l| l.id == id)
            .unwrap_or(PRIORITY_LANES.len())
    }

    fn total_active(lanes: &[LaneSnapshot]) -> u32 {
        lanes.iter().map(LaneSnapshot::active_workers).sum()
    }

    fn already_changed(actions: &[ScaleAction], id: &str) -> bool {
        actions.iter().any(|a| match a {
            ScaleAction::Up { lane, .. } | ScaleAction::Down { lane, .. } => lane.id == id,
        })
    }

    pub fn decide(snap: &Snapshot, prev_high_load_ticks: u32) -> Decision {
        let cores = snap.cores.to_f64().unwrap_or(0.0);
        let high_load = snap.cores > 0 && snap.load_1m > HIGH_LOAD_FACTOR * cores;
        let mut ticks = if high_load {
            prev_high_load_ticks.saturating_add(1)
        } else {
            0
        };
        let mut lanes = snap.lanes.clone();
        lanes.sort_by_key(|l| Self::priority_rank(l.info.id));
        let mut actions = Vec::new();
        for lane in &mut lanes {
            if !lane.unread && lane.workers > 1 && lane.buildable_waiting < lane.workers {
                lane.workers -= 1;
                actions.push(ScaleAction::Down {
                    lane: lane.info,
                    workers: lane.workers,
                    reason: DownReason::QueueDropped,
                });
            }
        }
        if ticks >= HIGH_LOAD_TICKS {
            if let Some(lane) = lanes
                .iter_mut()
                .rev()
                .find(|l| l.workers > 1 && !Self::already_changed(&actions, l.info.id))
            {
                lane.workers -= 1;
                actions.push(ScaleAction::Down {
                    lane: lane.info,
                    workers: lane.workers,
                    reason: DownReason::HighLoad,
                });
                ticks = 0;
            }
        }
        let active = Self::total_active(&lanes);
        if active > MAX_WORKERS {
            if let Some(lane) = lanes
                .iter_mut()
                .rev()
                .find(|l| l.workers > 1 && !Self::already_changed(&actions, l.info.id))
            {
                lane.workers -= 1;
                actions.push(ScaleAction::Down {
                    lane: lane.info,
                    workers: lane.workers,
                    reason: DownReason::HigherPriorityNeedsSlot,
                });
            }
        } else if active == MAX_WORKERS {
            if let Some(hi) = lanes.iter().position(LaneSnapshot::wants_more) {
                if let Some(lane) = lanes[hi + 1..]
                    .iter_mut()
                    .rev()
                    .find(|l| l.workers > 1 && !Self::already_changed(&actions, l.info.id))
                {
                    lane.workers -= 1;
                    actions.push(ScaleAction::Down {
                        lane: lane.info,
                        workers: lane.workers,
                        reason: DownReason::HigherPriorityNeedsSlot,
                    });
                }
            }
        }
        let can_scale_up = actions.is_empty()
            && Self::total_active(&lanes) < MAX_WORKERS
            && snap.cores > 0
            && snap.load_1m < SCALE_UP_LOAD_FACTOR * cores
            && snap.free_disk_gb >= MIN_DISK_GB
            && !snap.release_busy
            && !snap.source_gated;
        if can_scale_up {
            if let Some(lane) = lanes.iter_mut().find(|l| l.wants_more()) {
                lane.workers += 1;
                actions.push(ScaleAction::Up {
                    lane: lane.info,
                    workers: lane.workers,
                });
            }
        }
        Decision {
            actions,
            high_load_ticks: ticks,
        }
    }

    pub fn tick(w: &dyn ScaleWorld, high_load_ticks: &Cell<u32>) {
        if !w.enabled() {
            high_load_ticks.set(0);
            return;
        }
        let Some(snap) = w.snapshot() else {
            return;
        };
        let decision = Self::decide(&snap, high_load_ticks.get());
        high_load_ticks.set(decision.high_load_ticks);
        for action in decision.actions {
            match action {
                ScaleAction::Up { lane, workers } => {
                    if w.set_workers(lane, workers) {
                        w.start_lane(lane);
                        w.say(&format!(
                            "watchdog: auto-scale: {} workers → {workers}",
                            lane.id
                        ));
                    }
                }
                ScaleAction::Down {
                    lane,
                    workers,
                    reason,
                } => {
                    if w.set_workers(lane, workers) {
                        w.say(&format!(
                            "watchdog: auto-scale: {} workers → {workers} ({})",
                            lane.id,
                            reason.words()
                        ));
                    }
                }
            }
        }
    }

    pub fn is_source_gated(board: &Value, settings: &Settings) -> bool {
        if Sources::in_use(settings).is_api() {
            return false;
        }
        let view = BoardSnapshot::pace_of(board);
        if view.held.is_some() {
            return true;
        }
        view.line().is_some_and(|l| {
            !l.free
                && l.calendar
                    .is_some_and(|cal| l.week_used.unwrap_or(l.week) > cal)
        })
    }

    pub fn unread<T>(queue: &Listed<T>) -> bool {
        !queue.bad.is_empty()
    }

    pub fn read_load() -> (f64, usize) {
        let mut one = [0.0f64; 1];
        let got = unsafe { libc::getloadavg(one.as_mut_ptr(), 1) };
        let cores = std::thread::available_parallelism().map_or(0, std::num::NonZeroUsize::get);
        let load = if got == 1 { one[0] } else { 0.0 };
        (load, cores)
    }
}

pub struct RealAutoScale<'a> {
    tools: PathBuf,
    state: PathBuf,
    sessions: &'a dyn Sessions,
}

impl<'a> RealAutoScale<'a> {
    pub fn at(tools: &Path, sessions: &'a dyn Sessions) -> Self {
        Self {
            tools: tools.to_path_buf(),
            state: DevHome::of(tools).join("state"),
            sessions,
        }
    }
}

impl ScaleWorld for RealAutoScale<'_> {
    fn enabled(&self) -> bool {
        object(&self.state.join("sessions.json"))
            .get("autoScaleWorkers")
            .and_then(Value::as_bool)
            .unwrap_or(false)
    }

    fn snapshot(&self) -> Option<Snapshot> {
        let board = Progress::read(&self.tools);
        let settings = BoardSnapshot::settings_of(&board);
        let board_lanes = BoardSnapshot::lanes_of(&board);
        let holds = BoardSnapshot::holds_of(&board);
        let lanes = PRIORITY_LANES
            .iter()
            .map(|&info| {
                let workers = info.workers(&settings);
                let found = board_lanes.iter().find(|l| l.key == info.state);
                let running = found.is_some_and(|l| l.runner.as_ref().is_ok_and(|r| r.running));
                let lane_holds = LaneHolds {
                    paused: RowState::paused_in(&holds, info.state).is_some(),
                    stopped: holds.stops.contains_key(info.state),
                };
                let buildable_waiting = found.map_or(0, |l| {
                    u32::try_from(
                        l.queue
                            .rows
                            .iter()
                            .filter(|r| !r.building && !r.held())
                            .count(),
                    )
                    .unwrap_or(u32::MAX)
                });
                let in_flight = found.map_or(0, |l| {
                    u32::try_from(l.queue.rows.iter().filter(|r| r.building).count())
                        .unwrap_or(u32::MAX)
                });
                LaneSnapshot {
                    info,
                    running,
                    holds: lane_holds,
                    workers,
                    buildable_waiting,
                    in_flight,
                    unread: found.is_some_and(|l| AutoScale::unread(&l.queue)),
                }
            })
            .collect();
        let (load_1m, cores) = AutoScale::read_load();
        let free_disk_gb = DiskFull::main_free_gb();
        let release_busy = ReleaseState {
            release_cut: self.state.join(".ship.lock").exists() || self.sessions.has(CUT),
            release_suite: board_lanes
                .iter()
                .any(|l| l.runner.as_ref().is_ok_and(|r| r.release_suite)),
            cloud_release: CloudMark::active(&self.state),
        }
        .busy();
        let source_gated = AutoScale::is_source_gated(&board, &settings);
        Some(Snapshot {
            lanes,
            load_1m,
            cores,
            free_disk_gb,
            release_busy,
            source_gated,
        })
    }

    fn set_workers(&self, lane: LaneInfo, workers: u32) -> bool {
        SetSetting::set_workers(&self.tools, lane.setting, workers).is_ok()
    }

    fn start_lane(&self, lane: LaneInfo) {
        let told = ControlWorld::main(
            &self.tools,
            &[format!("start-{}", lane.state)],
            Who::Autoscale,
        );
        if told.code != 0 {
            self.say(&format!(
                "autoscale: start-{} ended with {}",
                lane.state, told.code
            ));
        }
    }

    fn say(&self, line: &str) {
        Ship::line_out(&self.tools, "", line, true);
    }
}
