use super::chain::Chain;
use super::masters::Masters;
use super::quota::PoolQuota;
use crate::reader::quota::Quota;
use crate::reader::settings::{HeldPool, Source};
use crate::reader::sources::Step;
use jiff::Timestamp;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum OnGate {
    #[default]
    Wait,
    Fallback,
}

impl OnGate {
    pub fn of(fallback: bool) -> Self {
        if fallback {
            Self::Fallback
        } else {
            Self::Wait
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WaitWhy {
    Off,
    RestingKey,
    PoolEmpty(i64),
    CreditUsedUp,
    WeekFull,
    Gate,
    PinnedOff(Step),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pick {
    Picked {
        step: Step,
        has_fallback: bool,
    },
    Waits {
        why: WaitWhy,
        until: Option<i64>,
        waiting_on: Option<Step>,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Decision {
    pub pick: Pick,
    pub gated: bool,
    pub gated_sub: bool,
    pub sub_passed_for_week: bool,
}

#[derive(Clone, Copy)]
pub struct SourceState<'a> {
    pub steps: &'a [Step],
    pub pick: Source,
    pub pinned: Option<Step>,
    pub masters: Masters,
    pub key_rests: [Option<i64>; 6],
    pub quota: Option<&'a Quota>,
    pub credit_used_up_at: Option<i64>,
    pub week_full: bool,
    pub job_waits: bool,
    pub gate_held: &'a [HeldPool],
    pub on_gate: OnGate,
    pub urgent: bool,
    pub now: Timestamp,
}

impl SourceState<'_> {
    pub fn step_index(step: Step) -> usize {
        Step::ALL.iter().position(|s| *s == step).unwrap_or(2)
    }
}

#[derive(Clone, Debug)]
pub struct DiskSourceState {
    pub masters: Masters,
    pub key_rests: [Option<i64>; 6],
    pub quota: Option<Quota>,
    pub credit_used_up_at: Option<i64>,
    pub week_full: bool,
    pub gate_held: Vec<HeldPool>,
    pub on_gate: OnGate,
    pub pinned: Option<Step>,
    pub now: Timestamp,
}

impl DiskSourceState {
    pub fn as_pick<'a>(
        &'a self,
        steps: &'a [Step],
        pick: Source,
        job_waits: bool,
        urgent: bool,
    ) -> SourcePick<'a> {
        SourcePick::new(SourceState {
            steps,
            pick,
            pinned: self.pinned,
            masters: self.masters,
            key_rests: self.key_rests,
            quota: self.quota.as_ref(),
            credit_used_up_at: self.credit_used_up_at,
            week_full: self.week_full,
            job_waits,
            gate_held: &self.gate_held,
            on_gate: self.on_gate,
            urgent,
            now: self.now,
        })
    }

    pub fn step_ready(&self, step: Step) -> bool {
        self.as_pick(&[], Source::Order, false, false)
            .step_ready(step)
    }

    pub fn first_ready(&self, steps: &[Step]) -> Option<Step> {
        self.as_pick(steps, Source::Order, false, false)
            .first_ready()
    }

    pub fn earliest_until(&self, steps: &[Step]) -> Option<i64> {
        self.as_pick(steps, Source::Order, false, false)
            .earliest_until()
    }
}

pub struct SourcePick<'a> {
    state: SourceState<'a>,
}

#[derive(Clone, Copy, Default)]
struct PickFlags {
    gated: bool,
    gated_sub: bool,
    sub_passed_for_week: bool,
}

impl<'a> SourcePick<'a> {
    pub fn new(state: SourceState<'a>) -> Self {
        Self { state }
    }

    fn active_key_rest(&self, step: Step) -> Option<i64> {
        self.state.key_rests[SourceState::step_index(step)]
            .filter(|until| *until > self.state.now.as_second())
    }

    fn credit_until(&self) -> Option<i64> {
        self.state
            .credit_used_up_at
            .map(|at| at + 3600)
            .filter(|until| *until > self.state.now.as_second())
    }

    fn pool_refill(&self, step: Step) -> Option<i64> {
        self.state
            .quota
            .and_then(|q| PoolQuota::step_refill_at(q, step, self.state.now))
    }

