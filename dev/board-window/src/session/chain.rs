// The chain of steps one session tries, one after the other (the maintainer, 2026-11-14: "I want to be able to switch both of
// those, to keep them on, but the fallback still would work"): from the stage's order in state/sources.json, the row's pick, the
// two master switches and the session's model. Pure: the world says which step is ready (session/mod.rs).
use super::agy::Agy;
use super::masters::Masters;
use super::Settings;
use crate::cmds::switches::Switches;
use crate::reader::agy::AgyCatalog;
use crate::reader::settings::{Source, JOBS};
use crate::reader::sources::{EqualRow, EqualSide, Orders, Step};
use jiff::Timestamp;
use std::collections::BTreeMap;
use std::path::Path;

/// The sources configuration for resolving a session's chain: stage order, agy catalog, excluded models, and equal levels;
/// `company`: the session's prompt names company data; `keyed`: the keychain holds the Gemini key
pub struct ChainSources<'a> {
    pub order: &'a [Step],
    pub cat: &'a AgyCatalog,
    pub excluded: &'a BTreeMap<String, Vec<String>>,
    pub equal: &'a [EqualRow],
    pub company: bool,
    pub keyed: bool,
}

/// The chain of one session
pub struct Chain;

impl Chain {
    /// The Claude family alias for a full Claude model id (`claude-opus-5-5` -> `opus`), or None if not a `claude-*` id
    pub fn claude_alias(model: &str) -> Option<&str> {
        model
            .strip_prefix("claude-")?
            .split('-')
            .next()
            .filter(|w| !w.is_empty())
    }

    /// Normalizes a `claude-*` id to its Claude family alias; leaves other model ids as-is
    fn canonical_model(model: &str) -> &str {
        Self::claude_alias(model).unwrap_or(model)
    }

    /// Maps a step's model and effort from `base` using `equal`; matches both sides of each row and normalizes `claude-*` ids.
    /// A Claude step on a Gemini base runs the stage's own Claude model (Sonnet for a build, Opus for a plan), on the effort of
    /// the first row that pairs it with the base; no row keeps the base effort. Otherwise `base` is kept when no row matches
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
                // a Gemini base falls back to the stage's own Claude model, never to another one (Fable is the scarce week)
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

    /// Whether `step` is dropped because its resolved model is excluded on its source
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

    /// The chain before excluded models are filtered out: switches, the key, company data and unlisted models are applied, the order as written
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
        if matches!(label, "docsweep" | "triage")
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
            steps.push(Step::Subscription); // an order that does not list it ends on it; when excluded it stays so skipped_excluded reports it, then Chain::of drops it
        }
        steps
    }

    /// The steps of a session of `label` on `base`: Order takes the stage's `order`, Api its Api steps (else the credit alone),
    /// Antigravity its Antigravity steps (else the subscription), Subscription none. A switch that is off drops its steps, and so
    /// does a missing key or a prompt that names company data. An Antigravity model `cat` does not list is dropped from the order
    /// first. Steps whose resolved model is in `excluded` for that source are
    /// dropped. The docs sweep and the triage on a Gemini model, on Order or Antigravity, start on that model, and the chain goes
    /// on with the Claude one. The order is kept as written, steps after the Subscription too; an order that does not list the Subscription ends on it unless excluded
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

    /// Steps dropped from the chain only because their resolved model is in `excluded` for their source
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

    /// A step that is ready by the files in `state` at `now`: the credit when its switch is on and its hour has passed, an Antigravity
    /// step when its switch is on and its pool's wait (if it has one) is over. The one rule the session, `--source` and the usage gate share
    pub fn ready(step: &Step, state: &Path, now: Timestamp) -> bool {
        match step {
            Step::Api => state.join("api-key.on").exists() && !Switches::credit_rests(state, now),
            Step::Agy(_) => {
                state.join("antigravity.on").exists()
                    && step.pool().is_none_or(|pool| pool.ready(state, now))
            }
            Step::Subscription => true,
        }
    }

    /// A step a session would start on: ready, and an Antigravity pool with TOO_LOW % left or more (the session's own skip)
    pub fn can_run(step: &Step, state: &Path, now: Timestamp) -> bool {
        step.pool().map_or_else(
            || Self::ready(step, state, now),
            |pool| pool.can_run(state, now),
        )
    }

    /// The first step in `steps` that is ready; none when every step is resting, off or excluded
    pub fn first_ready(steps: &[Step], mut ready: impl FnMut(&Step) -> bool) -> Option<Step> {
        steps.iter().find(|step| ready(step)).cloned()
    }

    /// The first step that is ready, else Subscription
    pub fn first(steps: &[Step], ready: impl FnMut(&Step) -> bool) -> Step {
        Self::first_ready(steps, ready).unwrap_or(Step::Subscription)
    }

    /// The order a session of this stage or job key follows: plan and review the Plan order, a job its own stage's, any other the Build order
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

    /// The Claude model a Claude step runs on when the setting names a model Claude has not (a Gemini one): Opus for a plan, Sonnet for a build
    pub fn claude_model(key: &str) -> &'static str {
        if Self::stage(key) == "plan" {
            "opus"
        } else {
            "sonnet"
        }
    }
}
