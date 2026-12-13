use super::cargo::Checks;
use super::push::Push;
use super::short;
use serde::{Deserialize, Serialize};

pub const MAX_CARS: usize = 6;
pub const COALESCE_SECS: u64 = 120;
pub const POLL_SECS: u64 = 5;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TrainCar {
    pub id: String,
    pub lane: String,
    pub folder: String,
    pub sha: String,
    pub title: String,
    pub titles: Vec<String>,
    pub branch: String,
    pub queued_at: i64,
    pub pid: u32,
    #[serde(default)]
    pub marks: String,
    #[serde(default)]
    pub base: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StackedCar {
    pub car: TrainCar,
    pub tip: String,
}

#[derive(Clone, Debug, PartialEq)]
pub enum TrainCheck {
    Green,
    Red {
        bad: Vec<String>,
        log: String,
        checks: Checks,
    },
    NoCi,
    Stopping,
}

#[derive(Clone, Debug, PartialEq)]
pub enum TrainResult {
    Shipped {
        sha: String,
    },
    Failed {
        sha: String,
        bad: Vec<String>,
        log: String,
        checks: Checks,
    },
    Conflict {
        why: String,
        tip: Option<String>,
    },
    NoCi,
    Stopping,
}

pub trait TrainLog {
    fn say(&self, _line: &str) {}
}

pub trait TrainWorld: TrainLog {
    fn enqueue(&self, car: &TrainCar);
    fn dequeue_batch(&self, max: usize) -> Vec<TrainCar>;
    fn try_lead(&self) -> bool;
    fn release_lead(&self);
    fn write_result(&self, id: &str, result: &TrainResult);
    fn read_result(&self, id: &str) -> Option<TrainResult>;
    fn fetch_main(&self) -> String;
    fn stack_car(&self, base: &str, car: &TrainCar) -> Option<String>;
    fn check_tip(&self, stacked: &[StackedCar]) -> TrainCheck;
    fn push_tip(&self, stacked: &[StackedCar]) -> Option<String>;
    fn mark_shipped(&self, stacked: &[StackedCar], sha: &str);
    fn sleep(&self, seconds: u64);
    fn now(&self) -> i64;
    fn stopped(&self) -> bool;
    fn coalesce_secs(&self) -> u64 {
        COALESCE_SECS
    }
}

struct LeadGuard<'a>(&'a dyn TrainWorld);

impl Drop for LeadGuard<'_> {
    fn drop(&mut self) {
        self.0.release_lead();
    }
}

struct RedFail {
    bad: Vec<String>,
    log: String,
    checks: Checks,
}

struct BisectHit {
    index: usize,
    fail: RedFail,
}

pub struct MergeTrain;

impl MergeTrain {
    pub fn release_bump(lanes: &[&str]) -> String {
        let mut kind = String::new();
        for lane in lanes {
            if Push::bumps(lane) {
                kind = Push::bigger(&kind, Push::lane_kind(lane));
            }
        }
        kind
    }

    pub fn join(w: &dyn TrainWorld, car: &TrainCar) -> TrainResult {
        w.enqueue(car);
        let mut waited = false;
        let mut waiting: Option<tracing::span::EnteredSpan> = None;
        loop {
            if let Some(result) = w.read_result(&car.id) {
                return result;
            }
            if w.stopped() {
                return TrainResult::Stopping;
            }
            if w.try_lead() {
                drop(waiting.take());
                let _guard = LeadGuard(w);
                if let Some(result) = Self::lead_until(w, car) {
                    return result;
                }
                if w.stopped() {
                    return TrainResult::Stopping;
                }
                w.sleep(POLL_SECS);
            } else {
                if !waited {
                    w.say(&format!("  {} waits for the merge train", short(&car.sha)));
                    waited = true;
                }
                if waiting.is_none() {
                    waiting =
                        Some(tracing::info_span!("wait", "for" = "train", what = "lead").entered());
                }
                w.sleep(POLL_SECS);
            }
        }
    }

    fn lead_until(w: &dyn TrainWorld, car: &TrainCar) -> Option<TrainResult> {
        let mut recovered = false;
        loop {
            if let Some(result) = w.read_result(&car.id) {
                return Some(result);
            }
            if w.stopped() {
                return None;
            }
            let mut batch = w.dequeue_batch(MAX_CARS);
            if batch.is_empty() {
                if let Some(result) = w.read_result(&car.id) {
                    return Some(result);
                }
                if recovered {
                    return Some(TrainResult::Conflict {
                        why: format!("train lost result for {}", short(&car.sha)),
                        tip: None,
                    });
                }
                recovered = true;
                batch.push(car.clone());
            }
            let coalesce = w.coalesce_secs();
            let mut coalescing: Option<tracing::span::EnteredSpan> = None;
            while batch.len() < MAX_CARS && !w.stopped() {
                let first_at = batch.first().map_or(car.queued_at, |c| c.queued_at);
                let elapsed = u64::try_from(w.now().saturating_sub(first_at)).unwrap_or(0);
                if elapsed >= coalesce {
                    break;
                }
                if coalescing.is_none() {
                    coalescing = Some(
                        tracing::info_span!("wait", "for" = "train", what = "coalesce").entered(),
                    );
                }
                w.sleep(POLL_SECS.min(coalesce - elapsed));
                batch.extend(w.dequeue_batch(MAX_CARS - batch.len()));
            }
            drop(coalescing);
            Self::process_batch(w, batch);
        }
    }

