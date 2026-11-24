use serde_json::{json, Value};

use crate::mineentry::{list, said, text, truthy, Entry};
use crate::mineownerline::OwnerLine;
use crate::minereplies::Replies;

pub(crate) struct CheckBody<'a> {
    pr: Entry<'a>,
    key: String,
    now: i64,
}

impl<'a> CheckBody<'a> {
    pub(crate) fn of(pr: &'a Value, key: &str, now: i64) -> CheckBody<'a> {
        CheckBody {
            pr: Entry(pr),
            key: key.to_string(),
            now,
        }
    }

    /// The body of the row `id` ("check:<name>"); null when the status holds no such failing check.
    pub(crate) fn json(&self, id: &str) -> Value {
        let name = id.strip_prefix("check:").unwrap_or(id);
        let failing = list(&self.pr["ci"]["failing"]);
        let Some(check) = failing.iter().find(|check| text(&check["name"]) == name) else {
            return Value::Null;
        };
        let required = truthy(&check["required"]);
        json!({
            "kind": "check", "name": name, "url": text(&check["url"]), "required": required,
            "at": said(&check["at"], self.now), "key": self.key, "rerun": self.rerun(check),
            "ran": self.ran(check), "told": self.told(check),
            "owner": OwnerLine::of(self.pr.0, self.now).json(id),
            "thread": Replies::of_finding(self.pr.0, &self.key, id, self.now).thread(0),
            "found": self.found(check, name),
        })
    }

    /// The check ended after its re-run was asked (the page compared the two stamps as text).
    fn ended_after(check: &Value) -> bool {
        match (check["at"].as_str(), check["rerun"]["at"].as_str()) {
            (Some(ended), Some(asked)) => !ended.is_empty() && ended > asked,
            _ => false,
        }
    }

    /// A re-run that has not reported: it did not end after the re-run was asked.
    fn rerunning(check: &Value) -> bool {
        let rerun = &check["rerun"];
        truthy(rerun) && truthy(&rerun["ok"]) && !Self::ended_after(check)
    }

    /// The end of the line: Re-run, or your re-run running ("started 01:20").
    fn rerun(&self, check: &Value) -> Value {
        let running = Self::rerunning(check);
        if running && check["rerun"]["by"] == "you" {
            let started = said(&check["rerun"]["at"], self.now);
            return json!({"state": "running", "started": started});
        }
        let state = if truthy(&check["run"]) && !running {
            "button"
        } else {
            ""
        };
        json!({"state": state, "started": ""})
    }

    /// PR Watch's one re-run of a red required check: it could not, ran again or failed again (a re-run of yours is
    /// on the check's line).
    fn ran(&self, check: &Value) -> Value {
        let rerun = &check["rerun"];
        if !truthy(rerun) || rerun["by"] == "you" {
            return Value::Null;
        }
        if !truthy(&rerun["ok"]) {
            let why = match truthy(&rerun["why"]) {
                true => text(&rerun["why"]),
                false => "GitHub refused",
            };
            return json!({"tone": "amber", "text": format!("PR Watch could not run it again: {why}")});
        }
        let again = Self::ended_after(check);
        let state = if again { "failed again" } else { "running" };
        let words = format!(
            "PR Watch ran it again at {} · {state}",
            said(&rerun["at"], self.now)
        );
        json!({"tone": if again { "red" } else { "" }, "text": words})
    }

    /// The check session's call: it looked and told you (its kept screen, view only).
    fn told(&self, check: &Value) -> Value {
        let session = &check["session"];
        if !truthy(session) {
            return Value::Null;
        }
        json!({"name": text(&session["name"]), "at": said(&session["at"], self.now)})
    }

    fn found(&self, check: &Value, name: &str) -> Value {
        let found = &check["found"];
        if !truthy(found) {
            return Value::Null;
        }
        let head = text(&self.pr["head"]);
        let part = format!("found {head} {name}");
        json!({
            "verdict": text(&found["verdict"]), "details": text(&found["details"]), "at": said(&found["at"], self.now),
            "part": part,
        })
    }
}
