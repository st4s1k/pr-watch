use prw_answers::did::{DidPanel, DidPart, DidResult, DidRow, DidStep, StepState};
use prw_types::clock;
use serde_json::Value;

use crate::mineentry::{list, text};
use crate::ready::{plural, tally};

const BOOK: &str = "pr-watch bookkeeping";

pub struct Did;

impl Did {
    pub fn panel(given: &Value, now: i64) -> Value {
        serde_json::to_value(Self::panel_typed(given, now)).unwrap_or(Value::Null)
    }

    pub fn panel_typed(given: &Value, now: i64) -> DidPanel {
        let result = given["result"].is_object().then(|| DidResult {
            tone: text(&given["result"]["tone"]).to_string(),
            words: text(&given["result"]["words"]).to_string(),
        });
        Self::of_parts(
            text(&given["key"]).to_string(),
            given["running"] == true,
            &given["done"],
            result,
            now,
        )
    }

    pub(crate) fn of_parts(
        key: String,
        running: bool,
        done: &Value,
        result: Option<DidResult>,
        now: i64,
    ) -> DidPanel {
        let steps = list(&done["steps"]);
        let rows = list(&done["did"]);
        let shown: Vec<DidStep> = steps.iter().map(|step| Self::step(step, rows)).collect();
        let first = steps
            .iter()
            .position(|step| step["state"] == "working")
            .or_else(|| shown.iter().position(|step| !step.rows.is_empty()))
            .unwrap_or(0);
        DidPanel {
            key,
            running,
            title: if running {
                "What the review is doing".into()
            } else {
                "What the review did".into()
            },
            head: if running {
                String::new()
            } else {
                Self::head(done, now)
            },
            at: if running {
                String::new()
            } else {
                text(&done["endedAt"]).to_string()
            },
            summary: Self::summary(steps),
            result,
            steps: shown,
            first,
            none: if steps.is_empty() {
                "No steps were kept for this run.".into()
            } else {
                String::new()
            },
        }
    }

    fn head(done: &Value, now: i64) -> String {
        let at = |key: &str| clock::parse(text(&done[key]));
        let took = at("endedAt")
            .zip(at("startedAt"))
            .map(|(end, start)| end - start)
            .filter(|took| *took >= 0);
        let head = Some(text(&done["head"]))
            .filter(|head| !head.is_empty())
            .map(|head| format!("review of {head}"));
        let ended = at("endedAt").map(|end| clock::when(end, now));
        [head, ended, took.map(clock::span)]
            .into_iter()
            .flatten()
            .collect::<Vec<_>>()
            .join(" \u{b7} ")
    }

    fn summary(steps: &[Value]) -> Vec<String> {
        let count = |state: &str| steps.iter().filter(|step| step["state"] == state).count();
        let actions: i64 = steps
            .iter()
            .map(|step| step["actions"].as_i64().unwrap_or(0))
            .sum();
        let (finished, skipped) = (count("done"), count("skipped"));
        let mut said = vec![format!("{} done", plural(tally(finished), "step"))];
        if skipped > 0 {
            said.push(format!("{skipped} skipped"));
        }
        said.push(plural(u32::try_from(actions).unwrap_or_default(), "action"));
        said
    }

    fn step(step: &Value, rows: &[Value]) -> DidStep {
        let name = text(&step["name"]);
        let state = StepState::of(text(&step["state"]));
        let skipped = state == StepState::Skipped;
        let says = match (skipped, text(&step["why"])) {
            (true, why) if !why.is_empty() => why,
            _ => text(&step["what"]),
        };
        let own: Vec<DidRow> = rows
            .iter()
            .filter(|row| row[0] == name)
            .map(Self::row)
            .collect();
        let empty = match (own.is_empty(), skipped) {
            (false, _) => "",
            (true, true) => "Skipped: it did nothing here.",
            (true, false) => "Nothing recorded in this step.",
        };
        let count = step["actions"].as_i64().map_or(String::new(), |n| {
            plural(u32::try_from(n).unwrap_or_default(), "action")
        });
        DidStep {
            name: name.to_string(),
            state,
            says: says.to_string(),
            count,
            rows: own,
            empty: empty.into(),
        }
    }

    fn row(row: &Value) -> DidRow {
        let what = text(&row[1]);
        let count = row[3].as_i64().unwrap_or(1);
        let book = text(&row[4]) == "bookkeeping" || what.starts_with(BOOK);
        DidRow {
            what: Self::code(what),
            why: text(&row[2]).to_string(),
            count: if count > 1 {
                format!("\u{d7}{count}")
            } else {
                String::new()
            },
            book,
        }
    }

    fn code(what: &str) -> Vec<DidPart> {
        what.split('`')
            .enumerate()
            .filter(|(_, piece)| !piece.is_empty())
            .map(|(at, piece)| DidPart {
                t: piece.to_string(),
                code: at % 2 == 1,
            })
            .collect()
    }
}

#[cfg(test)]
#[path = "tests/did.rs"]
mod tests;
