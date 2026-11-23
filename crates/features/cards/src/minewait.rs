//! What a wait row of an opened My PRs card opens to, worked out as data: the line of a PR kept after another one of its
//! ticket that closed unmerged, and the mark of someone it waits for (who, what, its link, what it holds, who set it
//! and when), each with its Clear. The template (`mine_body.html`) writes it out, as the page's `waitMark.part` did.
use serde_json::{json, Value};

use crate::mineentry::{said, text, truthy};

/// The wait row of an opened My PRs card.
pub(crate) struct WaitBody;

impl WaitBody {
    /// The wait row of one entry of `myPrs` at `now`; its lines are null when the PR holds neither.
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

    /// A mark's line: yours (its link only) or "who: what" with its link, then what it holds and who set it.
    fn line(mark: &Value, now: i64) -> Value {
        let link = truthy(&mark["link"]).then(|| {
            let name = match truthy(&mark["linkName"]) {
                true => text(&mark["linkName"]),
                false => "link",
            };
            json!({"url": text(&mark["link"]), "name": name})
        });
        json!({
            "yours": truthy(&mark["yours"]), "ticket": text(&mark["ticket"]), "who": text(&mark["who"]), "what": text(&mark["what"]), "link": link,
            "by": format!("{}{}", Self::holds(mark), Self::set_by(mark, now)),
        })
    }

    /// What the mark holds: a PR and the ones on it, or the whole story.
    fn holds(mark: &Value) -> String {
        match truthy(&mark["pr"]) {
            true => format!(
                "{} and the PRs on it",
                text(&mark["pr"]).replacen('#', " #", 1)
            ),
            false => text(&mark["ticket"]).to_string(),
        }
    }

    /// " · set by Lena, 14:41": nothing for a mark kept without who set it, so an older one says less, never an empty gap.
    fn set_by(mark: &Value, now: i64) -> String {
        if !truthy(&mark["by"]) {
            return String::new();
        }
        let at = match truthy(&mark["at"]) {
            true => format!(", {}", said(&mark["at"], now)),
            false => String::new(),
        };
        format!(" · set by {}{at}", text(&mark["by"]))
    }
}
