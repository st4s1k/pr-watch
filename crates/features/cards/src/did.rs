use prw_types::clock;
use serde_json::{json, Value};

use crate::mineentry::{list, text};
use crate::ready::{plural, tally};

const BOOK: &str = "pr-watch bookkeeping";

pub struct Did;

impl Did {
    pub fn panel(given: &Value, now: i64) -> Value {
        let (done, running) = (&given["done"], given["running"] == true);
        let steps = list(&done["steps"]);
        let rows = list(&done["did"]);
        let shown: Vec<Value> = steps.iter().map(|step| Self::step(step, rows)).collect();
        let first = steps
            .iter()
            .position(|step| step["state"] == "working")
            .or_else(|| shown.iter().position(|step| step["rows"] != json!([])))
            .unwrap_or(0);
        json!({
            "key": given["key"], "running": running,
            "title": if running { "What the review is doing" } else { "What the review did" },
            "head": if running { String::new() } else { Self::head(done, now) },
            "at": if running { Value::String(String::new()) } else { done["endedAt"].clone() },
            "summary": Self::summary(steps), "result": given["result"],
            "steps": shown, "first": first,
            "none": if steps.is_empty() { "No steps were kept for this run." } else { "" },
        })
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

    fn step(step: &Value, rows: &[Value]) -> Value {
        let name = text(&step["name"]);
        let skipped = step["state"] == "skipped";
        let says = match (skipped, text(&step["why"])) {
            (true, why) if !why.is_empty() => why,
            _ => text(&step["what"]),
        };
        let own: Vec<Value> = rows
            .iter()
            .filter(|row| row[0] == name)
            .map(Self::row)
            .collect();
        let empty = match (own.is_empty(), skipped) {
            (false, _) => "",
            (true, true) => "Skipped: it did nothing here.",
            (true, false) => "Nothing recorded in this step.",
        };
        json!({
            "name": name, "state": step["state"], "says": says,
            "count": step["actions"].as_i64().map_or(String::new(), |n| plural(u32::try_from(n).unwrap_or_default(), "action")),
            "rows": own, "empty": empty,
        })
    }

    fn row(row: &Value) -> Value {
        let what = text(&row[1]);
        let count = row[3].as_i64().unwrap_or(1);
        let book = text(&row[4]) == "bookkeeping" || what.starts_with(BOOK);
        json!({
            "what": Self::code(what), "why": text(&row[2]),
            "count": if count > 1 { format!("\u{d7}{count}") } else { String::new() }, "book": book,
        })
    }

    fn code(what: &str) -> Vec<Value> {
        what.split('`')
            .enumerate()
            .filter(|(_, piece)| !piece.is_empty())
            .map(|(at, piece)| json!({"t": piece, "code": at % 2 == 1}))
            .collect()
    }
}

#[cfg(test)]
#[path = "tests/did.rs"]
mod tests;