    pub fn process_batch(w: &dyn TrainWorld, cars: Vec<TrainCar>) {
        let base = w.fetch_main();
        let mut stacked = Self::stack_all(w, &base, cars);
        let mut known_green = 0usize;
        while !stacked.is_empty() {
            if known_green >= stacked.len() {
                Self::land_green(w, &stacked);
                return;
            }
            match w.check_tip(&stacked) {
                TrainCheck::Green => {
                    Self::land_green(w, &stacked);
                    return;
                }
                TrainCheck::NoCi => {
                    Self::write_all(w, &stacked, &TrainResult::NoCi);
                    return;
                }
                TrainCheck::Stopping => {
                    Self::write_all(w, &stacked, &TrainResult::Stopping);
                    return;
                }
                TrainCheck::Red { bad, log, checks } => {
                    let red = RedFail { bad, log, checks };
                    let hit = match Self::bisect(w, &stacked, &mut known_green, red) {
                        Ok(hit) => hit,
                        Err(ended) => {
                            Self::write_all(w, &stacked, &ended);
                            return;
                        }
                    };
                    let idx = hit.index;
                    let failed = stacked.remove(idx);
                    w.write_result(
                        &failed.car.id,
                        &TrainResult::Failed {
                            sha: failed.car.sha,
                            bad: hit.fail.bad,
                            log: hit.fail.log,
                            checks: hit.fail.checks,
                        },
                    );
                    if idx < stacked.len() {
                        let tail: Vec<TrainCar> =
                            stacked.drain(idx..).map(|item| item.car).collect();
                        let restack_base = stacked
                            .last()
                            .map_or_else(|| w.fetch_main(), |item| item.tip.clone());
                        stacked.extend(Self::stack_all(w, &restack_base, tail));
                        known_green = idx.min(stacked.len());
                    } else {
                        known_green = stacked.len();
                    }
                }
            }
        }
    }

    fn stack_all(w: &dyn TrainWorld, start: &str, cars: Vec<TrainCar>) -> Vec<StackedCar> {
        let mut base = start.to_string();
        let mut stacked = Vec::new();
        for car in cars {
            if let Some(tip) = w.stack_car(&base, &car) {
                base.clone_from(&tip);
                stacked.push(StackedCar { car, tip });
            } else {
                w.write_result(
                    &car.id,
                    &TrainResult::Conflict {
                        why: format!("conflict stacking {}", short(&car.sha)),
                        tip: None,
                    },
                );
            }
        }
        stacked
    }

    fn bisect(
        w: &dyn TrainWorld,
        stacked: &[StackedCar],
        known_green: &mut usize,
        initial: RedFail,
    ) -> Result<BisectHit, TrainResult> {
        if stacked.len() == 1 {
            return Ok(BisectHit {
                index: 0,
                fail: initial,
            });
        }
        let mut lo = (*known_green).min(stacked.len() - 1);
        let mut hi = stacked.len() - 1;
        let mut last_red = initial;
        while lo < hi {
            let mid = lo + (hi - lo) / 2;
            match w.check_tip(&stacked[..=mid]) {
                TrainCheck::Green => {
                    lo = mid + 1;
                    *known_green = lo;
                }
                TrainCheck::Red { bad, log, checks } => {
                    hi = mid;
                    last_red = RedFail { bad, log, checks };
                }
                TrainCheck::NoCi => return Err(TrainResult::NoCi),
                TrainCheck::Stopping => return Err(TrainResult::Stopping),
            }
        }
        Ok(BisectHit {
            index: lo,
            fail: last_red,
        })
    }

    fn land_green(w: &dyn TrainWorld, stacked: &[StackedCar]) {
        if let Some(pushed) = w.push_tip(stacked) {
            w.mark_shipped(stacked, &pushed);
            Self::write_all(w, stacked, &TrainResult::Shipped { sha: pushed });
        } else {
            Self::write_all(
                w,
                stacked,
                &TrainResult::Conflict {
                    why: "train push failed".to_string(),
                    tip: match stacked {
                        [only] => Some(only.tip.clone()),
                        _ => None,
                    },
                },
            );
        }
    }

    fn write_all(w: &dyn TrainWorld, stacked: &[StackedCar], result: &TrainResult) {
        for item in stacked {
            w.write_result(&item.car.id, result);
        }
    }
}
