//! What a review did, worded for the native window's panel (`dashboard/ui/didpanel/` and `ui/cardsteps/` for the web page): a
//! pass's steps, each with what it does and how many actions it took, and every row the pass recorded under its step, with
//! the app's own bookkeeping marked. The pass is a running one (its lock's steps and rows) or a finished one (`past.reviewed`,
//! or a saved run): the window draws what is here and works out nothing.
use prw_core::clock;
use serde_json::{json, Value};

use crate::mineentry::{list, text};
use crate::ready::plural;

/// The words the app's own rows begin with, where a running pass's rows carry no kind.
const BOOK: &str = "pr-watch bookkeeping";

/// A pass as the panel shows it.
pub struct Did;

impl Did {
    /// The panel of `given`: `{key, running, done: {steps, did, title, startedAt, endedAt, head}, result: {tone, words} | null}`,
    /// as `{key, running, title, head, at, summary, result, steps, first, none}`. `summary` is the counts, "6 steps done",
    /// "2 skipped" and "61 actions"; `steps` is `{name, state, says, count, rows, empty}` for each step, with `rows`
    /// `{what: [{t, code}], why, count, book}` in the order they ran; `first` is the step the panel opens on (the running one,
    /// else the first with rows) and `none` says so when no step was kept.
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

    /// "review of 9c5502d · yesterday 20:10 · 6 min": the head the pass read, when it ended and how long it took.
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

    /// "6 steps done", "2 skipped" (none when none was) and "61 actions".
    fn summary(steps: &[Value]) -> Vec<String> {
        let count = |state: &str| steps.iter().filter(|step| step["state"] == state).count();
        let actions: i64 = steps
            .iter()
            .map(|step| step["actions"].as_i64().unwrap_or(0))
            .sum();
        let (finished, skipped) = (count("done"), count("skipped"));
        let mut said = vec![format!("{} done", plural(finished as u32, "step"))];
        if skipped > 0 {
            said.push(format!("{skipped} skipped"));
        }
        said.push(plural(actions as u32, "action"));
        said
    }

    /// One step: its name and state, what it does (a skipped one says why), its actions and the rows it recorded.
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
            "count": step["actions"].as_i64().map_or(String::new(), |n| plural(n as u32, "action")),
            "rows": own, "empty": empty,
        })
    }

    /// One row `[step, what, why, count, kind]`: what it did with the code in `like this` marked, why, how often and whether it
    /// is the app's own bookkeeping.
    fn row(row: &Value) -> Value {
        let what = text(&row[1]);
        let count = row[3].as_i64().unwrap_or(1);
        let book = text(&row[4]) == "bookkeeping" || what.starts_with(BOOK);
        json!({
            "what": Self::code(what), "why": text(&row[2]),
            "count": if count > 1 { format!("\u{d7}{count}") } else { String::new() }, "book": book,
        })
    }

    /// `read \`src/app.rs\`` as pieces: the words and the code, as on GitHub.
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
