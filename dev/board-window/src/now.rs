use crate::queue::priority::{Setter, GROOM, MAINTAINER};
use crate::reader::gaterule::Gate;
use crate::reader::holds::{now_hm, By, Holds, Pause};
use crate::reader::items::{Listed, Priority};
use crate::reader::queue::QueueRow;
use crate::rowstate::LANES;
use crate::snapshot::Snapshot;
use serde_json::{Map, Value};
use std::sync::Arc;

pub struct Press;

#[derive(Clone, Debug, PartialEq)]
pub enum PressOp {
    LaneDoneSeen {
        lane: String,
    },
    PauseAll {
        why: String,
    },
    ResumeAll,
    PauseLane {
        lane: String,
        why: String,
    },
    ResumeLane {
        lane: String,
    },
    PauseAt {
        lane: String,
        title: Option<String>,
        why: String,
    },
    StopAllAfter {
        why: String,
    },
    Priority {
        lane: String,
        title: String,
        want: String,
    },
    PriorityMove {
        lane: String,
        id: String,
        side: String,
        other: String,
    },
    Park {
        title: String,
    },
    ClearErrors {
        ids: Vec<String>,
    },
    Unpark {
        title: String,
    },
    QueueLater {
        id: String,
    },
    GateSet {
        keys: Map<String, Value>,
    },
    StartJob {
        key: String,
    },
    SetWorkers {
        key: String,
        workers: u32,
    },
    SettleCut {
        lane: String,
        title: String,
    },
}

impl PressOp {
    pub fn of(args: &[String]) -> Option<Self> {
        let word = |i: usize| args.get(i).map_or("", String::as_str);
        let lane = word(1);
        match word(0) {
            "lane-mark" if word(2) == "doneSeen" && LANES.contains(&lane) => {
                Some(Self::LaneDoneSeen { lane: lane.into() })
            }
            "pause" if args.len() == 1 || lane == "all" => Some(Self::PauseAll {
                why: if lane == "all" { word(2) } else { "" }.into(),
            }),
            "resume" if args.len() == 1 => Some(Self::ResumeAll),
            "pause" if LANES.contains(&lane) => Some(Self::PauseLane {
                lane: lane.into(),
                why: word(2).into(),
            }),
            "resume" if LANES.contains(&lane) => Some(Self::ResumeLane { lane: lane.into() }),
            "pause-at" if LANES.contains(&lane) => Some(Self::PauseAt {
                lane: lane.into(),
                title: args.get(2).cloned(),
                why: word(3).into(),
            }),
            "stop-all" if lane == "after" => Some(Self::StopAllAfter {
                why: word(2).into(),
            }),
            "priority" if LANES.contains(&lane) => Some(Self::Priority {
                lane: lane.into(),
                title: word(2).into(),
                want: word(3).into(),
            }),
            "priority-move" if LANES.contains(&lane) => Some(Self::PriorityMove {
                lane: lane.into(),
                id: word(2).into(),
                side: word(3).into(),
                other: word(4).into(),
            }),
            _ => Self::of_queue_or_job(args),
        }
    }

    fn of_queue_or_job(args: &[String]) -> Option<Self> {
        let word = |i: usize| args.get(i).map_or("", String::as_str);
        let lane = word(1);
        match word(0) {
            "park" | "queuedir" if word(0) == "park" || word(1) == "park" => Some(Self::Park {
                title: word(3).into(),
            }),
            "errorwatch" if word(1) == "--clear-shown" => Some(Self::ClearErrors {
                ids: args.get(2..).map_or_else(Vec::new, <[String]>::to_vec),
            }),
            "unpark" => Some(Self::Unpark {
                title: word(2).into(),
            }),
            "queuedir" if word(1) == "queue-it" => Some(Self::QueueLater { id: word(3).into() }),
            "gate-set" => {
                let keys = serde_json::from_str::<Value>(word(1))
                    .ok()
                    .and_then(|v| v.as_object().cloned())
                    .unwrap_or_default();
                Some(Self::GateSet { keys })
            }
            "groom-check" | "docsweep" | "dig" | "optimizer" if word(1) == "start" => {
                let key = match word(0) {
                    "groom-check" => "groom",
                    "dig" => "dig",
                    "optimizer" => "optimizer",
                    _ if word(2) == "--full" => "docsfull",
                    _ => "docsweep",
                };
                Some(Self::StartJob { key: key.into() })
            }
            "set-setting"
                if word(2) == "workers" && crate::cmds::setsetting::RUNNERS.contains(&lane) =>
            {
                let workers = word(3).parse::<u32>().ok().filter(|n| *n >= 1)?;
                let key = if lane == "runner" { "" } else { lane };
                Some(Self::SetWorkers {
                    key: key.into(),
                    workers,
                })
            }
            _ => None,
        }
    }

