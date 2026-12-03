use super::agy::Agy;
use super::masters::Masters;
use super::pool::KeyRest;
use super::Settings;
use crate::cmds::switches::Switches;
use crate::reader::agy::AgyCatalog;
use crate::reader::settings::{Source, JOBS};
use crate::reader::sources::{EqualRow, EqualSide, Orders, Step};
use jiff::Timestamp;
use std::collections::BTreeMap;
use std::path::Path;

pub struct ChainSources<'a> {
    pub order: &'a [Step],
    pub cat: &'a AgyCatalog,
    pub excluded: &'a BTreeMap<String, Vec<String>>,
    pub equal: &'a [EqualRow],
    pub company: bool,
    pub keyed: bool,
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

    pub fn step_level(step: &Step, base: &Settings, stage: &str, equal: &[EqualRow]) -> Settings {
        let base_key = Self::canonical_model(&base.model);
        let find = |want: &dyn Fn(&str) -> bool| -> Option<&EqualSide> {
            equal.iter().find_map(|row| {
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
            Step::Agy(target) => {
                let target_key = Self::canonical_model(target);
                let effort = if base_key == target_key {
                    base.effort.clone()
                } else {
                    find(&|m| Self::canonical_model(m) == target_key)
                        .map_or_else(|| base.effort.clone(), |side| side.effort.clone())
                };
                Settings {
                    model: target.clone(),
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

    fn step_excluded(step: &Step, base: &Settings, label: &str, src: &ChainSources) -> bool {
        match step {
            Step::Api | Step::Subscription => {
                let mapped = Self::step_level(step, base, label, src.equal);
                let claude = mapped.model.as_str();
                let alias = if claude.is_empty() { "default" } else { claude };
                let canon = Self::canonical_model(alias);
                src.excluded.get(step.source()).is_some_and(|list| {
                    list.iter()
                        .any(|m| m == alias || Self::canonical_model(m) == canon)
                })
            }
            Step::Agy(step_model) => Orders::excluded_for(src.excluded, "antigravity", step_model),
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
            .filter(|step| step.listed(src.cat))
            .cloned()
            .collect();
        let keep = |own: fn(&Step) -> bool, none: Step| {
            let kept: Vec<Step> = order.iter().filter(|step| own(step)).cloned().collect();
            if kept.is_empty() {
                vec![none]
            } else {
                kept
            }
        };
        let mut steps = match pick {
            Source::Order => order.clone(),
            Source::Api => keep(|s| *s == Step::Api, Step::Api),
            Source::Antigravity => keep(|s| matches!(s, Step::Agy(_)), Step::Subscription),
            Source::Subscription => vec![],
        };
        if matches!(label, "docsweep" | "docsfull" | "triage")
            && Agy::is_gemini(&base.model)
            && matches!(pick, Source::Order | Source::Antigravity)
        {
            steps.insert(0, Step::Agy(base.model.clone()));
        }
        steps.retain(|step| match step {
            Step::Api => masters.api,
            Step::Agy(_) => masters.agy && src.keyed && !src.company && step.listed(src.cat),
            Step::Subscription => true,
        });
        if !steps.contains(&Step::Subscription) {
            steps.push(Step::Subscription);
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
        steps.retain(|step| !Self::step_excluded(step, base, label, src));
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
            .filter(|step| Self::step_excluded(step, base, label, src))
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
            Step::Agy(_) => KeyRest::ready(state, now),
            Step::Subscription => true,
        }
    }

    pub fn first_ready(steps: &[Step], mut ready: impl FnMut(&Step) -> bool) -> Option<Step> {
        steps.iter().find(|step| ready(step)).cloned()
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
