use prw_core::state::State;
use prw_core::table::{Owner, TableDef, Who};
use serde_json::Value;

use crate::decision::{Action, Change, Decision, Move};
use crate::event::StepEvent;
use crate::flow::TABLE;
use crate::prs::{self, Pr};
use crate::question::Question;
use crate::rules::owedplan;
use crate::rules::owedword::OwedWord;
use crate::step::Step;

pub struct At<'a> {
    pub key: &'a str,
    pub step: Step,
    pub version: i64,
}

pub struct WorkFlags {
    pub fixing: bool,
    pub finishes: bool,
    pub hand: bool,
}

pub struct TicketFlags {
    pub strayed: bool,
    pub parts: bool,
    pub part_left: bool,
}

pub struct PlanFlags {
    pub no_code: bool,
    pub session_live: bool,
    pub local_ran: bool,
}

pub struct Facts<'a> {
    pub mine: bool,
    pub done: bool,
    pub prs: &'a [Pr],
    pub unread_pr: Option<&'a str>,
    pub blocker: Option<&'a str>,
    pub claimed: bool,
    pub on_it: Option<String>,
    pub reopened: Option<String>,
    pub asked_version: Option<i64>,
    pub work: WorkFlags,
    pub flags: TicketFlags,
    pub plan: PlanFlags,
}

impl Facts<'_> {
    fn nothing_to_build(&self, step: Step) -> bool {
        let written = step == Step::PlanReady || (step == Step::Plan && !self.plan.session_live);
        self.mine && !self.claimed && self.plan.no_code && written
    }

    fn local_over(&self) -> bool {
        let worked = !self.work.fixing || self.plan.local_ran;
        self.prs.is_empty() && worked && !self.plan.session_live
    }

    fn over_when_done(&self, step: Step) -> bool {
        if step == Step::Local {
            return self.local_over() && self.unread_pr.is_none();
        }
        !self.work.fixing && !Step::AFTER_PR.contains(&step)
    }

    pub fn unread_line(&self, at: &At) -> Option<String> {
        let held = self.done && at.step == Step::Local && self.local_over();
        let pr = self.unread_pr.filter(|_| held)?;
        Some(format!(
            "{}: stays at Local work: what is stored about {pr} could not be read",
            at.key
        ))
    }

    pub fn event(&self, step: Step) -> Option<(StepEvent, String)> {
        if step == Step::Done {
            return self
                .reopened
                .as_deref()
                .filter(|_| self.mine && self.blocker.is_none())
                .map(|why| (StepEvent::Reopened, why.to_string()));
        }
        if self.done && self.over_when_done(step) {
            return Some((StepEvent::AllMerged, "Jira says Done".into()));
        }
        let ended = !self.prs.is_empty() && self.prs.iter().all(|pr| !pr.open());
        if Step::AFTER_PR.contains(&step)
            && !matches!(step, Step::MovingJira | Step::YourCall)
            && ended
        {
            if self.done {
                return Some((
                    StepEvent::AllMerged,
                    "Jira says Done and no PR is open".into(),
                ));
            }
            let merged = self.prs.iter().any(|pr| pr.merged);
            match (step, merged) {
                (Step::Pr, true) if !self.flags.part_left => {
                    return Some((StepEvent::Merged, "its last PR merged".into()))
                }
                (Step::Pr, false) => {
                    return Some((StepEvent::PrClosed, "its last PR closed".into()))
                }
                _ => {}
            }
        }
        if step == Step::Finishing && !self.work.finishes {
            return Some(if self.work.hand {
                (StepEvent::ByHand, "a part by hand is left".into())
            } else {
                (
                    StepEvent::Delivered,
                    "Finish in Jira is off: nothing is owed".into(),
                )
            });
        }
        if self.mine && !self.claimed && !self.flags.parts && Step::HAND_PR.contains(&step) {
            if let Some(pr) = prs::open(self.prs) {
                return Some((
                    StepEvent::PrOpened,
                    format!("a PR of yours is open: #{}", pr.number),
                ));
            }
        }
        if self.nothing_to_build(step) {
            return Some((
                StepEvent::ByHand,
                "its plan has no step for an agent".into(),
            ));
        }
        if !self.mine
            && self.flags.strayed
            && Step::WORKING.contains(&step)
            && self.blocker.is_none()
        {
            return Some((
                StepEvent::Reassigned,
                "it is not yours in Jira any more".into(),
            ));
        }
        if step == Step::NotYours
            && self.mine
            && !self.claimed
            && self.on_it.is_none()
            && self.blocker.is_none()
        {
            return Some((StepEvent::BackOnIt, "it is yours in Jira again".into()));
        }
        if step == Step::Waits && self.mine && self.blocker.is_none() && !self.claimed {
            return Some(match &self.on_it {
                Some(line) => (StepEvent::OnIt, line.clone()),
                None => (StepEvent::SiblingDone, "its sibling is done or over".into()),
            });
        }
        None
    }

    fn owed_after(&self, from: Step, to: &str) -> Option<OwedWord> {
        match to {
            "finishing" => Some(OwedWord::Finish),
            "pr" if from == Step::NotYours && self.plan.session_live => Some(OwedWord::YoursAgain),
            _ => None,
        }
    }

    pub fn decide(&self, at: &At, table: &TableDef, siblings: bool) -> Decision {
        let Some((event, why)) = self
            .event(at.step)
            .filter(|(event, _)| (*event == StepEvent::SiblingDone) == siblings)
        else {
            return Decision::default();
        };
        let from = at.step.def().id;
        let job_kind = table
            .next_from(from)
            .find(|row| row.event == event.as_str())
            .and_then(|row| match table.state(row.to)?.owner {
                Owner::Session(kind) => Some(kind.word()),
                Owner::Itself
                | Owner::You
                | Owner::App
                | Owner::Github
                | Owner::Teammates
                | Owner::Nobody => None,
            });
        let mut changes = vec![Change::Move(Move {
            tbl: TABLE,
            key: at.key.to_string(),
            event: event.as_str(),
            by: Who::Check,
            why: why.clone(),
            job_kind,
            read: at.version,
        })];
        let mut actions = Vec::new();
        if let Some(row) = table.row(Some(from), event.as_str(), Who::Check) {
            let key = at.key;
            actions.push(Action::Log(format!("{key}: {from} → {}: {why}", row.to)));
            if at.step == Step::WaitingForGate && row.to != Step::WaitingForGate.def().id {
                changes.push(Change::Clear {
                    kind: crate::ticket::GATE_NOTE,
                    key: at.key.to_string(),
                });
            }
            if let Some(word) = self.owed_after(at.step, row.to) {
                changes.push(Change::Note {
                    kind: word.note(),
                    key: at.key.to_string(),
                    value: Value::from(1),
                });
                actions.push(Action::TellOwed(word));
            }
            match row.to {
                "plan" if event == StepEvent::Reopened => actions.push(Action::RestartFix),
                "plan" => {
                    changes.push(Change::Note {
                        kind: owedplan::NOTE,
                        key: at.key.to_string(),
                        value: Value::from(owedplan::NOT_TRIED),
                    });
                    actions.push(Action::BeginPlan);
                }
                _ => {}
            }
            if let Some(version) = self.asked_version.filter(|_| Question::ends_at(row.to)) {
                changes.extend(Question::closed_by_end(key, version));
                actions.push(Action::MirrorRound);
            }
        }
        Decision { changes, actions }
    }
}

#[cfg(test)]
#[path = "tests/flow.rs"]
mod tests;
