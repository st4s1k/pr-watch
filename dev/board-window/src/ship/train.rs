use super::cargo::Checks;
use super::cicheck::RunCancelled;
use super::ownchecks::{Own, OwnChecks};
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

#[derive(Clone, Debug, PartialEq)]
pub enum Landed {
    Pushed(String),
    Refused,
    Rechecked {
        stacked: Vec<StackedCar>,
        checked: Result<TrainCheck, RunCancelled>,
    },
}

pub trait TrainLog {
    fn say(&self, _line: &str) {}
}

pub trait TrainWorld: TrainLog + OwnChecks {
    fn enqueue(&self, car: &TrainCar);
    fn dequeue_batch(&self, max: usize) -> Vec<TrainCar>;
    fn try_lead(&self) -> bool;
    fn release_lead(&self);
    fn write_result(&self, id: &str, result: &TrainResult);
    fn read_result(&self, id: &str) -> Option<TrainResult>;
    fn fetch_main(&self) -> String;
    fn stack_car(&self, base: &str, car: &TrainCar) -> Option<String>;
    fn check_tip(&self, stacked: &[StackedCar]) -> Result<TrainCheck, RunCancelled>;
    fn push_tip(&self, stacked: &[StackedCar]) -> Landed;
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

struct OwnGuard<'a> {
    w: &'a dyn TrainWorld,
    car: &'a TrainCar,
}

