use prw_types::clock;
use serde_json::{json, Value};

use crate::mineentry::{list, text, truthy};
use crate::reviewrow::ReviewRow;
use crate::section::Section;

const CALM: &str = "nothing needs you";

#[cfg(any(test, feature = "mocks"))]
static WINDOW_CALLS: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);

pub struct ReviewBand;

impl ReviewBand {
    #[cfg(any(test, feature = "mocks"))]
    pub fn window_calls() -> usize {
        WINDOW_CALLS.load(std::sync::atomic::Ordering::Relaxed)
    }

    pub fn window(answer: &Value, now: i64) -> Value {
        #[cfg(any(test, feature = "mocks"))]
        WINDOW_CALLS.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let prs: Vec<&Value> = list(&answer["repos"])
            .iter()
            .flat_map(|repo| list(&repo["prs"]))
            .collect();
        let bands: Vec<Value> = Section::ALL
            .iter()
            .filter_map(|&section| {
                let own: Vec<&Value> = prs
                    .iter()
                    .copied()
                    .filter(|pr| pr["section"] == section.id())
                    .collect();
                if own.is_empty() && section != Section::ReviewRequested {
                    return None;
                }
                let own = Self::in_order(section, own);
                Some(Self::json(section, &own, answer, now))
            })
            .collect();
        let watched = !list(&answer["repos"]).is_empty();
        json!({
            "bands": bands, "loading": Self::loading(answer),
            "none": (!watched).then_some("No repos watched yet. Add one with + on the Repos line."),
        })
    }

    fn in_order(section: Section, mut own: Vec<&Value>) -> Vec<&Value> {
        let active =
            |pr: &&Value| std::cmp::Reverse(clock::parse(text(&pr["activeAt"])).unwrap_or(0));
        if section == Section::InReview {
            own.sort_by_key(|pr| (!truthy(&pr["needsYou"]), active(pr)));
            return own;
        }
        own.sort_by_key(active);
        own
    }

    fn json(section: Section, own: &[&Value], answer: &Value, now: i64) -> Value {
        let id = section.id();
        let needs = own.iter().filter(|pr| truthy(&pr["needsYou"])).count();
        let rows: Vec<Value> = own
            .iter()
            .map(|pr| ReviewRow::of(pr, id, answer, now))
            .collect();
        json!({
            "name": id, "title": section.title(), "count": rows.len(), "needs": needs,
            "said": if rows.is_empty() { CALM } else { section.said() }, "empty": section.empty(),
            "folded": section.folded(), "rows": rows,
        })
    }

    fn loading(answer: &Value) -> Value {
        if !truthy(&answer["loading"]) {
            return Value::Null;
        }
        let watcher = &answer["watcher"];
        let words = if truthy(&watcher["checking"]) {
            "Checking GitHub for the first time…"
        } else if truthy(&watcher["manual"]) {
            "No cards yet · press Check now"
        } else {
            "No cards yet · they come with the first check"
        };
        json!(words)
    }
}

#[cfg(test)]
#[path = "tests/reviewband.rs"]
mod tests;
