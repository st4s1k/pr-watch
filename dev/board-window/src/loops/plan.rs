// A plan session before the build, and one more build after a failed one (it was runner/ts/plan.ts. The maintainer, 2026-10-15:
// "those lower models can be good with a good plan, and faster and cheaper"; specs/plan-build-split.md): for an item of size M or larger a plan session (runner/prompt-plan.md)
// writes the plan to a file, the build session follows it and its text goes into the build's prompt. A build that finds the
// plan wrong ends with "plan wrong: <why>": one more plan with those words, then one more build. A build that fails gets one
// more session on Opus, high, in a clean folder; none when it ran on Opus already. An S item has no plan session: its queue
// text names its files and tests. After a READY build of an M, L or XL item the runner starts a review session itself
// (runner/prompt-review.md, the Review row of By size); its finds go to one fix session, two rounds at most. Pure: the lane's own parts of one item come in as a `Build`.
use crate::session::agy::is_fable;
use crate::session::{reviewed, End};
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
    /// The plan session's task; `wrong`: the build's words, "" at first
    fn plan_task(&mut self, file: &str, wrong: &str) -> String;
    /// The build session's task, with the plan ("" for none)
    fn build_task(&mut self, plan: &str) -> String;
    /// The build folder clean for the next session; false: it cannot be
    fn fresh(&mut self, first: bool) -> bool;
    /// A new file for the review's finds, state/plans/<lane>-<slug>-review.md (its folder made)
    fn review_file(&mut self) -> String;
    /// The review session's task: it reviews commit `sha` and writes its finds to `file`
    fn review_task(&mut self, file: &str, sha: &str) -> String;
    /// The review row for this item's size, "<model> <effort> <workflows>"
    fn review_on(&mut self) -> String;
    /// Whether this item gets a review after its build (the lane may say no: a batch is built as M but is a commit for each item)
    fn reviewed(&self) -> bool {
        reviewed(&self.size())
    }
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

/// A refactor build that ends "crate cycle <a> -> <b>": its park's why, "" when not. It starts with the line "who must answer:
/// <who>" when the end has one, then the cycle (no title: the row has it)
pub fn crate_cycle(result: &str) -> String {
    static CYCLE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)(crate cycle [^·]*?)\s*(?:·\s*(who must answer:.*))?$").expect("a fixed pattern"));
    CYCLE.captures(result).map_or(String::new(), |c| match c.get(2) {
        Some(who) => format!("{}; {}", who.as_str().trim(), c[1].trim()),
        None => c[1].trim().to_string(),
    })
}

/// A build or plan that ends "already fixed/built at base": the item is in its base. No failure while its ship runs; else parked
pub fn already_built(result: &str) -> bool {
    static ALREADY: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)already (?:fixed|built|done) at base").expect("a fixed pattern"));
    ALREADY.is_match(result)
}

/// A session that failed: not cut off, and its answer no READY, WAITING, "cannot check here", "crate cycle" or "already built at base" (no
/// Opus retry for those: it would repeat the same checks, 2026-10-23)
pub fn failed(end: &End) -> bool {
    let cut = end.stopped || end.limited || end.offline || end.login || end.credit;
    let answered = end.result.starts_with("READY ") || end.result.starts_with("WAITING ");
    !cut && !answered && cannot_check(&end.result).is_empty() && crate_cycle(&end.result).is_empty() && !already_built(&end.result)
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
        if planned(&size) {
            b.stage("planning");
            let file = b.plan_file();
            let task = b.plan_task(&file, &wrong);
            let made = b.session(&task, "plan", &Ask::default());
            ask.plans.push(name_of(&made.answer));
            if made.stopped || made.limited || made.offline || made.login || made.credit {
                return Some(made);
            }
            if already_built(&made.result) {
                return Some(made); // "all parts are built": no build session follows, the lane reads it as a build's end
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
        let mut retried = false; // the build that is READY now was the retry's
        if failed(&end) && !end.model.to_lowercase().contains("opus") {
            retried = true;
            b.say("  the build did not finish: one more, on Opus, high");
            ask.before.push(name_of(&end.answer));
            if !b.fresh(false) {
                return None;
            }
            b.stage("building again");
            let task = b.build_task(if why.is_empty() { &plan } else { "" });
            end = b.session(&task, "build", &Ask { retry: true, ..ask.clone() });
        }
        if end.result.starts_with("READY") && b.reviewed() {
            let plan = if why.is_empty() { plan.as_str() } else { "" }; // a plan the build found wrong is not told again
            end = review_rounds(b, &size, plan, end, &mut ask, retried);
        }
        return Some(end);
    }
}

/// The count of finds in a review's answer, `READY <N> finds`; none when it says no such thing
pub fn finds_of(result: &str) -> Option<usize> {
    static FINDS: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^READY (\d+) finds?\b").expect("a fixed pattern"));
    FINDS.captures(result).and_then(|found| found[1].parse().ok())
}

/// How many finds the fix says it fixed, `fixed <M>` (`fixed <M> of <N>`); none when it does not say
fn fixed_of(result: &str) -> Option<usize> {
    static FIXED: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"fixed (\d+)").expect("a fixed pattern"));
    FIXED.captures(result).and_then(|found| found[1].parse().ok())
}

