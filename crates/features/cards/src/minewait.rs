use prw_types::clock;
use serde_json::{json, Value};

use crate::mineentry::{list, said, text, truthy};

const STALE: i64 = 600;

pub(crate) struct WaitBody;

impl WaitBody {
    pub(crate) fn json(pr: &Value, key: &str, now: i64) -> Value {
        let wait = &pr["wait"];
        let after = &wait["after"];
        let closed = truthy(after) && truthy(&after["closed"]);
        let mark = &wait["mark"];
        json!({
            "kind": "wait", "key": key,
            "after": closed.then(|| json!({"pr": text(&after["pr"])})),
            "mark": truthy(mark).then(|| Self::line(mark, now)),
        })
    }

    fn line(mark: &Value, now: i64) -> Value {
        let link = truthy(&mark["link"]).then(|| {
            let name = if truthy(&mark["linkName"]) {
                text(&mark["linkName"])
            } else {
                "link"
            };
            json!({"url": text(&mark["link"]), "name": name})
        });
        json!({
            "yours": truthy(&mark["yours"]), "ticket": text(&mark["ticket"]), "who": text(&mark["who"]), "what": text(&mark["what"]), "link": link,
            "by": format!("{}{}", Self::holds(mark), Self::set_by(mark, now)),
            "conditions": list(&mark["conditions"]).iter().map(|one| Self::condition(one, now)).collect::<Vec<_>>(),
            "met": mark["met"], "of": mark["of"],
        })
    }

    fn condition(one: &Value, now: i64) -> Value {
        let mut shown = one.clone();
        if truthy(&one["by"]) {
            let at = said(&one["at"], now);
            let at = if at.is_empty() { at } else { format!(", {at}") };
            shown["marked"] = json!(format!("marked by {}{at}", text(&one["by"])));
        }
        if one["pr"].is_object() {
            shown["pr"] = Self::seen(&one["pr"], now);
        }
        shown["names"] = list(&one["names"])
            .iter()
            .map(|pr| Self::seen(pr, now))
            .collect();
        shown
    }

    fn seen(row: &Value, now: i64) -> Value {
        let mut shown = row.clone();
        let at = row["readAt"].as_str().and_then(clock::parse);
        if let Some(at) = at.filter(|at| now - at > STALE) {
            shown["seen"] = json!(format!("seen {} ago", clock::span(now - at)));
        }
        shown
    }

    fn holds(mark: &Value) -> String {
        if truthy(&mark["pr"]) {
            format!(
                "{} and the PRs on it",
                text(&mark["pr"]).replacen('#', " #", 1)
            )
        } else {
            text(&mark["ticket"]).to_string()
        }
    }

    fn set_by(mark: &Value, now: i64) -> String {
        if !truthy(&mark["by"]) {
            return String::new();
        }
        let at = if truthy(&mark["at"]) {
            format!(", {}", said(&mark["at"], now))
        } else {
            String::new()
        };
        format!(" · set by {}{at}", text(&mark["by"]))
    }
}

#[cfg(test)]
#[path = "tests/minewait.rs"]
mod tests;