    pub fn apply(&self, snap: &mut Snapshot) {
        match self {
            Self::LaneDoneSeen { lane } => {
                if let Some(l) = Arc::make_mut(&mut snap.lanes)
                    .iter_mut()
                    .find(|l| l.key == lane)
                {
                    l.done = Ok(vec![]);
                }
            }
            Self::PauseAll { why } => Self::hold(snap, |h| {
                h.pause = Some(Pause {
                    by: By::You,
                    since: Ok(now_hm()),
                    waiting_for: vec![],
                    why: why.clone(),
                });
            }),
            Self::ResumeAll => Self::hold(snap, |h| h.pause = None),
            Self::PauseLane { lane, why } => Self::hold(snap, |h| {
                h.lanes.insert(lane.clone(), Ok(now_hm()));
                if why.is_empty() {
                    h.lane_why.remove(lane);
                } else {
                    h.lane_why.insert(lane.clone(), why.clone());
                }
            }),
            Self::ResumeLane { lane } => Self::hold(snap, |h| {
                if let Some((since, why)) = h
                    .pause
                    .as_ref()
                    .filter(|p| p.by != By::Network)
                    .map(|p| (p.since.clone(), p.why.clone()))
                {
                    h.pause = None;
                    for other in LANES.iter().filter(|l| **l != lane) {
                        let added = !h.lanes.contains_key(*other);
                        h.lanes
                            .entry((*other).to_string())
                            .or_insert_with(|| since.clone());
                        if added && !why.is_empty() {
                            h.lane_why.insert((*other).to_string(), why.clone());
                        }
                    }
                }
                h.lanes.remove(lane);
                h.lane_why.remove(lane);
            }),
            Self::PauseAt { lane, title, why } => Self::hold(snap, |h| {
                if let Some(title) = title {
                    h.here.insert(lane.clone(), title.clone());
                    if why.is_empty() {
                        h.here_why.remove(lane);
                    } else {
                        h.here_why.insert(lane.clone(), why.clone());
                    }
                } else {
                    h.here.remove(lane);
                    h.here_why.remove(lane);
                }
            }),
            Self::StopAllAfter { why } => Self::hold(snap, |h| {
                for l in LANES {
                    h.stops.insert((*l).to_string(), why.clone());
                    if !h.stop_by_you.iter().any(|k| k == l) {
                        h.stop_by_you.push((*l).to_string());
                    }
                }
            }),
            _ => self.apply_queue_or_job(snap),
        }
    }

