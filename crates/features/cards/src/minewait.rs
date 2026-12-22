use prw_answers::foldopens::{
    HoldCheck, HoldCondition, HoldPr, WaitAfter, WaitLink, WaitMark, WaitOpens,
};
use prw_types::clock;
use serde_json::Value;

use crate::mineentry::{list, said, text, truthy};

const STALE: i64 = 600;

pub(crate) struct WaitBody;

impl WaitBody {
    pub(crate) fn build(pr: &Value, key: &str, now: i64) -> WaitOpens {
        let wait = &pr["wait"];
        let after = &wait["after"];
        let closed = truthy(after) && truthy(&after["closed"]);
        let mark = &wait["mark"];
        WaitOpens {
            key: key.to_string(),
            after: closed.then(|| WaitAfter {
                pr: text(&after["pr"]).to_string(),
            }),
            mark: truthy(mark).then(|| Self::line(mark, now)),
        }
    }

    fn line(mark: &Value, now: i64) -> WaitMark {
        let link = truthy(&mark["link"]).then(|| {
            let name = if truthy(&mark["linkName"]) {
                text(&mark["linkName"])
            } else {
                "link"
            };
            WaitLink {
                url: text(&mark["link"]).to_string(),
                name: name.to_string(),
            }
        });
        WaitMark {
            yours: truthy(&mark["yours"]),
            ticket: text(&mark["ticket"]).to_string(),
            who: text(&mark["who"]).to_string(),
            what: text(&mark["what"]).to_string(),
            link,
            by: format!("{}{}", Self::holds(mark), Self::set_by(mark, now)),
            conditions: list(&mark["conditions"])
                .iter()
                .map(|one| Self::condition(one, now))
                .collect(),
        }
    }

    fn condition(one: &Value, now: i64) -> HoldCondition {
        let marked = if truthy(&one["by"]) {
            let at = said(&one["at"], now);
            let at = if at.is_empty() { at } else { format!(", {at}") };
            Some(format!("marked by {}{at}", text(&one["by"])))
        } else {
            one["marked"].as_str().map(str::to_string)
        };
        let check = one["check"].is_object().then(|| HoldCheck {
            kind: one["check"]["kind"].as_str().map(str::to_string),
            text: text(&one["check"]["text"]).to_string(),
        });
        HoldCondition {
            status: text(&one["status"]).to_string(),
            text: text(&one["text"]).to_string(),
            check,
            pr: one["pr"].is_object().then(|| Self::seen(&one["pr"], now)),
            gone: truthy(&one["gone"]),
            names: list(&one["names"])
                .iter()
                .map(|pr| Self::seen(pr, now))
                .collect(),
            marked,
        }
    }

    fn seen(row: &Value, now: i64) -> HoldPr {
        let at = row["readAt"].as_str().and_then(clock::parse);
        let seen = match at.filter(|at| now - at > STALE) {
            Some(at) => format!("seen {} ago", clock::span(now - at)),
            None => text(&row["seen"]).to_string(),
        };
        HoldPr {
            key: text(&row["key"]).to_string(),
            state: text(&row["state"]).to_string(),
            seen,
            url: text(&row["url"]).to_string(),
            mine: truthy(&row["mine"]),
        }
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
