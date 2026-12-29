use prw_core::states;

use crate::event::StepEvent;
use crate::flow::TABLE;
use crate::question;
use crate::ticket::Ticket;
use prw_core::session::Kind;
use prw_core::state::{link, table_of, Link, State};
use prw_core::table::{Limit, Mover, Owner, StateDef, TableDef, Who};
use prw_store::registry::{Registry, Rule};

states!(Step {
    Read,
    Plan,
    Waits,
    PlanReady,
    Build,
    Test,
    Pr,
    Finishing,
    Local,
    MovingJira,
    YourCall,
    Done,
    Over,
    NotYours,
    Stopped,
    WaitingForGate,
});

const fn def(state: Step) -> StateDef {
    type M = Mover;
    let waits = StateDef::waits;
    match state {
        Step::Read => waits(
            "read",
            "Reading",
            M::session(Kind::Plan, Limit::reread(60, "stop"), "stopped"),
        ),
        Step::Plan => waits(
            "plan",
            "Planning",
            M::session(Kind::Plan, Limit::reread(60, "stop"), "stopped"),
        ),
        Step::Waits => waits(
            "waits",
            "Waits for a subtask",
            M::check(
                Owner::App,
                "sibling_done",
                Limit::Wait("its subtask ends first"),
            ),
        ),
        Step::PlanReady => waits(
            "plan_ready",
            "Plan ready",
            M::you("build it", Limit::Remind),
        ),
        Step::Build => waits(
            "build",
            "Building",
            M::session(Kind::Build, Limit::reread(75, "stop"), "stopped"),
        ),
        Step::Test => waits(
            "test",
            "Testing",
            M::session(Kind::Build, Limit::reread(60, "stop"), "stopped"),
        ),
        Step::Pr => waits(
            "pr",
            "PR open",
            M::check(
                Owner::App,
                "pr_merged_or_closed",
                Limit::Wait("its PRs decide"),
            ),
        ),
        Step::Finishing => waits(
            "finishing",
            "Finishing",
            M::session(Kind::Build, Limit::send(120, "late"), "over"),
        ),
        Step::Local => waits(
            "local",
            "Local work",
            M::session(Kind::Local, Limit::reread(60, "late"), "over"),
        ),
        Step::MovingJira => waits(
            "moving_jira",
            "Moving in Jira",
            M::check(
                Owner::App,
                "jira_moved",
                Limit::Wait("a sibling, main's run, your answer or a failed call"),
            ),
        ),
        Step::YourCall => waits(
            "your_call",
            "Your call",
            M::you("not now or move in Jira", Limit::Remind),
        ),
        Step::Done => StateDef::over("done", "Done"),
        Step::Over => waits(
            "over",
            "Over",
            M::check(Owner::App, "all_merged", Limit::Remind),
        ),
        Step::NotYours => waits(
            "not_yours",
            "Not yours",
            M::you("back on it", Limit::Remind),
        ),
        Step::Stopped => waits("stopped", "Stopped", M::you("resume", Limit::Remind)),
        Step::WaitingForGate => waits(
            "waiting_for_gate",
            "Waiting for gate",
            M::check(Owner::App, "gate_open", Limit::Wait("usage gate reopens")),
        ),
    }
}

const SESSION: &[Who] = &[Who::ANY_SESSION];
const CHECK: &[Who] = &[Who::Check];
const BUILDERS: &[Who] = &[Who::You, Who::App, Who::ANY_SESSION];
const CHECK_OR_SESSION: &[Who] = &[Who::Check, Who::ANY_SESSION];
const YOU: &[Who] = &[Who::You];
const CHECK_OR_YOU: &[Who] = &[Who::Check, Who::You];
const STOPPERS: &[Who] = &[Who::App, Who::Check, Who::You];
const RESUMERS: &[Who] = &[Who::App, Who::You];
const BACK: &[Who] = &[Who::Check, Who::You, Who::ANY_SESSION];

const STOPPED: &[Link<Step>] = &[
    link(StepEvent::Resume, Step::Read, RESUMERS),
    link(StepEvent::ChangeAsked, Step::Build, RESUMERS),
    link(StepEvent::Plan, Step::Plan, RESUMERS).quiet(),
    link(StepEvent::Test, Step::Test, RESUMERS).quiet(),
    link(StepEvent::PrOpened, Step::Pr, RESUMERS).quiet(),
];

const APP: &[Who] = &[Who::App];
const APP_OR_CHECK: &[Who] = &[Who::App, Who::Check];
const APP_OR_SESSION: &[Who] = &[Who::App, Who::ANY_SESSION];
const GATE_RESUMERS: &[Who] = &[Who::App, Who::Check, Who::You];

