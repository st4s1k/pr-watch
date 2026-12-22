use prw_answers::foldopens::{CheckOpens, CheckRan, CheckRerun, CheckTold, FoldStep};
use prw_types::clock;
use serde_json::Value;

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

    pub(crate) fn build(&self, id: &str) -> Option<CheckOpens> {
        let name = id.strip_prefix("check:").unwrap_or(id);
        let failing = list(&self.pr["ci"]["failing"]);
        let check = failing.iter().find(|check| text(&check["name"]) == name)?;
        Some(CheckOpens {
            name: name.to_string(),
            url: text(&check["url"]).to_string(),
            required: truthy(&check["required"]),
            at: said(&check["at"], self.now),
            key: self.key.clone(),
            rerun: self.rerun(check),
            ran: self.ran(check),
            told: self.told(check),
            owner: OwnerLine::of(self.pr.0, self.now).build(id),
            thread: Replies::of_finding(self.pr.0, &self.key, id, self.now).thread(0),
        })
    }

    fn ended_after(check: &Value) -> bool {
        let stamp = |value: &Value| value.as_str().and_then(clock::parse_rfc3339);
        stamp(&check["at"])
            .zip(stamp(&check["rerun"]["at"]))
            .is_some_and(|(ended, asked)| ended > asked)
    }

    fn rerunning(check: &Value) -> bool {
        let rerun = &check["rerun"];
        truthy(rerun) && truthy(&rerun["ok"]) && !Self::ended_after(check)
    }

    fn rerun(&self, check: &Value) -> CheckRerun {
        if truthy(&self.pr["ticketClaim"]) {
            return CheckRerun::default();
        }
        let running = Self::rerunning(check);
        if running && check["rerun"]["by"] == "you" {
            return CheckRerun {
                state: FoldStep::Running,
                started: said(&check["rerun"]["at"], self.now),
            };
        }
        let state = if truthy(&check["canRerun"]) && !running {
            FoldStep::Button
        } else {
            FoldStep::Nothing
        };
        CheckRerun {
            state,
            started: String::new(),
        }
    }

    fn ran(&self, check: &Value) -> Option<CheckRan> {
        let rerun = &check["rerun"];
        if !truthy(rerun) || rerun["by"] == "you" {
            return None;
        }
        if !truthy(&rerun["ok"]) {
            let why = if truthy(&rerun["why"]) {
                text(&rerun["why"])
            } else {
                "GitHub refused"
            };
            return Some(CheckRan {
                tone: "amber".to_string(),
                text: format!("PR Watch could not run it again: {why}"),
            });
        }
        let again = Self::ended_after(check);
        let state = if again { "failed again" } else { "running" };
        Some(CheckRan {
            tone: if again { "red" } else { "" }.to_string(),
            text: format!(
                "PR Watch ran it again at {} · {state}",
                said(&rerun["at"], self.now)
            ),
        })
    }

    fn told(&self, check: &Value) -> Option<CheckTold> {
        let session = &check["session"];
        truthy(session).then(|| CheckTold {
            name: text(&session["name"]).to_string(),
            at: said(&session["at"], self.now),
        })
    }
}