/// The fix session's words for the review's finds, after the build prompt (`finds`: the review's file; `sha`: the commit it
/// reviewed; `n`: how many)
pub fn review_note(finds: &str, sha: &str, n: usize) -> String {
    format!(
        "\n\nRUNNER NOTE, overrides step 1 and the base above: your commit {sha} is built in this folder; check out nothing. A review found these {n} things. Fix each real one, test first. Run your check again. Fold the fix into that ONE commit (git commit --amend). End `READY <full sha> <title> · fixed <M> of {n}`, and name each find you dropped and why. The finds:\n\n{finds}"
    )
}

/// The review's model and effort as its queue.log line says them: the row's, or Opus at high when the row is Fable and the
/// session ran on another model (Fable's limit made it start again on Opus)
fn review_words(on: &str, ran: &str) -> String {
    let mut words = on.split_whitespace();
    let (model, effort) = (words.next().unwrap_or("default"), words.next().unwrap_or("default"));
    if is_fable(model) && !ran.is_empty() && !is_fable(ran) { "opus high".to_string() } else { format!("{model} {effort}") }
}

/// The review after a build that is READY: at most two rounds, each a review session and, for its finds, a fix session in the
/// same folder that folds the fix into the one commit. Returns the end the lane takes: the last fix's, the build's when a review
/// finds nothing or has no answer (the build goes on), a fix that is not READY as it is (the lane parks it, or builds again)
fn review_rounds(b: &mut dyn Build, size: &str, plan: &str, mut end: End, ask: &mut Ask, retry: bool) -> End {
    let on = b.review_on();
    for _ in 0..2 {
        let sha = end.result.split(' ').nth(1).unwrap_or("").to_string();
        let file = b.review_file();
        b.stage("reviewing");
        let task = b.review_task(&file, &sha);
        let made = b.session(&task, "review", &Ask::default());
        ask.before.push(name_of(&made.answer));
        let words = review_words(&on, &made.model);
        let finds = finds_of(&made.result);
        let text = if finds.is_some_and(|n| n > 0) { b.read(&file).trim().to_string() } else { String::new() };
        let Some(n) = finds.filter(|n| *n == 0 || !text.is_empty()) else {
            let said = if made.result.is_empty() { "cut off" } else { made.result.as_str() };
            b.say(&format!("review: {size}, {words}, no answer ({said})"));
            return end;
        };
        if n == 0 {
            b.say(&format!("review: {size}, {words}, 0 finds, 0 fixed"));
            return end;
        }
        b.stage("fixing the review's finds");
        let task = b.build_task(plan) + &review_note(&text, &sha, n);
        let fix = b.session(&task, "build", &Ask { retry, ..ask.clone() }); // the retry's commit is fixed on the retry's model
        let fixed = fixed_of(&fix.result).map_or("fixed not said".to_string(), |m| format!("{m} fixed"));
        b.say(&format!("review: {size}, {words}, {n} finds, {fixed}"));
        end = fix;
        if !end.result.starts_with("READY") {
            return end;
        }
    }
    end
}
