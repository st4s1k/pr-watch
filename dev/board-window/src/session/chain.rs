use super::agy::Agy;
use super::masters::Masters;
use super::pool::KeyRest;
use super::Settings;
use crate::cmds::switches::Switches;
use crate::reader::agy::{AgyCatalog, Keys};
use crate::reader::settings::{Source, JOB_SETTINGS};
use crate::reader::sources::{Pool, Step, Way};
use jiff::Timestamp;
use prw_core::cli::Cli;
use std::path::Path;

pub struct ChainSources<'a> {
    pub order: &'a [Step],
    pub cat: &'a AgyCatalog,
    pub cells: &'a [(Step, Settings)],
    pub keys: Keys,
}

pub struct Chain;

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

#[derive(Clone, Copy, Default)]
pub struct WalkRule {
    pub week_full: bool,
    pub job_waits: bool,
    pub urgent: bool,
    pub on_gate: OnGate,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Take {
    Yes,
    Skip,
    Gated,
    Wait,
}

impl WalkRule {
    pub fn skips_subscription(self, steps: &[Step]) -> bool {
        self.week_full && (self.job_waits || Chain::has_fallback(steps))
    }

    pub fn take(
        self,
        steps: &[Step],
        step: Step,
        gated: bool,
        room: impl FnOnce() -> Option<Step>,
    ) -> Take {
        if step == Step::Subscription && self.skips_subscription(steps) {
            return Take::Skip;
        }
        if step.is_api() {
            return if gated { Take::Skip } else { Take::Yes };
        }
        if !step.paced() || self.urgent || !Chain::has_fallback(steps) {
            return Take::Yes;
        }
        if room() == Some(step) {
            Take::Yes
        } else {
            match self.on_gate {
                OnGate::Fallback => Take::Gated,
                OnGate::Wait => Take::Wait,
            }
        }
    }
}

impl Chain {
    pub fn claude_alias(model: &str) -> Option<&str> {
        model
            .strip_prefix("claude-")?
            .split('-')
            .next()
            .filter(|w| !w.is_empty())
    }

    fn canonical_model(model: &str) -> &str {
        Self::claude_alias(model).unwrap_or(model)
    }

    fn agy_claude(base: &str, cat: &AgyCatalog) -> String {
        let alias = Self::canonical_model(base);
        cat.of_pool(Pool::Claude)
            .find(|m| Self::canonical_model(&m.value) == alias)
            .map_or_else(|| base.to_string(), |m| m.value.clone())
    }

    fn cell<'a>(step: Step, base: &'a Settings, src: &'a ChainSources) -> &'a Settings {
        src.cells
            .iter()
            .find_map(|(own, cell)| (*own == step).then_some(cell))
            .unwrap_or(base)
    }

    pub fn step_level(step: &Step, base: &Settings, _stage: &str, src: &ChainSources) -> Settings {
        let cell = Self::cell(*step, base, src);
        let model = match step {
            Step::Agy(Pool::Claude, _) => Self::agy_claude(&cell.model, src.cat),
            _ => cell.model.clone(),
        };
        Settings {
            model,
            effort: cell.effort.clone(),
            flows: base.flows.clone(),
        }
    }

    pub fn offers(step: &Step, model: &str, cat: &AgyCatalog) -> bool {
        match step {
            Step::Agy(pool, way) => {
                let on_a_key = *way == Way::Api && Agy::orchestrator(model).is_some();
                Pool::of_model(model) == Some(*pool) && cat.lists(model) && !on_a_key
            }
            _ => true,
        }
    }

    fn listed(step: Step, base: &Settings, label: &str, src: &ChainSources) -> bool {
        Self::offers(
            &step,
            &Self::step_level(&step, base, label, src).model,
            src.cat,
        )
    }

    fn candidates(
        src: &ChainSources,
        pick: Source,
        masters: Masters,
        base: &Settings,
        label: &str,
    ) -> Vec<Step> {
        let available: Vec<Step> = src
            .order
            .iter()
            .copied()
            .filter(|step| {
                masters.is_on(*step)
                    && match step {
                        Step::Agy(..) => {
                            src.keys.holds(step) && Self::listed(*step, base, label, src)
                        }
                        _ => true,
                    }
            })
            .collect();
        match pick {
            Source::Api => {
                if masters.is_on(Step::Api) {
                    vec![Step::Api]
                } else {
                    vec![]
                }
            }
            Source::Antigravity => available
                .iter()
                .copied()
                .filter(|step| step.cli() == Cli::Agy)
                .collect(),
            Source::Order => {
                let mut steps = available;
                if masters.is_on(Step::Subscription) && !steps.contains(&Step::Subscription) {
                    steps.push(Step::Subscription);
                }
                steps
            }
            Source::Subscription => {
                if !masters.is_on(Step::Subscription) {
                    return vec![];
                }
                let mut steps = vec![Step::Subscription];
                for step in &available {
                    if step.cli() != Cli::Claude && !steps.contains(step) {
                        steps.push(*step);
                    }
                }
                steps
            }
        }
    }

    pub fn api_agy(src: &ChainSources, masters: Masters) -> Vec<Step> {
        let mut steps: Vec<Step> = vec![];
        for step in src.order {
            if matches!(step, Step::Agy(_, Way::Api))
                && masters.is_on(*step)
                && !steps.contains(step)
            {
                steps.push(*step);
            }
        }
        steps
    }

    pub fn of(
        src: &ChainSources,
        pick: Source,
        masters: Masters,
        base: &Settings,
        label: &str,
    ) -> Vec<Step> {
        Self::candidates(src, pick, masters, base, label)
    }

    pub fn skipped_unlisted(
        src: &ChainSources,
        _pick: Source,
        masters: Masters,
        base: &Settings,
        label: &str,
    ) -> Vec<(Step, String)> {
        if !masters.any_agy() {
            return vec![];
        }
        let mut out = vec![];
        let mut seen = vec![];
        for step in src.order {
            if seen.contains(step) {
                continue;
            }
            seen.push(*step);
            if matches!(step, Step::Agy(..))
                && masters.is_on(*step)
                && src.keys.holds(step)
                && !Self::listed(*step, base, label, src)
            {
                let model = Self::step_level(step, base, label, src).model;
                out.push((*step, model));
            }
        }
        out
    }

    pub fn ready(step: &Step, state: &Path, now: Timestamp) -> bool {
        match step {
            Step::Api => Masters::of(state).is_on(Step::Api) && !Switches::credit_rests(state, now),
            Step::Agy(..) => {
                KeyRest::ready(state, *step, now)
                    && !crate::reader::quota::read_file(state)
                        .is_some_and(|q| super::quota::PoolQuota::step_exhausted_at(&q, *step, now))
            }
            Step::Subscription => Masters::of(state).is_on(Step::Subscription),
        }
    }

    pub fn has_fallback(steps: &[Step]) -> bool {
        steps.iter().any(|step| *step != Step::Subscription)
    }

    pub fn first_ready(steps: &[Step], mut ready: impl FnMut(&Step) -> bool) -> Option<Step> {
        steps.iter().find(|step| ready(step)).copied()
    }

    pub fn first(steps: &[Step], ready: impl FnMut(&Step) -> bool) -> Step {
        Self::first_ready(steps, ready).unwrap_or(Step::Subscription)
    }

    pub fn stage(key: &str) -> &'static str {
        match key {
            "plan" | "review" => "plan",
            job if JOB_SETTINGS
                .iter()
                .any(|(k, _, stage)| *k == job && *stage == "plan") =>
            {
                "plan"
            }
            _ => "build",
        }
    }
}
