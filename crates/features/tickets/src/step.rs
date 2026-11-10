//! A ticket's step, from reading it to done (dev/specs/state-machine.md). Its PR's states are the PR table's.
use prw_core::states;

use crate::event::StepEvent;
use crate::work;
use prw_core::session::Kind;
use prw_core::table::{build, Move, Owner, Rule, StateDef, TableDef, Who};

states!(Step {
    Read,
    Plan,
    Waits,
    PlanReady,
    Build,
    Test,
    Pr,
    Finishing,
    Done,
    Over,
    NotYours,
    Stopped,
});

const fn waits(id: &'static str, word: &'static str, owner: Owner, limit: Option<u32>) -> StateDef {
    StateDef {
        id,
        word,
        owner,
        limit,
        end: false,
    }
}

fn def(state: Step) -> StateDef {
    match state {
        Step::Read => waits("read", "Reading", Owner::Session(Kind::Plan), Some(60)),
        Step::Plan => waits("plan", "Planning", Owner::Session(Kind::Plan), Some(60)),
        Step::Waits => waits("waits", "Waits for a subtask", Owner::App, None),
        Step::PlanReady => waits("plan_ready", "Plan ready", Owner::You, None),
        Step::Build => waits("build", "Building", Owner::Session(Kind::Build), Some(75)),
        Step::Test => waits("test", "Testing", Owner::Session(Kind::Build), Some(60)),
        Step::Pr => waits("pr", "PR open", Owner::App, None),
        Step::Finishing => waits(
            "finishing",
            "Finishing",
            Owner::Session(Kind::Build),
            Some(120),
        ),
        Step::Done => StateDef {
            id: "done",
            word: "Done",
            owner: Owner::Nobody,
            limit: None,
            end: true,
        },
        Step::Over => waits("over", "Over", Owner::App, None),
        Step::NotYours => waits("not_yours", "Not yours", Owner::You, None),
        Step::Stopped => waits("stopped", "Stopped", Owner::You, None),
    }
}

const SESSION: &[Who] = &[Who::Session];
const CHECK: &[Who] = &[Who::Check];
/// Build it is yours, or the Build switch's (the app), or the session's own word.
const BUILDERS: &[Who] = &[Who::You, Who::App, Who::Session];
const CHECK_OR_SESSION: &[Who] = &[Who::Check, Who::Session];
const YOU: &[Who] = &[Who::You];
const CHECK_OR_YOU: &[Who] = &[Who::Check, Who::You];
const STOPPERS: &[Who] = &[Who::App, Who::Check, Who::You];
const RESUMERS: &[Who] = &[Who::App, Who::You];
const BACK: &[Who] = &[Who::Check, Who::You, Who::Session];

const APP_OR_SESSION: &[Who] = &[Who::App, Who::Session];

/// Start reads the ticket as you or the app; the plan session goes on from there.
const STARTERS: &[Who] = &[Who::You, Who::App, Who::Session];

const FIRST: [(StepEvent, Step, &[Who]); 3] = [
    (StepEvent::Read, Step::Read, STARTERS),
    (StepEvent::Plan, Step::Plan, SESSION),
    (StepEvent::Wait, Step::Waits, APP_OR_SESSION),
];

/// The steps a ticket works through, which a reassignment or Stop can interrupt.
const WORKING: [Step; 7] = [
    Step::Read,
    Step::Plan,
    Step::Waits,
    Step::PlanReady,
    Step::Build,
    Step::Test,
    Step::Pr,
];

/// The steps whose Done the picture draws: a late or delivered one, and the step a PR is open in. The rest says nothing
/// the Done box does not.
const DONE_DRAWN: [Step; 3] = [Step::Pr, Step::Finishing, Step::Over];

