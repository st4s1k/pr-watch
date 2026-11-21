//! A ticket's step, from reading it to done (dev/specs/state-machine.md). Its PR's states are the PR table's.
use prw_core::states;

use crate::event::StepEvent;
use crate::flow::TABLE;
use crate::storyline::StoryLine;
use crate::ticket::Ticket;
use crate::{question, told};
use prw_core::check::Place;
use prw_core::session::Kind;
use prw_core::state::{link, table_of, Link, State};
use prw_core::table::{Limit, Owner, Registry, Rule, StateDef, TableDef, Who};

states!(Step {
    Read,
    Plan,
    Waits,
    PlanReady,
    Build,
    Test,
    Pr,
    Finishing,
    MovingJira,
    Done,
    Over,
    NotYours,
    Stopped,
});

const fn waits(id: &'static str, word: &'static str, owner: Owner, limit: Limit) -> StateDef {
    StateDef {
        id,
        word,
        owner,
        limit: Some(limit),
        end: false,
    }
}

fn def(state: Step) -> StateDef {
    match state {
        Step::Read => waits(
            "read",
            "Reading",
            Owner::Session(Kind::Plan),
            Limit::reread(60, "stop"),
        ),
        Step::Plan => waits(
            "plan",
            "Planning",
            Owner::Session(Kind::Plan),
            Limit::reread(60, "stop"),
        ),
        Step::Waits => waits(
            "waits",
            "Waits for a subtask",
            Owner::App,
            Limit::Wait("its subtask ends first"),
        ),
        Step::PlanReady => waits("plan_ready", "Plan ready", Owner::You, Limit::Remind),
        Step::Build => waits(
            "build",
            "Building",
            Owner::Session(Kind::Build),
            Limit::reread(75, "stop"),
        ),
        Step::Test => waits(
            "test",
            "Testing",
            Owner::Session(Kind::Build),
            Limit::reread(60, "stop"),
        ),
        Step::Pr => waits("pr", "PR open", Owner::App, Limit::Wait("its PRs decide")),
        Step::Finishing => waits(
            "finishing",
            "Finishing",
            Owner::Session(Kind::Build),
            Limit::send(120, "late"),
        ),
        Step::MovingJira => waits(
            "moving_jira",
            "Moving in Jira",
            Owner::App,
            Limit::Wait("a sibling, main's run, your answer or a failed call"),
        ),
        Step::Done => StateDef {
            id: "done",
            word: "Done",
            owner: Owner::Nobody,
            limit: None,
            end: true,
        },
        Step::Over => waits("over", "Over", Owner::You, Limit::Remind),
        Step::NotYours => waits("not_yours", "Not yours", Owner::You, Limit::Remind),
        Step::Stopped => waits("stopped", "Stopped", Owner::You, Limit::Remind),
    }
}

const SESSION: &[Who] = &[Who::ANY_SESSION];
const CHECK: &[Who] = &[Who::Check];
/// Build it is yours, or the Build switch's (the app), or the session's own word.
const BUILDERS: &[Who] = &[Who::You, Who::App, Who::ANY_SESSION];
const CHECK_OR_SESSION: &[Who] = &[Who::Check, Who::ANY_SESSION];
const YOU: &[Who] = &[Who::You];
const CHECK_OR_YOU: &[Who] = &[Who::Check, Who::You];
const STOPPERS: &[Who] = &[Who::App, Who::Check, Who::You];
const RESUMERS: &[Who] = &[Who::App, Who::You];
const BACK: &[Who] = &[Who::Check, Who::You, Who::ANY_SESSION];

const APP_OR_SESSION: &[Who] = &[Who::App, Who::ANY_SESSION];

/// Start reads the ticket as you or the app; the plan session goes on from there.
const STARTERS: &[Who] = &[Who::You, Who::App, Who::ANY_SESSION];

impl Step {
    /// The steps a ticket works through, which a reassignment or Stop can interrupt.
    pub const WORKING: [Step; 7] = [
        Step::Read,
        Step::Plan,
        Step::Waits,
        Step::PlanReady,
        Step::Build,
        Step::Test,
        Step::Pr,
    ];

    /// The steps from the PR step on, where the PRs decide. The picture draws their Done; the rest says nothing the
    /// Done box does not.
    pub const AFTER_PR: [Step; 4] = [Step::Pr, Step::Finishing, Step::MovingJira, Step::Over];

    /// The Settings row each step wants Jira to have reached (the Jira column of the step table); none for a step that
    /// asks nothing of Jira.
    pub(crate) fn jira(self) -> Option<Column> {
        match self {
            Step::Read
            | Step::Plan
            | Step::PlanReady
            | Step::Build
            | Step::Test
            | Step::Stopped
            | Step::Finishing => Some(Column::Start),
            Step::Pr => Some(Column::PrOpened),
            Step::MovingJira | Step::Over => Some(Column::Merged),
            Step::Waits | Step::Done | Step::NotYours => None,
        }
    }
}

/// The Jira column of the step table: which Settings rows a step's tickets are moved by.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Column {
    /// Its session started: the row "start".
    Start,
    /// Its PR opened: the row "pr".
    PrOpened,
    /// Its PR merged: the rows "merge", "story" and "hand".
    Merged,
}

impl Column {
    pub(crate) fn word(self) -> &'static str {
        match self {
            Column::Start => "start",
            Column::PrOpened => "pr_opened",
            Column::Merged => "merged",
        }
    }
}

impl State for Step {
    type Event = StepEvent;
    const TABLE: &'static str = TABLE;
    const ALL: &'static [Step] = Step::ALL;

    fn def(self) -> StateDef {
        def(self)
    }

