// The chain of steps one session tries, one after the other (the maintainer, 2026-11-14: "I want to be able to switch both of
// those, to keep them on, but the fallback still would work"): from the stage's order in state/sources.json, the row's pick, the
// two master switches and the session's model. Pure: the world says which step is ready (session/mod.rs).
use super::agy::Agy;
use super::masters::Masters;
use crate::cmds::switches::Switches;
use crate::reader::agy::AgyCatalog;
use crate::reader::settings::{Source, JOBS};
use crate::reader::sources::Step;
use jiff::Timestamp;
use std::path::Path;

/// The chain of one session
pub struct Chain;

impl Chain {
    /// The steps of a session of `label` on `model`: Order takes the stage's `order`, Api its Api steps (else the credit alone),
    /// Antigravity its Antigravity steps (else Antigravity's Claude), Subscription none. A switch that is off drops its steps and
    /// so does a Fable model for Antigravity (it has none). An Antigravity model `cat` does not list is dropped from the order
    /// first. The docs sweep and the triage on a Gemini model, on Order or Antigravity, start on that model, and the chain goes
    /// on with the Claude one. It ends with one Subscription
    pub fn of(order: &[Step], pick: Source, masters: Masters, model: &str, label: &str, cat: &AgyCatalog) -> Vec<Step> {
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
        if let Some(at) = steps.iter().position(|step| *step == Step::Subscription) {
            steps.truncate(at); // nothing comes after the subscription
        }
        steps.push(Step::Subscription);
        steps
    }

    /// A step that is ready by the files in `state` at `now`: the credit when its switch is on and its hour has passed, a pool when
    /// its switch is on and its wait is over. The one rule the session, `--source` and the usage gate share
    pub fn ready(step: &Step, state: &Path, now: Timestamp) -> bool {
        match step {
            Step::Api => state.join("api-key.on").exists() && !Switches::credit_rests(state, now),
            Step::Agy(_) => step.pool().is_some_and(|pool| pool.ready(state, now)),
            Step::Subscription => true,
        }
    }

    /// A step a session would start on: ready, and an Antigravity pool with TOO_LOW % left or more (the session's own skip)
    pub fn can_run(step: &Step, state: &Path, now: Timestamp) -> bool {
        step.pool().map_or_else(|| Self::ready(step, state, now), |pool| pool.can_run(state, now))
    }

    /// The first step that is ready; the last always is
    pub fn first(steps: &[Step], mut ready: impl FnMut(&Step) -> bool) -> Step {
        let last = steps.len().saturating_sub(1);
        steps.iter().enumerate().find(|(at, step)| *at == last || ready(step)).map_or(Step::Subscription, |(_, step)| step.clone())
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
