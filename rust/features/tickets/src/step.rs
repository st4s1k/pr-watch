//! A ticket's step, from reading it to done (dev/specs/state-machine.md). Its PR's states are the PR table's.
use prw_core::states;
use prw_core::table::{build, First, Move, Owner, StateDef, TableDef, Who};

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
        Step::Read => waits("read", "Reading", Owner::Session("plan"), Some(60)),
        Step::Plan => waits("plan", "Planning", Owner::Session("plan"), Some(60)),
        Step::Waits => waits("waits", "Waits for a subtask", Owner::App, None),
        Step::PlanReady => waits("plan_ready", "Plan ready", Owner::You, None),
        Step::Build => waits("build", "Building", Owner::Session("build"), Some(75)),
        Step::Test => waits("test", "Testing", Owner::Session("build"), Some(60)),
        Step::Pr => waits("pr", "PR open", Owner::App, None),
        Step::Finishing => waits("finishing", "Finishing", Owner::Session("build"), Some(120)),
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

const FIRST: [First<Step>; 3] = [
    ("read", Step::Read, STARTERS),
    ("plan", Step::Plan, SESSION),
    ("wait", Step::Waits, APP_OR_SESSION),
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

/// The moves, and apart from them those the picture leaves out.
fn moves() -> (Vec<Move<Step>>, Vec<Move<Step>>) {
    let mut rows: Vec<Move<Step>> = vec![
        (Step::Read, "plan", Step::Plan, SESSION),
        (Step::Plan, "written", Step::PlanReady, SESSION),
        (Step::Waits, "sibling_done", Step::Plan, CHECK),
        (Step::Waits, "on_it", Step::NotYours, CHECK),
        (Step::PlanReady, "changes", Step::Plan, SESSION),
        (Step::PlanReady, "build_it", Step::Build, BUILDERS),
        (Step::Build, "test", Step::Test, SESSION),
        (Step::Test, "fix", Step::Build, SESSION),
        (Step::Test, "pr_opened", Step::Pr, SESSION),
        (Step::Pr, "change_asked", Step::Build, SESSION),
        (Step::Pr, "merged", Step::Finishing, CHECK_OR_SESSION),
        (Step::Pr, "pr_closed", Step::Over, CHECK),
        (Step::Finishing, "delivered", Step::Done, SESSION),
        (Step::Finishing, "late", Step::Over, CHECK),
        (Step::Over, "finished_late", Step::Done, SESSION),
        (Step::NotYours, "back_on_it", Step::Plan, BACK),
        (Step::Stopped, "resume", Step::Read, RESUMERS),
    ];
    // Jira's Done wins from every step but Done itself; after the PR steps the check also waits for no PR open.
    let mut quiet = Vec::new();
    for from in Step::ALL.iter().filter(|from| **from != Step::Done) {
        let row = (*from, "all_merged", Step::Done, CHECK);
        if DONE_DRAWN.contains(from) {
            rows.push(row);
        } else {
            quiet.push(row);
        }
    }
    for from in WORKING {
        rows.push((from, "reassigned", Step::NotYours, CHECK_OR_YOU));
        rows.push((from, "claimed", Step::NotYours, YOU));
    }
    for from in [Step::Read, Step::Plan, Step::Build, Step::Test] {
        rows.push((from, "stop", Step::Stopped, STOPPERS));
    }
    (rows, quiet)
}

/// Jira's category for a ticket while its step is working: not done yet.
const WORKING_FACTS: &[&str] = &["new", "indeterminate"];
/// Jira's category for a ticket whose work is delivered or being delivered.
const DELIVERED_FACTS: &[&str] = &["indeterminate", "done"];

pub fn table() -> TableDef {
    let ids: Vec<&str> = WORKING.iter().map(|state| def(*state).id).collect();
    let (told, quiet) = moves();
    build("step", Step::ALL, def, &FIRST, &told)
        .quiet(def, &quiet)
        .true_while(&ids, WORKING_FACTS)
        .true_while(
            &[def(Step::Finishing).id, def(Step::Done).id],
            DELIVERED_FACTS,
        )
}