const WAITING_FOR_GATE: &[Link<Step>] = &[
    link(StepEvent::GateOpen, Step::Read, RESUMERS).quiet(),
    link(StepEvent::Plan, Step::Plan, RESUMERS).quiet(),
    link(StepEvent::NotBuilt, Step::PlanReady, RESUMERS).quiet(),
    link(StepEvent::BuildIt, Step::Build, RESUMERS).quiet(),
    link(StepEvent::Test, Step::Test, RESUMERS).quiet(),
    link(StepEvent::PrOpened, Step::Pr, GATE_RESUMERS).quiet(),
    link(StepEvent::Stop, Step::Stopped, STOPPERS).quiet(),
];

const GATE_FROM: [Step; 6] = [
    Step::Read,
    Step::Plan,
    Step::PlanReady,
    Step::Build,
    Step::Test,
    Step::Pr,
];

const STARTERS: &[Who] = &[Who::You, Who::App, Who::ANY_SESSION];

impl Step {
    pub const WORKING: [Step; 8] = [
        Step::Read,
        Step::Plan,
        Step::Waits,
        Step::PlanReady,
        Step::Build,
        Step::Test,
        Step::Pr,
        Step::WaitingForGate,
    ];

    pub const HAND_PR: [Step; 6] = [
        Step::Plan,
        Step::PlanReady,
        Step::Build,
        Step::Test,
        Step::Over,
        Step::NotYours,
    ];

    pub const AFTER_PR: [Step; 6] = [
        Step::Pr,
        Step::Finishing,
        Step::Local,
        Step::MovingJira,
        Step::YourCall,
        Step::Over,
    ];

    const CLOSING_DRAWN: [Step; 3] = [Step::Pr, Step::Finishing, Step::Over];

    pub(crate) fn began(self) -> bool {
        match self {
            Step::Plan
            | Step::PlanReady
            | Step::Build
            | Step::Test
            | Step::Pr
            | Step::Finishing
            | Step::Local
            | Step::YourCall
            | Step::Over
            | Step::Stopped
            | Step::WaitingForGate => true,
            Step::Read | Step::Waits | Step::MovingJira | Step::Done | Step::NotYours => false,
        }
    }

    pub(crate) fn work_ended(self) -> bool {
        match self {
            Step::Finishing
            | Step::Local
            | Step::MovingJira
            | Step::YourCall
            | Step::Done
            | Step::Over => true,
            Step::Read
            | Step::Plan
            | Step::Waits
            | Step::PlanReady
            | Step::Build
            | Step::Test
            | Step::Pr
            | Step::NotYours
            | Step::Stopped
            | Step::WaitingForGate => false,
        }
    }