    fn links(self) -> &'static [Link<Step>] {
        match self {
            Step::Read => const { &[link(StepEvent::Plan, Step::Plan, SESSION)] },
            Step::Plan => const { &[link(StepEvent::Written, Step::PlanReady, SESSION)] },
            Step::Waits => {
                const {
                    &[
                        link(StepEvent::SiblingDone, Step::Plan, CHECK),
                        link(StepEvent::OnIt, Step::NotYours, CHECK),
                    ]
                }
            }
            Step::PlanReady => {
                const {
                    &[
                        link(StepEvent::Changes, Step::Plan, SESSION),
                        link(StepEvent::BuildIt, Step::Build, BUILDERS),
                    ]
                }
            }
            Step::Build => const { &[link(StepEvent::Test, Step::Test, SESSION)] },
            Step::Test => {
                const {
                    &[
                        link(StepEvent::Fix, Step::Build, SESSION),
                        link(StepEvent::PrOpened, Step::Pr, SESSION),
                    ]
                }
            }
            Step::Pr => {
                const {
                    &[
                        link(StepEvent::ChangeAsked, Step::Build, SESSION),
                        link(StepEvent::Merged, Step::Finishing, CHECK_OR_SESSION),
                        link(StepEvent::PrClosed, Step::Over, CHECK),
                    ]
                }
            }
            Step::Finishing => {
                const {
                    &[
                        link(StepEvent::Delivered, Step::MovingJira, CHECK_OR_SESSION),
                        link(StepEvent::Late, Step::Over, CHECK),
                    ]
                }
            }
            Step::MovingJira => {
                const {
                    &[
                        link(StepEvent::InJira, Step::Done, CHECK_OR_YOU),
                        link(StepEvent::NotNow, Step::Done, YOU),
                    ]
                }
            }
            Step::Done => const { &[link(StepEvent::Reopened, Step::Plan, CHECK_OR_YOU)] },
            Step::Over => const { &[link(StepEvent::FinishedLate, Step::MovingJira, SESSION)] },
            Step::NotYours => {
                const {
                    &[
                        link(StepEvent::BackOnIt, Step::Plan, BACK),
                        link(StepEvent::PrOpened, Step::Pr, CHECK_OR_YOU),
                    ]
                }
            }
            Step::Stopped => const { &[link(StepEvent::Resume, Step::Read, RESUMERS)] },
        }
    }

    fn first() -> &'static [Link<Step>] {
        const {
            &[
                link(StepEvent::Read, Step::Read, STARTERS),
                link(StepEvent::Plan, Step::Plan, SESSION),
                link(StepEvent::Wait, Step::Waits, APP_OR_SESSION),
                link(StepEvent::Reopened, Step::Plan, YOU),
            ]
        }
    }

    /// Jira's Done wins from every step but Done and Moving in Jira (after the PR steps the check also waits for no PR
    /// open); Moving in Jira ends only by `InJira` or Not now, so a move held for the story is not lost. A
    /// reassignment or a claim takes a working step; Stop takes a step that runs a session.
    fn shared() -> Vec<(Step, Link<Step>)> {
        let done = Step::ALL
            .iter()
            .filter(|from| !matches!(**from, Step::Done | Step::MovingJira))
            .map(|&from| {
                let done = link(StepEvent::AllMerged, Step::Done, CHECK);
                (
                    from,
                    if Step::AFTER_PR.contains(&from) {
                        done
                    } else {
                        done.quiet()
                    },
                )
            });
        let taken = Step::WORKING.into_iter().flat_map(|from| {
            [
                (
                    from,
                    link(StepEvent::Reassigned, Step::NotYours, CHECK_OR_YOU),
                ),
                (from, link(StepEvent::Claimed, Step::NotYours, YOU)),
            ]
        });
        let stopped = [Step::Read, Step::Plan, Step::Build, Step::Test]
            .map(|from| (from, link(StepEvent::Stop, Step::Stopped, STOPPERS)));
        done.chain(taken).chain(stopped).collect()
    }
}

/// Jira's category for a ticket while its step is working: not done yet.
const WORKING_FACTS: &[&str] = &["new", "indeterminate"];
/// Jira's category for a ticket whose work is delivered or being delivered.
pub(crate) const DELIVERED_FACTS: &[&str] = &["indeterminate", "done"];

/// The steps that run a plan session.
const PLANNING: [Step; 2] = [Step::Read, Step::Plan];

/// Never a plan session on a ticket someone is on, by any move into the planning steps: Start, the wait, a click, the
/// CLI. It sits on the steps, not on a sender (it missed twice: 2026-11-03 Start and Plan only, 2026-11-05 the wait).
const NO_PLAN_WHILE_ON_IT: Rule = Rule {
    name: "no plan session while someone is on the ticket",
    check: |conn, key| {
        Ticket::of(conn, key)
            .on_it_before_plan(conn)
            .map_or(Ok(()), Err)
    },
};

pub fn table() -> TableDef {
    let ids: Vec<&str> = Step::WORKING.iter().map(|state| def(*state).id).collect();
    table_of::<Step>()
        .rule(&PLANNING.map(|step| def(step).id), NO_PLAN_WHILE_ON_IT)
        .true_while(&ids, WORKING_FACTS)
        .true_while(
            &[
                def(Step::Finishing).id,
                def(Step::MovingJira).id,
                def(Step::Done).id,
            ],
            DELIVERED_FACTS,
        )
}

/// The step and question tables, and the step the check runs before the rest.
pub fn register(registry: &mut Registry) {
    registry.add(table());
    registry.add(question::table());
    registry.add(crate::newcomment::table());
    registry.add_step(Place::Before, StoryLine::write);
    registry.add_step(Place::After, told::sweep);
}

#[cfg(test)]
#[path = "tests/step.rs"]
mod tests;