/// A move: (from, event, to, who may send it).
type Row = (Step, StepEvent, Step, &'static [Who]);

/// The moves, and apart from them those the picture leaves out.
fn moves() -> (Vec<Row>, Vec<Row>) {
    let mut rows: Vec<Row> = vec![
        (Step::Read, StepEvent::Plan, Step::Plan, SESSION),
        (Step::Plan, StepEvent::Written, Step::PlanReady, SESSION),
        (Step::Waits, StepEvent::SiblingDone, Step::Plan, CHECK),
        (Step::Waits, StepEvent::OnIt, Step::NotYours, CHECK),
        (Step::PlanReady, StepEvent::Changes, Step::Plan, SESSION),
        (Step::PlanReady, StepEvent::BuildIt, Step::Build, BUILDERS),
        (Step::Build, StepEvent::Test, Step::Test, SESSION),
        (Step::Test, StepEvent::Fix, Step::Build, SESSION),
        (Step::Test, StepEvent::PrOpened, Step::Pr, SESSION),
        (Step::Pr, StepEvent::ChangeAsked, Step::Build, SESSION),
        (
            Step::Pr,
            StepEvent::Merged,
            Step::Finishing,
            CHECK_OR_SESSION,
        ),
        (Step::Pr, StepEvent::PrClosed, Step::Over, CHECK),
        (Step::Finishing, StepEvent::Delivered, Step::Done, SESSION),
        (Step::Finishing, StepEvent::Late, Step::Over, CHECK),
        (Step::Over, StepEvent::FinishedLate, Step::Done, SESSION),
        (Step::NotYours, StepEvent::BackOnIt, Step::Plan, BACK),
        (Step::Stopped, StepEvent::Resume, Step::Read, RESUMERS),
    ];
    // Jira's Done wins from every step but Done itself; after the PR steps the check also waits for no PR open.
    let mut quiet = Vec::new();
    for from in Step::ALL.iter().filter(|from| **from != Step::Done) {
        let row = (*from, StepEvent::AllMerged, Step::Done, CHECK);
        if DONE_DRAWN.contains(from) {
            rows.push(row);
        } else {
            quiet.push(row);
        }
    }
    for from in WORKING {
        rows.push((from, StepEvent::Reassigned, Step::NotYours, CHECK_OR_YOU));
        rows.push((from, StepEvent::Claimed, Step::NotYours, YOU));
    }
    for from in [Step::Read, Step::Plan, Step::Build, Step::Test] {
        rows.push((from, StepEvent::Stop, Step::Stopped, STOPPERS));
    }
    (rows, quiet)
}

/// Jira's category for a ticket while its step is working: not done yet.
const WORKING_FACTS: &[&str] = &["new", "indeterminate"];
/// Jira's category for a ticket whose work is delivered or being delivered.
const DELIVERED_FACTS: &[&str] = &["indeterminate", "done"];

/// The rows with the words the table keeps.
fn worded(rows: &[Row]) -> Vec<Move<Step>> {
    rows.iter()
        .map(|&(from, event, to, by)| (from, event.as_str(), to, by))
        .collect()
}

/// The step a db word names, if it names one.
pub fn parse(id: &str) -> Option<Step> {
    Step::ALL.iter().copied().find(|step| def(*step).id == id)
}

/// The steps that run a plan session.
const PLANNING: [Step; 2] = [Step::Read, Step::Plan];

/// Never a plan session on a ticket someone is on, by any move into the planning steps: Start, the wait, a click, the
/// CLI. It sits on the steps, not on a sender (it missed twice: 2026-11-03 Start and Plan only, 2026-11-05 the wait).
const NO_PLAN_WHILE_ON_IT: Rule = Rule {
    name: "no plan session while someone is on the ticket",
    check: |conn, key| work::on_it_by_pr(conn, key).map_or(Ok(()), Err),
};

pub fn table() -> TableDef {
    let ids: Vec<&str> = WORKING.iter().map(|state| def(*state).id).collect();
    let (told, quiet) = moves();
    let first = FIRST.map(|(event, to, by)| (event.as_str(), to, by));
    build("step", Step::ALL, def, &first, &worded(&told))
        .quiet(def, &worded(&quiet))
        .rule(&PLANNING.map(|step| def(step).id), NO_PLAN_WHILE_ON_IT)
        .true_while(&ids, WORKING_FACTS)
        .true_while(
            &[def(Step::Finishing).id, def(Step::Done).id],
            DELIVERED_FACTS,
        )
}
