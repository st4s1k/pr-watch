use std::cmp::Ordering;

use prw_answers::cardrun::{DidEntry, RunStepInfo};
use prw_sessions::did::Done;
use prw_store::pass::COMMENTS;
use serde_json::Value;

use crate::lock::STEPS;

const WHAT: [&str; 6] = [
    "holds the merge while the review runs",
    "reads the story and its acceptance criteria",
    "reads every changed file at the PR head",
    "looks for problems and tries to disprove each one",
    "posts one comment per problem, on its line, with a fix",
    "posts the verdict and takes the lock off",
];
const STOPPED: &str = "stopped during this step";
const NOT_ENTERED: &str = "not entered";
const NEVER: [(usize, &str); 2] = [(2, "no ticket read"), (COMMENTS, "nothing posted")];

pub struct Pass<'a> {
    pub moves: &'a [(usize, i64)],
    pub skips: &'a [(usize, &'a str)],
}

pub enum Ending {
    Running,
    Stopped,
    Finished { last: usize, comments: usize },
}

impl Pass<'_> {
    fn step(&self) -> usize {
        self.moves.last().map_or(1, |(step, _)| *step)
    }

    fn step_at(&self, at: i64) -> usize {
        let by_then = self.moves.iter().rev().find(|(_, from)| *from <= at);
        by_then.or(self.moves.first()).map_or(1, |(step, _)| *step)
    }

    fn rows_by_step<'r>(&self, rows: &'r [Done]) -> [Vec<&'r Done>; 6] {
        let mut by_step: [Vec<&Done>; 6] = Default::default();
        for row in rows {
            by_step[self.step_at(row.at) - 1].push(row);
        }
        by_step
    }

    fn skipped(&self, step: usize) -> Option<&str> {
        self.skips
            .iter()
            .find(|(skipped, _)| *skipped == step)
            .map(|(_, why)| *why)
    }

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
            (Ending::Running | Ending::Stopped, Ordering::Less) => ("done", None),
            (Ending::Running, Ordering::Equal) => ("working", None),
            (Ending::Stopped, Ordering::Equal) => ("skipped", Some(STOPPED.into())),
            (Ending::Running | Ending::Stopped, Ordering::Greater) => ("waiting", None),
            (Ending::Finished { last, comments }, _) => self.finished(step, *last, *comments),
        }
    }

    pub fn steps_typed(&self, rows: &[Done], ending: &Ending) -> Vec<RunStepInfo> {
        let by_step = self.rows_by_step(rows);
        (1..=6)
            .map(|step| {
                let (state, why) = self.state(step, ending);
                let count = by_step[step - 1].len();
                let actions = (["done", "working"].contains(&state) && count > 0)
                    .then(|| i64::try_from(count).unwrap_or(i64::MAX));
                RunStepInfo {
                    name: STEPS[step - 1].to_string(),
                    what: WHAT[step - 1].to_string(),
                    state: state.to_string(),
                    why,
                    actions,
                }
            })
            .collect()
    }

    pub fn steps(&self, rows: &[Done], ending: &Ending) -> Vec<Value> {
        self.steps_typed(rows, ending)
            .into_iter()
            .map(|step| serde_json::to_value(step).unwrap_or(Value::Null))
            .collect()
    }

    pub fn did_typed(&self, rows: &[Done]) -> Vec<DidEntry> {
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
            listed.extend(merged.into_iter().map(|(row, count)| DidEntry {
                step: STEPS[step].to_string(),
                what: row.what.clone(),
                why: row.why.clone(),
                count: i64::try_from(count).unwrap_or(i64::MAX),
                kind: if row.book { "bookkeeping" } else { "" }.to_string(),
            }));
        }
        listed
    }

    pub fn did(&self, rows: &[Done]) -> Vec<Value> {
        self.did_typed(rows)
            .into_iter()
            .map(|entry| entry.json())
            .collect()
    }
}

impl Ending {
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