    fn apply_queue_or_job(&self, snap: &mut Snapshot) {
        match self {
            Self::Priority { lane, title, want } => Self::apply_priority(snap, lane, title, want),
            Self::PriorityMove {
                lane,
                id,
                side,
                other,
            } => Self::rows(snap, lane, |q| Self::moved(q, id, side, other)),
            Self::Park { title } => {
                for l in Arc::make_mut(&mut snap.lanes) {
                    l.queue.rows.retain(|x| x.title != *title);
                }
            }
            Self::ClearErrors { ids } => {
                if let Ok(now) = snap.errors.as_ref().as_ref() {
                    let mut updated = now.clone();
                    updated.clear(ids, &jiff::Zoned::now());
                    snap.errors = Arc::new(Ok(updated));
                }
            }
            Self::Unpark { title } => {
                for l in Arc::make_mut(&mut snap.lanes) {
                    l.parked.rows.retain(|x| x.title != *title);
                }
            }
            Self::QueueLater { id } => {
                for l in Arc::make_mut(&mut snap.lanes) {
                    l.later.rows.retain(|x| x.id != *id);
                }
            }
            Self::GateSet { keys } => Self::gate(snap, |g| Self::apply_gate(g, keys)),
            Self::StartJob { key } => {
                if let Some(j) = Arc::make_mut(&mut snap.jobs)
                    .iter_mut()
                    .find(|j| j.key == *key)
                {
                    j.running = true;
                    j.state = "Running".into();
                }
            }
            Self::SetWorkers { key, workers } => {
                let before_n = snap.settings.lanes.get(key).map_or(1, |l| l.workers);
                if before_n != *workers {
                    let s = Arc::make_mut(&mut snap.settings);
                    s.lanes
                        .entry(key.clone())
                        .or_insert_with(|| crate::reader::settings::lane(&Map::new(), key))
                        .workers = *workers;
                }
            }
            Self::SettleCut { lane, title } => Self::parked_rows(snap, lane, title),
            _ => {}
        }
    }

    fn parked_rows(snap: &mut Snapshot, lane: &str, title: &str) {
        if let Some(l) = Arc::make_mut(&mut snap.lanes)
            .iter_mut()
            .find(|l| l.key == lane)
        {
            l.parked.rows.retain(|x| x.title != title);
        }
    }

    fn apply_priority(snap: &mut Snapshot, lane: &str, title: &str, want: &str) {
        if want == GROOM {
            Self::rows(snap, lane, |q| {
                q.rows
                    .iter_mut()
                    .filter(|x| {
                        x.title == title
                            && x.priority != Priority::Urgent
                            && Setter::holds(x.priority_by.as_deref())
                    })
                    .for_each(|x| x.priority_by = Some(GROOM.to_string()));
            });
        } else if let Some(level) = Priority::of_word(want) {
            Self::rows(snap, lane, |q| {
                q.rows
                    .iter_mut()
                    .filter(|x| x.title == title)
                    .for_each(|x| {
                        x.priority = level;
                        x.priority_by = Some(MAINTAINER.to_string());
                    });
            });
        }
    }

    fn apply_gate(g: &mut Gate, keys: &Map<String, Value>) {
        let clearing = keys.get("spend").and_then(Value::as_f64) == Some(0.0);
        let replacing = keys
            .get("spend")
            .and_then(Value::as_f64)
            .is_some_and(|n| n > 0.0)
            && !keys.contains_key("spend_end");
        for (key, value) in keys {
            g.set(key, value);
        }
        if clearing {
            g.spend_until.clear();
            g.spend_at = None;
            g.spend_end = None;
        } else if replacing {
            g.spend_end = None;
        }
    }