    pub(crate) fn jira(self) -> Option<Column> {
        match self {
            Step::Read
            | Step::Plan
            | Step::PlanReady
            | Step::Build
            | Step::Test
            | Step::Stopped
            | Step::WaitingForGate
            | Step::Finishing
            | Step::Local => Some(Column::Start),
            Step::Pr => Some(Column::PrOpened),
            Step::MovingJira | Step::YourCall | Step::Over => Some(Column::Merged),
            Step::Waits | Step::Done | Step::NotYours => None,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Column {
    Start,
    PrOpened,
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

const PLAN_LINKS: &[Link<Step>] = &[
    link(StepEvent::Written, Step::PlanReady, SESSION),
    link(StepEvent::Defer, Step::Waits, SESSION).quiet(),
    link(StepEvent::ByHand, Step::Local, CHECK_OR_SESSION).quiet(),
    link(StepEvent::PrOpened, Step::Pr, CHECK),
];

const OVER_LINKS: &[Link<Step>] = &[
    link(StepEvent::FinishedLate, Step::MovingJira, SESSION),
    link(StepEvent::Worked, Step::MovingJira, SESSION),
    link(StepEvent::PrOpened, Step::Pr, CHECK).quiet(),
];

const BUILD_LINKS: &[Link<Step>] = &[
    link(StepEvent::Test, Step::Test, SESSION),
    link(StepEvent::PrOpened, Step::Pr, CHECK),
    link(StepEvent::NotBuilt, Step::PlanReady, APP).quiet(),
];

impl State for Step {
    type Event = StepEvent;
    const TABLE: &'static str = TABLE;
    const ALL: &'static [Step] = Step::ALL;

    fn def(self) -> StateDef {
        def(self)
    }

    fn links(self) -> &'static [Link<Step>] {
        match self {
            Step::Read => {
                const {
                    &[
                        link(StepEvent::Plan, Step::Plan, SESSION),
                        link(StepEvent::Defer, Step::Waits, SESSION).quiet(),
                    ]
                }
            }
            Step::Plan => PLAN_LINKS,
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
                        link(StepEvent::Defer, Step::Waits, SESSION).quiet(),
                        link(StepEvent::BuildIt, Step::Build, BUILDERS),
                        link(StepEvent::ByHand, Step::Local, CHECK_OR_SESSION).quiet(),
                        link(StepEvent::PrOpened, Step::Pr, CHECK),
                    ]
                }
            }
            Step::Build => BUILD_LINKS,
            Step::Test => {
                const {
                    &[
                        link(StepEvent::Fix, Step::Build, SESSION),
                        link(StepEvent::PrOpened, Step::Pr, CHECK_OR_SESSION),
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
                        link(StepEvent::ByHand, Step::Local, CHECK_OR_SESSION),
                        link(StepEvent::Late, Step::Over, CHECK),
                    ]
                }
            }
            Step::Local => {
                const {
                    &[
                        link(StepEvent::Worked, Step::MovingJira, SESSION),
                        link(StepEvent::Late, Step::Over, CHECK),
                    ]
                }
            }
            Step::MovingJira => {
                const {
                    &[
                        link(StepEvent::InJira, Step::Done, CHECK_OR_YOU),
                        link(StepEvent::NotNow, Step::Done, YOU),
                        link(StepEvent::NoWay, Step::YourCall, CHECK),
                    ]
                }
            }
            Step::YourCall => {
                const {
                    &[
                        link(StepEvent::InJira, Step::Done, CHECK_OR_YOU),
                        link(StepEvent::NotNow, Step::Done, YOU),
                        link(StepEvent::Way, Step::MovingJira, CHECK),
                    ]
                }
            }
            Step::Done => const { &[link(StepEvent::Reopened, Step::Plan, CHECK_OR_YOU)] },
            Step::Over => OVER_LINKS,
            Step::NotYours => {
                const {
                    &[
                        link(StepEvent::BackOnIt, Step::Plan, BACK),
                        link(StepEvent::PrOpened, Step::Pr, CHECK_OR_YOU),
                    ]
                }
            }
            Step::Stopped => STOPPED,
            Step::WaitingForGate => WAITING_FOR_GATE,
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

    fn shared() -> Vec<(Step, Link<Step>)> {
        let done = Step::ALL
            .iter()
            .filter(|from| !matches!(**from, Step::Done | Step::MovingJira | Step::YourCall))
            .map(|&from| {
                let done = link(StepEvent::AllMerged, Step::Done, CHECK);
                (
                    from,
                    if Step::CLOSING_DRAWN.contains(&from) {
                        done
                    } else {
                        done.quiet()
                    },
                )
            });
        let taken = Step::WORKING.into_iter().flat_map(|from| {
            let reassigned = link(StepEvent::Reassigned, Step::NotYours, CHECK_OR_YOU);
            let claimed = link(StepEvent::Claimed, Step::NotYours, YOU);
            if from == Step::WaitingForGate {
                [(from, reassigned.quiet()), (from, claimed.quiet())]
            } else {
                [(from, reassigned), (from, claimed)]
            }
        });
        let stopped = [Step::Read, Step::Plan, Step::Build, Step::Test]
            .map(|from| (from, link(StepEvent::Stop, Step::Stopped, STOPPERS)));
        let gated = GATE_FROM.map(|from| {
            (
                from,
                link(StepEvent::GateHold, Step::WaitingForGate, APP_OR_CHECK).quiet(),
            )
        });
        done.chain(taken).chain(stopped).chain(gated).collect()
    }
}

const WORKING_FACTS: &[&str] = &["new", "indeterminate"];
pub(crate) const DELIVERED_FACTS: &[&str] = &["indeterminate", "done"];

const PLANNING: [Step; 2] = [Step::Read, Step::Plan];

const NO_PLAN_WHILE_ON_IT: Rule = Rule {
    name: "no plan session while someone is on the ticket",
    check: |conn, key| Ticket::of(conn, key).on_it_before_plan(conn),
};

pub fn table() -> TableDef {
    let ids: Vec<&str> = Step::WORKING.iter().map(|state| def(*state).id).collect();
    table_of::<Step>()
        .true_while(&ids, WORKING_FACTS)
        .true_while(&[def(Step::Finishing).id], DELIVERED_FACTS)
}

pub fn register(registry: &mut Registry) {
    registry.add(table());
    registry.add_rule(
        Step::TABLE,
        &PLANNING.map(|step| def(step).id),
        NO_PLAN_WHILE_ON_IT,
    );
    registry.add(question::table());
    registry.add(crate::newcomment::table());
}

#[cfg(test)]
#[path = "tests/step.rs"]
mod tests;