impl Drop for OwnGuard<'_> {
    fn drop(&mut self) {
        self.w.own_end(self.car);
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct RedFail {
    pub bad: Vec<String>,
    pub log: String,
    pub checks: Checks,
}

struct BisectHit {
    index: usize,
    fail: RedFail,
}

enum BisectEnd {
    Ended(TrainResult),
    Cancelled,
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

    pub fn boards(
        cars: Vec<TrainCar>,
        own: &dyn Fn(&TrainCar) -> Option<Own>,
        built_on: &dyn Fn(&str, &str) -> bool,
    ) -> Vec<TrainCar> {
        let mut rated: Vec<(bool, TrainCar)> = cars
            .into_iter()
            .filter_map(|car| match own(&car) {
                Some(Own::Red(_)) => None,
                state => Some((state != Some(Own::Green), car)),
            })
            .collect();
        rated.sort_by_key(|(unproven, car)| (*unproven, car.queued_at));
        let mut left: Vec<TrainCar> = rated.into_iter().map(|(_, car)| car).collect();
        let mut order = Vec::new();
        while !left.is_empty() {
            let based = |car: &TrainCar| {
                left.iter()
                    .any(|base| base.sha != car.sha && built_on(&base.sha, &car.sha))
            };
            let next = left.iter().position(|car| !based(car)).unwrap_or(0);
            order.push(left.remove(next));
        }
        order
    }

    fn failed(car: &TrainCar, fail: RedFail) -> TrainResult {
        TrainResult::Failed {
            sha: car.sha.clone(),
            bad: fail.bad,
            log: fail.log,
            checks: fail.checks,
        }
    }

    fn red_alone(w: &dyn TrainWorld, car: &TrainCar) -> Option<TrainResult> {
        let Some(Own::Red(fail)) = w.own_of(car) else {
            return None;
        };
        w.take_out(car).then(|| Self::failed(car, fail))
    }

    pub fn join(w: &dyn TrainWorld, car: &TrainCar) -> TrainResult {
        let _own = OwnGuard { w, car };
        w.enqueue(car);
        let mut waited = false;
        let mut waiting: Option<tracing::span::EnteredSpan> = None;
        loop {
            if let Some(result) = w.read_result(&car.id) {
                if waited {
                    crate::standing::update_current(crate::standing::Standing::clear_wait);
                }
                return result;
            }
            if w.stopped() {
                if waited {
                    crate::standing::update_current(crate::standing::Standing::clear_wait);
                }
                return TrainResult::Stopping;
            }
            if let Some(failed) = Self::red_alone(w, car) {
                if waited {
                    crate::standing::update_current(crate::standing::Standing::clear_wait);
                }
                return failed;
            }
            if w.try_lead() {
                drop(waiting.take());
                if waited {
                    crate::standing::update_current(crate::standing::Standing::clear_wait);
                }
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
                    crate::standing::update_current(|s, now| {
                        s.set_wait(crate::standing::WaitWhy::MergeTrain, None, now);
                    });
                    waited = true;
                }
                if waiting.is_none() {
                    waiting =
                        Some(tracing::info_span!("wait", "for" = "train", what = "lead").entered());
                }
                w.own_start(car);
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
            if let Some(failed) = Self::red_alone(w, car) {
                return Some(failed);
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
        let mut again = None;
        while !stacked.is_empty() {
            if let [only] = stacked.as_slice() {
                w.own_end(&only.car);
            }
            let Ok(checked) = again.take().unwrap_or_else(|| w.check_tip(&stacked)) else {
                Self::take_out_known_red(w, &mut stacked);
                continue;
            };
            match checked {
                TrainCheck::Green => {
                    again = Self::land_green(w, &mut stacked);
                    if again.is_none() {
                        return;
                    }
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
                    if Self::take_out_red(w, &mut stacked) {
                        continue;
                    }
                    if Self::land_proven(w, &mut stacked) {
                        continue;
                    }
                    let red = RedFail { bad, log, checks };
                    let hit = match Self::bisect(w, &stacked, red) {
                        Ok(hit) => hit,
                        Err(BisectEnd::Ended(ended)) => {
                            Self::write_all(w, &stacked, &ended);
                            return;
                        }
                        Err(BisectEnd::Cancelled) => {
                            Self::take_out_known_red(w, &mut stacked);
                            continue;
                        }
                    };
                    let car = stacked.remove(hit.index).car;
                    w.write_result(&car.id, &Self::failed(&car, hit.fail));
                    let tail = stacked.split_off(hit.index);
                    let proven = stacked.len();
                    if !stacked.is_empty() && Self::land_green(w, &mut stacked).is_some() {
                        stacked.extend(tail);
                        Self::restack(w, &mut stacked, proven);
                        continue;
                    }
                    stacked = tail;
                    Self::restack(w, &mut stacked, 0);
                }
            }
        }
    }

    fn land_proven(w: &dyn TrainWorld, stacked: &mut Vec<StackedCar>) -> bool {
        let main = w.fetch_main();
        let Some(proven) = w.proven_on(&main, stacked) else {
            return false;
        };
        if w.check_tip(std::slice::from_ref(&proven)) != Ok(TrainCheck::Green) {
            return false;
        }
        if let Some(pos) = stacked.iter().position(|item| item.car.id == proven.car.id) {
            stacked.remove(pos);
        } else if !w.take_out(&proven.car) {
            return false;
        }
        w.say(&format!(
            "  {} is green on main's tip, lands before the bisect",
            short(&proven.car.sha)
        ));
        let mut lone = vec![proven];
        if Self::land_green(w, &mut lone).is_some() {
            lone.append(stacked);
            *stacked = lone;
        }
        Self::restack(w, stacked, 0);
        true
    }

    fn take_out_red(w: &dyn TrainWorld, stacked: &mut Vec<StackedCar>) -> bool {
        if stacked.len() < 2 {
            return false;
        }
        let running = |item: &&StackedCar| w.own_of(&item.car) == Some(Own::Running);
        while !w.stopped() && stacked.iter().filter(running).count() > 0 {
            w.sleep(POLL_SECS);
        }
        Self::take_out_known_red(w, stacked)
    }

    fn take_out_known_red(w: &dyn TrainWorld, stacked: &mut Vec<StackedCar>) -> bool {
        let mut gap = None;
        for (at, item) in std::mem::take(stacked).into_iter().enumerate() {
            if let Some(Own::Red(fail)) = w.own_of(&item.car) {
                w.write_result(&item.car.id, &Self::failed(&item.car, fail));
                gap.get_or_insert(at);
            } else {
                stacked.push(item);
            }
        }
        if let Some(from) = gap {
            Self::restack(w, stacked, from);
        }
        gap.is_some()
    }

    fn restack(w: &dyn TrainWorld, stacked: &mut Vec<StackedCar>, from: usize) {
        if from >= stacked.len() {
            return;
        }
        let tail: Vec<TrainCar> = stacked.drain(from..).map(|item| item.car).collect();
        let base = stacked
            .last()
            .map_or_else(|| w.fetch_main(), |item| item.tip.clone());
        stacked.extend(Self::stack_all(w, &base, tail));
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
        initial: RedFail,
    ) -> Result<BisectHit, BisectEnd> {
        if stacked.len() == 1 {
            return Ok(BisectHit {
                index: 0,
                fail: initial,
            });
        }
        let mut lo = 0;
        let mut hi = stacked.len() - 1;
        let mut last_red = initial;
        while lo < hi {
            let mid = lo + (hi - lo) / 2;
            let Ok(checked) = w.check_tip(&stacked[..=mid]) else {
                return Err(BisectEnd::Cancelled);
            };
            match checked {
                TrainCheck::Green => lo = mid + 1,
                TrainCheck::Red { bad, log, checks } => {
                    hi = mid;
                    last_red = RedFail { bad, log, checks };
                }
                TrainCheck::NoCi => return Err(BisectEnd::Ended(TrainResult::NoCi)),
                TrainCheck::Stopping => return Err(BisectEnd::Ended(TrainResult::Stopping)),
            }
        }
        Ok(BisectHit {
            index: lo,
            fail: last_red,
        })
    }

    fn land_green(
        w: &dyn TrainWorld,
        stacked: &mut Vec<StackedCar>,
    ) -> Option<Result<TrainCheck, RunCancelled>> {
        match w.push_tip(stacked) {
            Landed::Pushed(pushed) => {
                w.mark_shipped(stacked, &pushed);
                Self::write_all(w, stacked, &TrainResult::Shipped { sha: pushed });
                None
            }
            Landed::Refused => {
                Self::write_all(
                    w,
                    stacked,
                    &TrainResult::Conflict {
                        why: "train push failed".to_string(),
                        tip: match stacked.as_slice() {
                            [only] => Some(only.tip.clone()),
                            _ => None,
                        },
                    },
                );
                None
            }
            Landed::Rechecked {
                stacked: moved,
                checked,
            } => {
                *stacked = moved;
                Some(checked)
            }
        }
    }

    fn write_all(w: &dyn TrainWorld, stacked: &[StackedCar], result: &TrainResult) {
        for item in stacked {
            w.write_result(&item.car.id, result);
        }
    }
}