    pub fn agrees(&self, snap: &Snapshot) -> bool {
        match self {
            Self::LaneDoneSeen { lane } => snap
                .lane(lane)
                .is_some_and(|l| l.done.as_ref().is_ok_and(Vec::is_empty)),
            Self::PauseAll { .. } => snap.holds.pause.is_some(),
            Self::ResumeAll => snap.holds.pause.is_none(),
            Self::PauseLane { lane, .. } => snap.holds.lanes.contains_key(lane),
            Self::ResumeLane { lane } => {
                !snap.holds.lanes.contains_key(lane) && snap.holds.pause.is_none()
            }
            Self::PauseAt { lane, title, .. } => {
                snap.holds.here.get(lane).map(String::as_str) == title.as_deref()
            }
            Self::StopAllAfter { .. } => LANES.iter().all(|l| snap.holds.stops.contains_key(*l)),
            Self::Priority { lane, title, want } => Self::priority_agrees(snap, lane, title, want),
            Self::PriorityMove {
                lane,
                id,
                side,
                other,
            } => snap.lane(lane).is_none_or(|l| {
                let pos = |k: &str| l.queue.rows.iter().position(|x| x.id == k);
                match (pos(id), pos(other)) {
                    (Some(i), Some(o)) if side == "after" => i > o,
                    (Some(i), Some(o)) => i < o,
                    _ => true,
                }
            }),
            Self::Park { title } => !snap
                .lanes
                .iter()
                .any(|l| l.queue.rows.iter().any(|x| x.title == *title)),
            Self::ClearErrors { ids } => snap.errors.as_ref().as_ref().is_ok_and(|e| {
                !e.rows.iter().any(|r| {
                    ids.iter().any(|arg| match arg.split_once('@') {
                        Some((id, since)) => r.id == id && r.failing_since == since,
                        None => r.id == *arg,
                    })
                })
            }),
            Self::Unpark { title } => !snap
                .lanes
                .iter()
                .any(|l| l.parked.rows.iter().any(|x| x.title == *title)),
            Self::QueueLater { id } => !snap
                .lanes
                .iter()
                .any(|l| l.later.rows.iter().any(|x| x.id == *id)),
            Self::GateSet { keys } => {
                let mut gate = snap.usage.gate.clone();
                Self::apply_gate(&mut gate, keys);
                gate == snap.usage.gate
            }
            Self::StartJob { key } => snap.jobs.iter().any(|j| j.key == *key && j.running),
            Self::SetWorkers { key, workers } => snap
                .settings
                .lanes
                .get(key)
                .is_some_and(|l| l.workers == *workers),
            Self::SettleCut { lane, title } => snap
                .lane(lane)
                .is_none_or(|l| !l.parked.rows.iter().any(|x| x.title == *title)),
        }
    }

    fn priority_agrees(snap: &Snapshot, lane: &str, title: &str, want: &str) -> bool {
        let Some(l) = snap.lane(lane) else {
            return true;
        };
        if want == GROOM {
            l.queue
                .rows
                .iter()
                .filter(|x| {
                    x.title == title
                        && x.priority != Priority::Urgent
                        && Setter::holds(x.priority_by.as_deref())
                })
                .all(|x| x.priority_by.as_deref() == Some(GROOM))
        } else if let Some(level) = Priority::of_word(want) {
            l.queue
                .rows
                .iter()
                .filter(|x| x.title == title)
                .all(|x| x.priority == level && x.priority_by.as_deref() == Some(MAINTAINER))
        } else {
            true
        }
    }

    fn hold(snap: &mut Snapshot, change: impl FnOnce(&mut Holds)) {
        change(Arc::make_mut(&mut snap.holds));
    }

    fn rows(snap: &mut Snapshot, lane: &str, change: impl FnOnce(&mut Listed<QueueRow>)) {
        let lanes = Arc::make_mut(&mut snap.lanes);
        if let Some(l) = lanes.iter_mut().find(|l| l.key == lane) {
            change(&mut l.queue);
        }
    }

    fn moved(q: &mut Listed<QueueRow>, id: &str, side: &str, other: &str) {
        let Some(at) = q.rows.iter().position(|x| x.id == id) else {
            return;
        };
        let row = q.rows.remove(at);
        let to = q.rows.iter().position(|x| x.id == other);
        let to = to.map_or(at, |n| n + usize::from(side == "after"));
        q.rows.insert(to, row);
    }

    fn gate(snap: &mut Snapshot, change: impl FnOnce(&mut Gate)) {
        let before = snap.usage.gate.clone();
        let mut gate = before.clone();
        change(&mut gate);
        if gate != before {
            Arc::make_mut(&mut snap.usage).gate = gate;
        }
    }
}

impl Press {
    pub fn apply(snap: &mut Snapshot, args: &[String]) -> Option<Snapshot> {
        let before = snap.clone();
        if let Some(op) = PressOp::of(args) {
            op.apply(snap);
        }
        (!snap.same(&before)).then_some(before)
    }
}
