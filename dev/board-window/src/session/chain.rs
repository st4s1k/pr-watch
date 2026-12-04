use super::agy::Agy;
use super::masters::Masters;
use super::pool::KeyRest;
use super::Settings;
use crate::cmds::switches::Switches;
use crate::reader::agy::{AgyCatalog, Keys};
use crate::reader::settings::{Source, JOBS};
use crate::reader::sources::{EqualRow, EqualSide, Orders, Pool, Step, Way, NEON};
use jiff::Timestamp;
use std::collections::BTreeMap;
use std::path::Path;

pub struct ChainSources<'a> {
    pub order: &'a [Step],
    pub cat: &'a AgyCatalog,
    pub excluded: &'a BTreeMap<String, Vec<String>>,
    pub equal: &'a [EqualRow],
    pub company: bool,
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

    pub fn step_level(step: &Step, base: &Settings, stage: &str, src: &ChainSources) -> Settings {
        let base_key = Self::canonical_model(&base.model);
        let find = |want: &dyn Fn(&str) -> bool| -> Option<&EqualSide> {
            src.equal.iter().find_map(|row| {
                [(&row.from, &row.to), (&row.to, &row.from)]
                    .into_iter()
                    .find_map(|(a, b)| {
                        (Self::canonical_model(&a.model) == base_key
                            && a.effort == base.effort
                            && want(&b.model))
                        .then_some(b)
                    })
            })
        };
        match step {
            Step::Agy(Pool::Claude, _) => {
                let from = if Agy::is_gemini(&base.model) {
                    Self::claude_model(stage)
                } else {
                    &base.model
                };
                Settings {
                    model: Self::agy_claude(from, src.cat),
                    effort: base.effort.clone(),
                    flows: base.flows.clone(),
                }
            }
            Step::Agy(Pool::Gemini, _) => {
                let target = if Agy::is_gemini(&base.model) {
                    base.model.as_str()
                } else {
                    NEON
                };
                let target_key = Self::canonical_model(target);
                let effort = if base_key == target_key {
                    base.effort.clone()
                } else {
                    find(&|m| Self::canonical_model(m) == target_key)
                        .map_or_else(|| base.effort.clone(), |side| side.effort.clone())
                };
                Settings {
                    model: target.to_string(),
                    effort,
                    flows: base.flows.clone(),
                }
            }
            _ => {
                if !Agy::is_gemini(&base.model) {
                    return base.clone();
                }
                let own = Self::claude_model(stage);
                let effort = find(&|m| Self::canonical_model(m) == own)
                    .map_or_else(|| base.effort.clone(), |side| side.effort.clone());
                Settings {
                    model: own.to_string(),
                    effort,
                    flows: base.flows.clone(),
                }
            }
        }
    }

    fn step_excluded(step: Step, base: &Settings, label: &str, src: &ChainSources) -> bool {
        match step {
            Step::Api | Step::Subscription => {
                let mapped = Self::step_level(&step, base, label, src);
                let claude = mapped.model.as_str();
                let alias = if claude.is_empty() { "default" } else { claude };
                let canon = Self::canonical_model(alias);
                src.excluded.get(step.source()).is_some_and(|list| {
                    list.iter()
                        .any(|m| m == alias || Self::canonical_model(m) == canon)
                })
            }
            Step::Agy(..) => {
                let level = Self::step_level(&step, base, label, src);
                Orders::excluded_for(src.excluded, "antigravity", &level.model)
            }
        }
    }

    fn listed(step: Step, base: &Settings, label: &str, src: &ChainSources) -> bool {
        match step {
            Step::Agy(pool, way) => {
                let model = Self::step_level(&step, base, label, src).model;
                let on_a_key = way == Way::Api && Agy::orchestrator(&model).is_some();
                Pool::of_model(&model) == Some(pool) && src.cat.lists(&model) && !on_a_key
            }
            _ => true,
        }
    }

    fn candidates(
        src: &ChainSources,
        pick: Source,
        masters: Masters,
        base: &Settings,
        label: &str,
    ) -> Vec<Step> {
        let order: Vec<Step> = src
            .order
            .iter()
            .filter(|step| Self::listed(**step, base, label, src))
            .copied()
            .collect();
        let keep = |own: fn(&Step) -> bool, none: Step| {
            let kept: Vec<Step> = order.iter().filter(|step| own(step)).copied().collect();
            if kept.is_empty() {
                vec![none]
            } else {
                kept
            }
        };
        let mut steps = match pick {
            Source::Order => order.clone(),
            Source::Api => keep(|s| *s == Step::Api, Step::Api),
            Source::Antigravity => keep(|s| matches!(s, Step::Agy(..)), Step::Subscription),
            Source::Subscription => vec![],
        };
        let own = Step::Agy(Pool::Gemini, Way::Subscription);
        if matches!(label, "docsweep" | "docsfull" | "triage")
            && Agy::is_gemini(&base.model)
            && matches!(pick, Source::Order | Source::Antigravity)
        {
            steps.retain(|step| *step != own);
            steps.insert(0, own);
        }
        steps.retain(|step| match step {
            Step::Api => masters.api,
            Step::Agy(..) => {
                masters.agy
                    && src.keys.holds(step)
                    && !src.company
                    && Self::listed(*step, base, label, src)
            }
            Step::Subscription => true,
        });
        if !steps.contains(&Step::Subscription) {
            steps.push(Step::Subscription);
        }
        steps
    }

    pub fn api_agy(src: &ChainSources, pick: Source) -> Vec<Step> {
        let mut steps: Vec<Step> = vec![];
        if matches!(pick, Source::Order | Source::Antigravity) {
            for step in src.order {
                if matches!(step, Step::Agy(_, Way::Api)) && !steps.contains(step) {
                    steps.push(*step);
                }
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
        let mut steps = Self::candidates(src, pick, masters, base, label);
        steps.retain(|step| !Self::step_excluded(*step, base, label, src));
        steps
    }

    pub fn skipped_excluded(
        src: &ChainSources,
        pick: Source,
        masters: Masters,
        base: &Settings,
        label: &str,
    ) -> Vec<Step> {
        Self::candidates(src, pick, masters, base, label)
            .into_iter()
            .filter(|step| Self::step_excluded(*step, base, label, src))
            .collect()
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
            Step::Agy(..) => KeyRest::ready(state, *step, now),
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
            job if JOBS
                .iter()
                .any(|(k, _, stage)| *k == job && *stage == "plan") =>
            {
                "plan"
            }
            _ => "build",
        }
    }

    pub fn claude_model(key: &str) -> &'static str {
        if Self::stage(key) == "plan" {
            "opus"
        } else {
            "sonnet"
        }
    }
}
