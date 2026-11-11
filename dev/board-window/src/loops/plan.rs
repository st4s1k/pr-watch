// A plan session before the build, and one more build after a failed one (it was runner/ts/plan.ts; node keeps it for its build
// loop until that slice: change both or neither. The maintainer, 2026-10-15: "those lower models can be good with a good plan,
// and faster and cheaper"; specs/plan-build-split.md): for an item of size M or larger a plan session (runner/prompt-plan.md)
// writes the plan to a file, the build session follows it and its text goes into the build's prompt. A build that finds the
// plan wrong ends with "plan wrong: <why>": one more plan with those words, then one more build. A build that fails gets one
// more session on Opus, high, in a clean folder; none when it ran on Opus already. An S item has no plan session: its queue
// text names its files and tests. Pure: the lane's own parts of one item come in as a `Build`.
use crate::session::End;
use regex::Regex;
use std::sync::LazyLock;

/// What a caller says of the session it starts: a retry (Opus, high), the plan sessions this build follows and the failed
/// builds it takes over from (their answer files' names: their cost is the item's)
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Ask {
    pub retry: bool,
    pub plans: Vec<String>,
    pub before: Vec<String>,
}

/// One item of a lane, from its plan to its build
pub trait Build {
    /// A queue.log line
    fn say(&mut self, line: &str);
    /// "" when none
    fn read(&mut self, path: &str) -> String;
    /// A new plan file for the item, state/plans/<lane>-<slug>.md (its folder made)
    fn plan_file(&mut self) -> String;
    /// One Claude session in the item's folder
    fn session(&mut self, task: &str, label: &str, ask: &Ask) -> End;
    /// S, M, L or XL; "" when it has none
    fn size(&self) -> String;
    /// The Refactor lane: it builds straight from the spec (2026-10-30)
    fn no_plan(&self) -> bool;
    /// The plan session's task; `wrong`: the build's words, "" at first
    fn plan_task(&mut self, file: &str, wrong: &str) -> String;
    /// The build session's task, with the plan ("" for none)
    fn build_task(&mut self, plan: &str) -> String;
    /// The build folder clean for the next session; false: it cannot be
    fn fresh(&mut self, first: bool) -> bool;
    /// What the item is doing now, planning or building
    fn stage(&mut self, note: &str);
}

/// The build's words for a plan it cannot follow, in the PLAN NOTE (`end`: how its lane ends a session that failed)
pub fn plan_note(plan: &str, end: &str) -> String {
    format!(
        "\n\nPLAN NOTE (the maintainer, 2026-10-15: \"those lower models can be good with a good plan\"): a plan session wrote this plan for your item. Build exactly this plan, test first, and read only what it names. A step that cannot work as written (a file or function that is not there, a test that cannot fail first, a change that breaks another test): end {end}plan wrong: <why, in one line>. The plan:\n\n{plan}"
    )
}

/// What follows `pattern`'s words in a result line, trimmed; "" when it has none
fn said_after(pattern: &Regex, result: &str) -> String {
    pattern.captures(result).map_or(String::new(), |found| found[1].trim().to_string())
}

/// The why of a build that ends "plan wrong: <why>", "" when it does not
pub fn wrong_plan(result: &str) -> String {
    static PLAN_WRONG: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)plan wrong:(.*)$").expect("a fixed pattern"));
    said_after(&PLAN_WRONG, result)
}

/// Whether the item gets a plan session: not an S item
pub fn planned(size: &str) -> bool {
    size != "S"
}

/// A build's end that says it cannot check the item here (the engine it needs is not on the runner): its why, "" when not
pub fn cannot_check(result: &str) -> String {
    static CANNOT_CHECK: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)cannot check here:(.*)$").expect("a fixed pattern"));
    said_after(&CANNOT_CHECK, result)
}

/// A build that ends "already fixed/built at base": the item is in the base it builds on (it is being shipped): no failure
pub fn already_built(result: &str) -> bool {
    static ALREADY: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)already (?:fixed|built|done) at base").expect("a fixed pattern"));
    ALREADY.is_match(result)
}

/// A session that failed: not cut off, and its answer no READY, WAITING, "cannot check here" or "already built at base" (no
/// Opus retry for those: it would repeat the same checks, 2026-10-23)
pub fn failed(end: &End) -> bool {
    let cut = end.stopped || end.limited || end.offline || end.login || end.credit;
    let answered = end.result.starts_with("READY ") || end.result.starts_with("WAITING ");
    !cut && !answered && cannot_check(&end.result).is_empty() && !already_built(&end.result)
}

/// An answer file's name: what follows its last /
fn name_of(answer: &str) -> String {
    answer.rsplit('/').next().unwrap_or(answer).to_string()
}

/// The item from its plan to its build, the end that its lane takes: the build's, or the plan's when that ended on its stop,
/// the usage limit, the network, the login or the API credit (the lane waits and builds again, as for a build); none when the
/// folder cannot be made clean. A plan session that asks the maintainer something has made no plan: the build goes on and asks
/// it itself (only a build writes the question where the maintainer reads it)
pub fn plan_and_build(b: &mut dyn Build) -> Option<End> {
    let size = b.size();
    let mut ask = Ask::default(); // the answer files of this item's earlier sessions: their cost is its
    let mut wrong = String::new();
    let mut first = true; // the first round: a wrong plan gets one more, once
    loop {
        if !b.fresh(first) {
            return None;
        }
        let mut plan = String::new();
        if planned(&size) && !b.no_plan() {
            b.stage("planning");
            let file = b.plan_file();
            let task = b.plan_task(&file, &wrong);
            let made = b.session(&task, "plan", &Ask::default());
            ask.plans.push(name_of(&made.answer));
            if made.stopped || made.limited || made.offline || made.login || made.credit {
                return Some(made);
            }
            if made.result.starts_with("READY") {
                plan = b.read(&file).trim().to_string();
            }
            if plan.is_empty() {
                b.say("  no plan came: the build goes on without one");
            }
        }
        b.stage("building");
        let task = b.build_task(&plan);
        let mut end = b.session(&task, "build", &ask);
        let why = wrong_plan(&end.result);
        if !why.is_empty() && !plan.is_empty() && first {
            b.say(&format!("  the build found the plan wrong ({why}): one more plan"));
            ask.before.push(name_of(&end.answer));
            (wrong, first) = (why, false);
            continue;
        }
        if failed(&end) && !end.model.to_lowercase().contains("opus") {
            b.say("  the build did not finish: one more, on Opus, high");
            ask.before.push(name_of(&end.answer));
            if !b.fresh(false) {
                return None;
            }
            b.stage("building again");
            let task = b.build_task(if why.is_empty() { &plan } else { "" });
            end = b.session(&task, "build", &Ask { retry: true, ..ask.clone() });
        }
        return Some(end);
    }
}