    fn has_more_after(steps: &[Step], picked: Step) -> bool {
        steps
            .iter()
            .skip_while(|s| **s != picked)
            .skip(1)
            .any(|s| *s != picked)
    }

    pub fn step_ready(&self, step: Step) -> bool {
        match step {
            Step::Api => self.state.masters.is_on(Step::Api) && self.credit_until().is_none(),
            Step::Agy(..) => {
                self.state.masters.is_on(step)
                    && self.active_key_rest(step).is_none()
                    && !self
                        .state
                        .quota
                        .is_some_and(|q| PoolQuota::step_exhausted_at(q, step, self.state.now))
            }
            Step::Subscription => {
                self.state.masters.is_on(step) && self.active_key_rest(step).is_none()
            }
        }
    }

    pub fn ready_steps(&self) -> Vec<Step> {
        self.state
            .steps
            .iter()
            .copied()
            .filter(|step| self.step_ready(*step))
            .collect()
    }

    pub fn first_ready(&self) -> Option<Step> {
        self.state
            .steps
            .iter()
            .copied()
            .find(|step| self.step_ready(*step))
    }

    pub fn skips_subscription(&self) -> bool {
        self.state.week_full && (self.state.job_waits || Chain::has_fallback(self.state.steps))
    }

    pub fn subscription_rest(&self) -> Option<i64> {
        let waits_for_it = self.state.steps.contains(&Step::Subscription)
            && self.state.masters.is_on(Step::Subscription)
            && !self.skips_subscription();
        self.active_key_rest(Step::Subscription)
            .filter(|_| waits_for_it)
    }

    pub fn earliest_until(&self) -> Option<i64> {
        let now_sec = self.state.now.as_second();
        let skips_sub = self.skips_subscription();
        let mut best: Option<i64> = None;
        let mut take = |candidate: Option<i64>| {
            if let Some(until) = candidate.filter(|u| *u > now_sec) {
                best = Some(best.map_or(until, |cur| cur.min(until)));
            }
        };
        for &step in self.state.steps {
            if !self.state.masters.is_on(step) {
                continue;
            }
            match step {
                Step::Subscription if skips_sub => continue,
                Step::Subscription => {
                    if let Some(until) = self.active_key_rest(step) {
                        take(Some(until));
                        continue;
                    }
                }
                Step::Agy(..) => {
                    take(self.active_key_rest(step));
                    take(self.pool_refill(step));
                }
                Step::Api => take(self.credit_until()),
            }
            for held in self.state.gate_held {
                if held.step == step {
                    take(held.goes_on);
                }
            }
        }
        best
    }

    fn wait_reason(&self, gated: bool, sub_passed_for_week: bool) -> WaitWhy {
        if self.state.pick == Source::Order {
            if let Some(pin) = self.state.pinned {
                if !self.state.masters.is_on(pin) {
                    return WaitWhy::PinnedOff(pin);
                }
            }
        }
        if gated {
            return WaitWhy::Gate;
        }
        if sub_passed_for_week {
            return WaitWhy::WeekFull;
        }
        if let Some(min_refill) = self
            .state
            .steps
            .iter()
            .filter(|step| self.state.masters.is_on(**step))
            .filter_map(|step| self.pool_refill(*step))
            .min()
        {
            return WaitWhy::PoolEmpty(min_refill);
        }
        if self
            .state
            .steps
            .iter()
            .any(|step| self.state.masters.is_on(*step) && self.active_key_rest(*step).is_some())
        {
            return WaitWhy::RestingKey;
        }
        if self.state.masters.is_on(Step::Api)
            && self.state.steps.contains(&Step::Api)
            && self.credit_until().is_some()
        {
            return WaitWhy::CreditUsedUp;
        }
        WaitWhy::Off
    }

    fn collect_fallback_pools(
        steps: &[Step],
        start: usize,
        tried: &[bool],
        skips_sub: bool,
        is_open: &mut impl FnMut(usize, Step) -> bool,
    ) -> Vec<Step> {
        steps
            .iter()
            .enumerate()
            .skip(start)
            .filter(|&(i, s)| {
                !tried.get(i).copied().unwrap_or(false)
                    && s.paced()
                    && (*s != Step::Subscription || !skips_sub)
                    && is_open(i, *s)
            })
            .map(|(_, s)| *s)
            .collect()
    }

