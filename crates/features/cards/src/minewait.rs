use serde_json::{json, Value};

use crate::mineentry::{said, text, truthy};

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

    fn holds(mark: &Value) -> String {
        match truthy(&mark["pr"]) {
            true => format!(
                "{} and the PRs on it",
                text(&mark["pr"]).replacen('#', " #", 1)
            ),
            false => text(&mark["ticket"]).to_string(),
        }
    }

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
