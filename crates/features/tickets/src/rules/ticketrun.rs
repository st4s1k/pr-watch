use prw_core::session::Kind;
use prw_pr::pr::Pr as PrState;

use crate::step::Step;

#[derive(Debug, PartialEq, Eq)]
pub enum StepGate {
    Continue,
    Resume,
    Reopen,
    Ended,
    Refused(String),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RowOwner {
    Missing,
    NotMine,
    Mine,
}

#[derive(Debug, PartialEq, Eq)]
pub enum RowGate {
    Ok,
    NotAmongYours,
    Refused(String),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TicketPrState {
    Nothing,
    Open,
    Ended,
}

#[derive(Debug, PartialEq, Eq)]
pub enum RestartAction {
    None,
    ReleaseOwn,
    RestartFresh,
}

pub struct RestartFacts<'a> {
    pub you: bool,
    pub jira_done: bool,
    pub own_task: bool,
    pub step_word: Option<&'a str>,
    pub prs: TicketPrState,
}

impl RestartFacts<'_> {
    pub fn decide(&self) -> RestartAction {
        if !self.you || self.jira_done {
            return RestartAction::None;
        }
        if self.own_task {
            match self.prs {
                TicketPrState::Open => RestartAction::ReleaseOwn,
                TicketPrState::Nothing => RestartAction::RestartFresh,
                TicketPrState::Ended => RestartAction::None,
            }
        } else if self.step_word == Some("done") && self.prs == TicketPrState::Nothing {
            RestartAction::RestartFresh
        } else {
            RestartAction::None
        }
    }
}

pub struct StartPlan;

impl StartPlan {
    pub fn step_gate(
        key: &str,
        step_word: Option<&str>,
        you: bool,
        reopen_waits: bool,
        has_ended: bool,
    ) -> StepGate {
        match step_word {
            None => StepGate::Continue,
            Some("stopped" | "waiting_for_gate") if you => StepGate::Resume,
            Some(_) if you && has_ended => StepGate::Ended,
            Some("plan") if reopen_waits => StepGate::Reopen,
            Some(state) => {
                StepGate::Refused(format!("{key} is already {}", state.replace('_', " ")))
            }
        }
    }

    pub fn hold_gate(
        claim_held: Option<&str>,
        pr_hold: Option<&str>,
        teammate_pr: Option<&str>,
    ) -> Option<String> {
        claim_held
            .or(pr_hold)
            .or(teammate_pr)
            .map(ToString::to_string)
    }

    pub fn row_gate(
        key: &str,
        owner: RowOwner,
        you: bool,
        in_progress: bool,
        on_origin: Option<&str>,
    ) -> RowGate {
        match owner {
            RowOwner::Missing => return RowGate::NotAmongYours,
            RowOwner::NotMine => return RowGate::Refused(format!("{key} is not yours in Jira")),
            RowOwner::Mine => {}
        }
        if you && in_progress {
            if let Some(line) = on_origin {
                return RowGate::Refused(line.to_string());
            }
        }
        RowGate::Ok
    }
}

#[derive(Debug, PartialEq, Eq)]
pub enum BeginPlanOutcome {
    TellLive,
    Refused(String),
    GoOnLast,
    LaunchFresh,
}

pub struct BeginPlanGuard<'a> {
    pub has_live_session: bool,
    pub on_it: Option<&'a str>,
    pub has_last: bool,
}

impl BeginPlanGuard<'_> {
    pub fn decide(&self) -> BeginPlanOutcome {
        if self.has_live_session {
            BeginPlanOutcome::TellLive
        } else if let Some(line) = self.on_it {
            BeginPlanOutcome::Refused(line.to_string())
        } else if self.has_last {
            BeginPlanOutcome::GoOnLast
        } else {
            BeginPlanOutcome::LaunchFresh
        }
    }
}

pub struct PickUp;

impl PickUp {
    pub fn fresh_kind(step: Option<Step>) -> Kind {
        if matches!(step, Some(Step::Build | Step::Test)) {
            Kind::Build
        } else {
            Kind::Plan
        }
    }

    pub fn should_build_from_plan(last_kind: Kind, step: Option<Step>) -> bool {
        last_kind == Kind::Plan && Self::fresh_kind(step) == Kind::Build
    }
}

#[derive(Debug, PartialEq, Eq)]
pub enum ReworkResume {
    ResumeSession(String),
    AlreadyRunning(String),
    FreshPlan,
    MissingSession(String),
}

pub struct ReworkPlan;

impl ReworkPlan {
    pub fn guard(
        was_stopped: bool,
        claim_held: Option<&str>,
        found_hold: Option<&str>,
    ) -> Option<String> {
        if !was_stopped {
            return None;
        }
        claim_held.or(found_hold).map(ToString::to_string)
    }

    pub fn resume_step(
        key: &str,
        session_id: Option<&str>,
        session_ended: bool,
        has_ticket: bool,
    ) -> ReworkResume {
        if let Some(id) = session_id {
            if session_ended {
                ReworkResume::ResumeSession(format!("{key}: session {id} goes on"))
            } else {
                ReworkResume::AlreadyRunning(format!("{key}: session {id} goes on"))
            }
        } else if has_ticket {
            ReworkResume::FreshPlan
        } else {
            ReworkResume::MissingSession(format!("{key}: no build session to resume"))
        }
    }
}

pub struct ResumeAt;

impl ResumeAt {
    pub fn step(left: Option<Step>, has_conversation: bool) -> Step {
        match left {
            Some(Step::Pr) => Step::Pr,
            Some(step @ (Step::Plan | Step::Build | Step::Test)) if has_conversation => step,
            _ => Step::Read,
        }
    }
}

pub struct PrFilter;

impl PrFilter {
    pub fn should_stop(state: &str) -> bool {
        state == PrState::Reworking.id()
    }

    pub fn should_resume(is_stopped: bool, left: Option<PrState>) -> bool {
        is_stopped && left == Some(PrState::Reworking)
    }
}

#[derive(Debug, PartialEq, Eq)]
pub enum BuildChoice {
    NoSession(String),
    ResumeBuild(String),
    FromPlan(String),
}

pub struct BuildPlan;

impl BuildPlan {
    pub fn choice(key: &str, last_id: Option<&str>, last_kind: Option<Kind>) -> BuildChoice {
        match (last_id, last_kind) {
            (Some(id), Some(Kind::Build)) => {
                BuildChoice::ResumeBuild(format!("{key}: building, session {id} goes on"))
            }
            (Some(id), _) => BuildChoice::FromPlan(id.to_string()),
            (None, _) => BuildChoice::NoSession(format!(
                "{key}: building; no session of PR Watch's is on it to go on"
            )),
        }
    }

    pub fn build_ask(build_word: String, told: Option<String>) -> String {
        std::iter::once(build_word)
            .chain(told)
            .collect::<Vec<_>>()
            .join("\n")
    }
}

#[cfg(test)]
#[path = "tests/ticketrun.rs"]
mod tests;
