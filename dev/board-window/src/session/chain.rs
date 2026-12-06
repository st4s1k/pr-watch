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
            .filter(|step| match step {
                Step::Api => masters.api,
                Step::Agy(..) => {
                    masters.agy && src.keys.holds(step) && Self::listed(*step, base, label, src)
                }
                Step::Subscription => true,
            })
            .collect();
        let mut steps = match pick {
            Source::Order => available.clone(),
            Source::Subscription => vec![Step::Subscription],
            Source::Api => {
                if masters.api {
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
        };
        let fallback_for = match pick {
            Source::Order => None,
            Source::Subscription | Source::Api => Some(Cli::Claude),
            Source::Antigravity => Some(Cli::Agy),
        };
        if let Some(primary) = fallback_for {
            if primary == Cli::Agy && !steps.contains(&Step::Subscription) {
                steps.push(Step::Subscription);
            }
            for step in &available {
                if step.cli() != primary && !steps.contains(step) {
                    steps.push(*step);
                }
            }
        }
        if !steps.contains(&Step::Subscription) {
            steps.push(Step::Subscription);
        }
        steps
    }

    pub fn api_agy(src: &ChainSources, _pick: Source) -> Vec<Step> {
        let mut steps: Vec<Step> = vec![];
        for step in src.order {
            if matches!(step, Step::Agy(_, Way::Api)) && !steps.contains(step) {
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
        if !masters.agy {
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
                && src.keys.holds(step)
                && !Self::listed(*step, base, label, src)
            {
                let model = Self::step_level(step, base, label, src).model;
                out.push((*step, model));
            }
        }
        out
    }

    pub fn credit_after_subscription(
        src: &ChainSources,
        pick: Source,
        masters: Masters,
        base: &Settings,
        label: &str,
    ) -> bool {
        Self::candidates(src, pick, masters, base, label)
            .iter()
            .skip_while(|step| **step != Step::Subscription)
            .any(|step| *step == Step::Api)
    }

    pub fn ready(step: &Step, state: &Path, now: Timestamp) -> bool {
        match step {
            Step::Api => state.join("api-key.on").exists() && !Switches::credit_rests(state, now),
            Step::Agy(..) => {
                KeyRest::ready(state, *step, now)
                    && !crate::reader::quota::read_file(state)
                        .is_some_and(|q| super::quota::PoolQuota::step_exhausted_at(&q, *step, now))
            }
            Step::Subscription => true,
        }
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
