// The chain of steps one session tries, one after the other (the maintainer, 2026-11-14: "I want to be able to switch both of
// those, to keep them on, but the fallback still would work"): from the stage's order in state/sources.json, the row's pick, the
// two master switches and the session's model. Pure: the world says which step is ready (session/mod.rs).
use super::agy::Agy;
use super::masters::Masters;
use crate::cmds::switches::Switches;
use crate::reader::agy::AgyCatalog;
use crate::reader::settings::{Source, JOBS};
use crate::reader::sources::{Orders, Step};
use jiff::Timestamp;
use std::collections::BTreeMap;
use std::path::Path;

/// The chain of one session
pub struct Chain;

impl Chain {
    /// The Claude family alias for a full Claude model id (`claude-opus-5-5` -> `opus`), or None if not a `claude-*` id
    pub fn claude_alias(model: &str) -> Option<&str> {
        model.strip_prefix("claude-")?.split('-').next().filter(|w| !w.is_empty())
    }

    /// The Claude model alias a Claude step (API credit, Subscription, or Antigravity's "claude") runs on
    fn claude_for<'a>(model: &'a str, label: &str, cat: &AgyCatalog) -> &'a str {
        if Agy::not_claudes(model, cat) { Self::claude_model(label) } else { model }
    }

    /// Whether `step` is dropped because its model is excluded on its source
    fn step_excluded(step: &Step, model: &str, label: &str, cat: &AgyCatalog, excluded: &BTreeMap<String, Vec<String>>) -> bool {
        match step {
            Step::Api | Step::Subscription => {
                let claude = Self::claude_for(model, label, cat);
                let alias = if claude.is_empty() { "default" } else { claude };
                Orders::excluded_for(excluded, step.source(), alias)
                    || Self::claude_alias(claude).is_some_and(|family| Orders::excluded_for(excluded, step.source(), family))
            }
            Step::Agy(step_model) if step_model == "claude" => {
                if Orders::excluded_for(excluded, "antigravity", "claude") {
                    return true;
                }
                let claude = Self::claude_for(model, label, cat);
                let agy_id = Agy::name("claude", &crate::session::Settings { model: claude.to_string(), ..Default::default() });
                Orders::excluded_for(excluded, "antigravity", &agy_id)
                    || (!claude.is_empty() && Orders::excluded_for(excluded, "antigravity", claude))
            }
            Step::Agy(step_model) => Orders::excluded_for(excluded, "antigravity", step_model),
        }
    }

    /// The chain before excluded models are filtered out: switches, Fable, unlisted models and truncation at a running Subscription are applied
    fn candidates(
        order: &[Step],
        pick: Source,
        masters: Masters,
        model: &str,
        label: &str,
        cat: &AgyCatalog,
        excluded: &BTreeMap<String, Vec<String>>,
    ) -> Vec<Step> {
        let order: Vec<Step> = order.iter().filter(|step| step.listed(cat)).cloned().collect();
        let keep = |own: fn(&Step) -> bool, none: Step| {
            let kept: Vec<Step> = order.iter().filter(|step| own(step)).cloned().collect();
            if kept.is_empty() { vec![none] } else { kept }
        };
        let mut steps = match pick {
            Source::Order => order.clone(),
            Source::Api => keep(|s| *s == Step::Api, Step::Api),
            Source::Antigravity => keep(|s| matches!(s, Step::Agy(_)), Step::claude()),
            Source::Subscription => vec![],
        };
        if matches!(label, "docsweep" | "triage") && Agy::is_gemini(model) && matches!(pick, Source::Order | Source::Antigravity) {
            steps.insert(0, Step::Agy(model.to_string()));
        }
        steps.retain(|step| match step {
            Step::Api => masters.api,
            Step::Agy(_) => masters.agy && !crate::session::Settings::is_fable(model) && step.listed(cat),
            Step::Subscription => true,
        });
        let sub_excluded = Self::step_excluded(&Step::Subscription, model, label, cat, excluded);
        if !sub_excluded {
            if let Some(at) = steps.iter().position(|step| *step == Step::Subscription) {
                steps.truncate(at); // nothing comes after a running subscription
            }
            steps.push(Step::Subscription);
        } else if !steps.contains(&Step::Subscription) {
            steps.push(Step::Subscription); // kept in candidates so skipped_excluded reports it, then dropped by Chain::of
        }
        steps
    }

    /// The steps of a session of `label` on `model`: Order takes the stage's `order`, Api its Api steps (else the credit alone),
    /// Antigravity its Antigravity steps (else Antigravity's Claude), Subscription none. A switch that is off drops its steps and
    /// so does a Fable model for Antigravity (it has none). An Antigravity model `cat` does not list is dropped from the order
    /// first. Steps whose model is in `excluded` for that source are dropped. The docs sweep and the triage on a Gemini model,
    /// on Order or Antigravity, start on that model, and the chain goes on with the Claude one. It ends with one Subscription unless excluded
    pub fn of(
        order: &[Step],
        pick: Source,
        masters: Masters,
        model: &str,
        label: &str,
        cat: &AgyCatalog,
        excluded: &BTreeMap<String, Vec<String>>,
    ) -> Vec<Step> {
        let mut steps = Self::candidates(order, pick, masters, model, label, cat, excluded);
        steps.retain(|step| !Self::step_excluded(step, model, label, cat, excluded));
        steps
    }

    /// Steps dropped from the chain only because their model is in `excluded` for their source
    pub fn skipped_excluded(
        order: &[Step],
        pick: Source,
        masters: Masters,
        model: &str,
        label: &str,
        cat: &AgyCatalog,
        excluded: &BTreeMap<String, Vec<String>>,
    ) -> Vec<Step> {
        Self::candidates(order, pick, masters, model, label, cat, excluded)
            .into_iter()
            .filter(|step| Self::step_excluded(step, model, label, cat, excluded))
            .collect()
    }

    /// A step that is ready by the files in `state` at `now`: the credit when its switch is on and its hour has passed, an Antigravity
    /// step when its switch is on and its pool's wait (if it has one) is over. The one rule the session, `--source` and the usage gate share
    pub fn ready(step: &Step, state: &Path, now: Timestamp) -> bool {
        match step {
            Step::Api => state.join("api-key.on").exists() && !Switches::credit_rests(state, now),
            Step::Agy(_) => state.join("antigravity.on").exists() && step.pool().is_none_or(|pool| pool.ready(state, now)),
            Step::Subscription => true,
        }
    }

    /// A step a session would start on: ready, and an Antigravity pool with TOO_LOW % left or more (the session's own skip)
    pub fn can_run(step: &Step, state: &Path, now: Timestamp) -> bool {
        step.pool().map_or_else(|| Self::ready(step, state, now), |pool| pool.can_run(state, now))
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
            job if JOBS.iter().any(|(k, _, stage)| *k == job && *stage == "plan") => "plan",
            _ => "build",
        }
    }

    /// The Claude model a Claude step runs on when the setting names a model Claude has not (a Gemini one): Opus for a plan, Sonnet for a build
    pub fn claude_model(key: &str) -> &'static str {
        if Self::stage(key) == "plan" { "opus" } else { "sonnet" }
    }
}
