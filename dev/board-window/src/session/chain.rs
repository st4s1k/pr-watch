use super::agy::Agy;
use super::masters::Masters;
pub use super::sourcepick::OnGate;
use super::Settings;
use crate::reader::agy::{AgyCatalog, Keys};
use crate::reader::settings::{Source, JOB_SETTINGS};
use crate::reader::sources::{Pool, Step, Way};
use prw_core::cli::Cli;

pub struct ChainSources<'a> {
    pub order: &'a [Step],
    pub pinned: Option<Step>,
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

    pub fn step_level(step: &Step, base: &Settings, src: &ChainSources) -> Settings {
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

    fn listed(step: Step, base: &Settings, src: &ChainSources) -> bool {
        Self::offers(&step, &Self::step_level(&step, base, src).model, src.cat)
    }

    fn step_available(step: Step, masters: Masters, base: &Settings, src: &ChainSources) -> bool {
        masters.is_on(step)
            && match step {
                Step::Agy(..) => src.keys.holds(&step) && Self::listed(step, base, src),
                _ => true,
            }
    }

    pub fn of(src: &ChainSources, pick: Source, masters: Masters, base: &Settings) -> Vec<Step> {
        let available: Vec<Step> = src
            .order
            .iter()
            .copied()
            .filter(|step| Self::step_available(*step, masters, base, src))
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
                if let Some(pin) = src.pinned {
                    return if Self::step_available(pin, masters, base, src) {
                        vec![pin]
                    } else {
                        vec![]
                    };
                }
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
        for step in src.order.iter().copied().chain(src.pinned) {
            if matches!(step, Step::Agy(_, Way::Api))
                && masters.is_on(step)
                && !steps.contains(&step)
            {
                steps.push(step);
            }
        }
        steps
    }

    pub fn skipped_unlisted(
        src: &ChainSources,
        masters: Masters,
        base: &Settings,
    ) -> Vec<(Step, String)> {
        if !masters.any_agy() {
            return vec![];
        }
        let mut out = vec![];
        let mut seen = vec![];
        for step in src.order.iter().copied().chain(src.pinned) {
            if seen.contains(&step) {
                continue;
            }
            seen.push(step);
            if matches!(step, Step::Agy(..))
                && masters.is_on(step)
                && src.keys.holds(&step)
                && !Self::listed(step, base, src)
            {
                let model = Self::step_level(&step, base, src).model;
                out.push((step, model));
            }
        }
        out
    }

    pub fn has_fallback(steps: &[Step]) -> bool {
        steps.iter().any(|step| *step != Step::Subscription)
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
