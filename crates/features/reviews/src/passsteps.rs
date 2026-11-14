//! The six steps of a pass as the page draws them (their words, state and count) and the rows each step did. A pass
//! is where it entered its steps and when, which of them it skips from its start, and the tool calls its session made.
use std::cmp::Ordering;

use prw_sessions::did::Done;
use serde_json::{json, Value};

use crate::lock::STEPS;

const WHAT: [&str; 6] = [
    "holds the merge while the review runs",
    "reads the story and its acceptance criteria",
    "reads every changed file at the PR head",
    "looks for problems and tries to disprove each one",
    "posts one comment per problem, on its line, with a fix",
    "posts the verdict and takes the lock off",
];
const COMMENTS: usize = 5;
const STOPPED: &str = "stopped during this step";
const NOT_ENTERED: &str = "not entered";
/// A step a finished pass never entered says why in its own words.
const NEVER: [(usize, &str); 2] = [(2, "no ticket read"), (COMMENTS, "nothing posted")];
/// A private review puts nothing on GitHub: it skips the lock, the comments and the verdict.
pub const PRIVATE: [(usize, &str); 3] = [
    (1, "a private review: no lock on GitHub"),
    (COMMENTS, "a private review: its findings show on My PRs"),
    (6, "a private review: no verdict on GitHub"),
];

/// Where a pass is: the steps it entered, each with the time (the first is where it began), and the steps it skips
/// from its start, each with why.
pub struct Pass<'a> {
    pub moves: &'a [(usize, i64)],
    pub skips: &'a [(usize, &'a str)],
}

/// How far the pass got: it runs, it was stopped, or it finished at step `last` having posted `comments`.
pub enum Ending {
    Running,
    Stopped,
    Finished { last: usize, comments: usize },
}

impl Pass<'_> {
    fn step(&self) -> usize {
        self.moves.last().map_or(1, |(step, _)| *step)
    }

    /// The step a row made at `at` belongs to: the last one entered by then, before them all the first.
    fn step_at(&self, at: i64) -> usize {
        let by_then = self.moves.iter().rev().find(|(_, from)| *from <= at);
        by_then.or(self.moves.first()).map_or(1, |(step, _)| *step)
    }

    fn rows_by_step<'r>(&self, rows: &'r [Done]) -> [Vec<&'r Done>; 6] {
        let mut by_step: [Vec<&Done>; 6] = Default::default();
        rows.iter()
            .for_each(|row| by_step[self.step_at(row.at) - 1].push(row));
        by_step
    }

    fn skipped(&self, step: usize) -> Option<&str> {
        self.skips
            .iter()
            .find(|(skipped, _)| *skipped == step)
            .map(|(_, why)| *why)
    }

    /// Done or skipped, for a step of a pass that finished: a step entered, one before the first entered or inside a
    /// later one (a status that jumped 2, 4, 6) is done; Comments is done when something was posted.
    fn finished(
        &self,
        step: usize,
        last: usize,
        comments: usize,
    ) -> (&'static str, Option<String>) {
        let mut entered: Vec<usize> = self.moves.iter().map(|(entered, _)| *entered).collect();
        entered.push(last);
        let (first, furthest) = (entered.iter().min(), entered.iter().max());
        let nothing_posted = step == COMMENTS && comments == 0;
        let done = entered.contains(&step)
            || first.is_some_and(|first| step < *first)
            || (step == COMMENTS && comments > 0)
            || (furthest.is_some_and(|furthest| step < *furthest) && !nothing_posted);
        if done {
            return ("done", None);
        }
        let why = NEVER.iter().find(|(never, _)| *never == step);
        (
            "skipped",
            Some(why.map_or(NOT_ENTERED, |(_, why)| why).into()),
        )
    }

    fn state(&self, step: usize, ending: &Ending) -> (&'static str, Option<String>) {
        if let Some(why) = self.skipped(step) {
            return ("skipped", Some(why.into()));
        }
        let side = step.cmp(&self.step());
        match (ending, side) {
            (Ending::Running, Ordering::Less) | (Ending::Stopped, Ordering::Less) => ("done", None),
            (Ending::Running, Ordering::Equal) => ("working", None),
            (Ending::Stopped, Ordering::Equal) => ("skipped", Some(STOPPED.into())),
            (Ending::Running | Ending::Stopped, Ordering::Greater) => ("waiting", None),
            (Ending::Finished { last, comments }, _) => self.finished(step, *last, *comments),
        }
    }

    /// The six steps: {name, what, state, why, actions}; a done or working step counts the tool calls made in it.
    pub fn steps(&self, rows: &[Done], ending: &Ending) -> Vec<Value> {
        let by_step = self.rows_by_step(rows);
        (1..=6)
            .map(|step| {
                let (state, why) = self.state(step, ending);
                let count = by_step[step - 1].len();
                let actions = (["done", "working"].contains(&state) && count > 0).then_some(count);
                json!({"name": STEPS[step - 1], "what": WHAT[step - 1], "state": state, "why": why, "actions": actions})
            })
            .collect()
    }

    /// Every row of the pass, step by step: [step, what, why, ×, kind]; a repeat is merged where it first ran.
    pub fn did(&self, rows: &[Done]) -> Vec<Value> {
        let mut listed = Vec::new();
        for (step, rows) in self.rows_by_step(rows).iter().enumerate() {
            let mut merged: Vec<(&Done, usize)> = Vec::new();
            for row in rows {
                match merged
                    .iter_mut()
                    .find(|(one, _)| (&one.what, &one.why) == (&row.what, &row.why))
                {
                    Some((_, count)) => *count += 1,
                    None => merged.push((row, 1)),
                }
            }
            listed.extend(merged.into_iter().map(|(row, count)| {
                json!([
                    STEPS[step],
                    row.what,
                    row.why,
                    count,
                    if row.book { "bookkeeping" } else { "" }
                ])
            }));
        }
        listed
    }
}

impl Ending {
    /// The one line a finished pass folds to: "all 6 steps done", "4 steps done, 2 skipped", or "stopped".
    pub fn title(&self, steps: &[Value]) -> String {
        if matches!(self, Ending::Stopped) {
            return "stopped".into();
        }
        let skipped = steps
            .iter()
            .filter(|step| step["state"] == "skipped")
            .count();
        let done = steps.len() - skipped;
        match (skipped, done) {
            (0, _) => format!("all {done} steps done"),
            (_, 1) => format!("1 step done, {skipped} skipped"),
            _ => format!("{done} steps done, {skipped} skipped"),
        }
    }
}