    pub fn decide_with(
        &self,
        tried: &[bool],
        mut step_open: impl FnMut(usize, Step) -> bool,
        mut room: impl FnMut(&[Step]) -> Option<Step>,
    ) -> Decision {
        let skips_sub = self.skips_subscription();
        let mut open_cache: Vec<Option<bool>> = vec![None; self.state.steps.len()];
        let mut is_open = |i: usize, s: Step| -> bool {
            open_cache[i].unwrap_or_else(|| {
                let ok = step_open(i, s);
                open_cache[i] = Some(ok);
                ok
            })
        };
        let mut flags = PickFlags::default();
        let mut first_waiting: Option<Step> = None;
        let mut asked_room = false;
        let mut cached_room: Option<Step> = None;

        for (idx, &step) in self.state.steps.iter().enumerate() {
            if tried.get(idx).copied().unwrap_or(false) || !is_open(idx, step) {
                continue;
            }
            if step == Step::Subscription && skips_sub {
                flags.sub_passed_for_week = true;
                continue;
            }
            if step.is_api() {
                if flags.gated {
                    continue;
                }
                return Self::picked(self.state.steps, step, flags);
            }
            if !step.paced() || self.state.urgent || !Chain::has_fallback(self.state.steps) {
                return Self::picked(self.state.steps, step, flags);
            }
            if !asked_room {
                cached_room = match self.state.on_gate {
                    OnGate::Wait => room(&[step]),
                    OnGate::Fallback => room(&Self::collect_fallback_pools(
                        self.state.steps,
                        idx,
                        tried,
                        skips_sub,
                        &mut is_open,
                    )),
                };
                asked_room = true;
            }
            if cached_room == Some(step) {
                return Self::picked(self.state.steps, step, flags);
            }
            flags.gated = true;
            if step == Step::Subscription {
                flags.gated_sub = true;
            }
            if first_waiting.is_none() {
                first_waiting = Some(step);
            }
            if self.state.on_gate == OnGate::Wait {
                break;
            }
        }
        let why = self.wait_reason(flags.gated, flags.sub_passed_for_week);
        let waiting_on = if matches!(why, WaitWhy::PinnedOff(_)) {
            self.state.pinned
        } else {
            first_waiting
        };
        Decision {
            pick: Pick::Waits {
                why,
                until: self.earliest_until(),
                waiting_on,
            },
            gated: flags.gated,
            gated_sub: flags.gated_sub,
            sub_passed_for_week: flags.sub_passed_for_week,
        }
    }

    fn picked(steps: &[Step], step: Step, flags: PickFlags) -> Decision {
        Decision {
            pick: Pick::Picked {
                step,
                has_fallback: Self::has_more_after(steps, step),
            },
            gated: flags.gated,
            gated_sub: flags.gated_sub,
            sub_passed_for_week: flags.sub_passed_for_week,
        }
    }

    pub fn decide_tried(
        &self,
        tried: &[bool],
        room: impl FnMut(&[Step]) -> Option<Step>,
    ) -> Decision {
        self.decide_with(tried, |_, step| self.step_ready(step), room)
    }

    pub fn decide(&self, room: impl FnMut(&[Step]) -> Option<Step>) -> Pick {
        self.decide_tried(&[], room).pick
    }

    pub fn decide_held(&self) -> Pick {
        self.decide(|pools| {
            pools
                .iter()
                .copied()
                .find(|s| !self.state.gate_held.iter().any(|h| h.step == *s))
        })
    }

    pub fn display_step(&self, fallback: Step) -> (Step, bool) {
        match self.decide_held() {
            Pick::Picked { step, has_fallback } => (step, has_fallback),
            Pick::Waits { waiting_on, .. } => {
                let step = waiting_on.unwrap_or(fallback);
                (step, Self::has_more_after(self.state.steps, step))
            }
        }
    }
}
