use serde_json::{json, Value};

use crate::mineentry::{list, said, text, truthy, Entry};
use crate::mineitems::{js_string, MineItems};

const ONE_COMMIT: i64 = 1;

pub(crate) struct BehindBody<'a> {
    pr: Entry<'a>,
    answer: &'a Value,
    now: i64,
}

impl<'a> BehindBody<'a> {
    pub(crate) fn of(pr: &'a Value, answer: &'a Value, now: i64) -> BehindBody<'a> {
        BehindBody {
            pr: Entry(pr),
            answer,
            now,
        }
    }

    fn key(&self) -> String {
        format!(
            "{}#{}",
            text(&self.pr["repo"]),
            js_string(&self.pr["number"])
        )
    }

    fn behind_main(&self) -> bool {
        let behind = &self.pr["behindMain"];
        let conflicts = truthy(&behind["conflicts"]) && truthy(&behind["onMain"]);
        truthy(behind) && (truthy(&behind["main"]) || conflicts) && !truthy(&self.pr["fork"])
    }

    fn able(&self) -> bool {
        let follows = truthy(&self.pr["behindMain"]) && truthy(&self.pr["follows"]);
        self.behind_main() || (follows && !truthy(&self.pr["fork"]))
    }

    fn running(&self) -> bool {
        let key = self.key();
        list(&self.answer["autoRebase"]["running"])
            .iter()
            .any(|one| text(one) == key)
    }

    pub(crate) fn all_behind(cards: &[&Value], answer: &Value) -> Vec<String> {
        cards
            .iter()
            .map(|card| BehindBody::of(card, answer, 0))
            .filter(|body| body.behind_main() && !body.running())
            .map(|body| body.key())
            .collect()
    }

    pub(crate) fn json(&self, kind: &str) -> Value {
        let behind = &self.pr["behindMain"];
        if !truthy(behind) {
            return Value::Null;
        }
        let branch = match text(&behind["branch"]) {
            "" => "main",
            named => named,
        };
        let conflicts = truthy(&behind["conflicts"]);
        let quiet = self.pr.moved();
        let what = if conflicts {
            format!("Conflicts with {branch}")
        } else if quiet {
            "Base moved".to_string()
        } else {
            format!("Behind {branch}")
        };
        let commits = self.pr["commits"].as_i64().unwrap_or(0);
        let more = kind == "behind" && commits > ONE_COMMIT;
        json!({
            "kind": kind, "key": self.key(), "quiet": quiet, "what": what, "stale": self.stale(),
            "tail": self.tail(behind, branch, conflicts), "solve": self.solve(conflicts), "now": self.now_button(),
            "note": self.note(), "suggested": self.suggested(),
            "commits": more.then(|| format!("{commits} commits: fold them into one")),
        })
    }

    fn stale(&self) -> Value {
        let stale = &self.pr["staleMain"];
        if stale["state"] != "red" {
            return Value::Null;
        }
        let title = match truthy(&stale["text"]) {
            true => text(&stale["text"]),
            false => "Stale main: update this branch",
        };
        json!({"url": text(&self.pr["url"]), "title": title})
    }

    fn tail(&self, behind: &Value, branch: &str, conflicts: bool) -> String {
        if conflicts {
            let files: Vec<&str> = MineItems::of(self.pr.0)
                .conflict_files()
                .iter()
                .map(text)
                .collect();
            return match files.is_empty() {
                true => ".".to_string(),
                false => format!(" in {}.", files.join(", ")),
            };
        }
        let at = match truthy(&behind["main"]) {
            true => format!(" ({})", text(&behind["main"])),
            false => String::new(),
        };
        format!("{at}: {}.", lacking(behind, branch))
    }

    fn solve(&self, conflicts: bool) -> Value {
        if !conflicts {
            return Value::Null;
        }
        let solve = &self.pr["solve"];
        match truthy(solve) {
            true => {
                json!({"state": "on", "who": text(&solve["who"]), "at": said(&solve["at"], self.now)})
            }
            false => json!({"state": "button", "who": "", "at": ""}),
        }
    }

    fn now_button(&self) -> Value {
        if !self.able() {
            return Value::Null;
        }
        if self.running() {
            return json!({"state": "running", "disabled": false, "title": ""});
        }
        let busy = self.pr["background"]["phase"] == "reviewing";
        let title = if busy {
            "Its private review runs now: rebase it once that is done".to_string()
        } else {
            let first = match self.behind_main() {
                true => "Rebase the branch on main".to_string(),
                false => format!(
                    "Move its own commits onto #{}'s rebased head",
                    js_string(&self.pr["follows"])
                ),
            };
            format!("{first} and push it, now (asks first): CI reruns, approvals may drop")
        };
        json!({"state": "button", "disabled": busy, "title": title})
    }

    fn note(&self) -> Value {
        let rebase = &self.pr["rebase"];
        if rebase["state"] == "skipped" {
            let words = text(&rebase["text"]);
            let part = format!("rebase {}", text(&self.pr["head"]));
            return json!({
                "kind": "skipped", "text": words.strip_prefix("not rebased: ").unwrap_or(words),
                "at": said(&rebase["at"], self.now), "detail": text(&rebase["detail"]), "part": part,
            });
        }
        if !self.auto_on() {
            return Value::Null;
        }
        json!({"kind": "auto", "text": format!("Auto-rebase is on: rebased {}.", self.comes())})
    }

    fn lifts(&self) -> bool {
        let state = text(&self.pr["state"]);
        let fixing = list(&self.pr["live"])
            .iter()
            .any(|live| truthy(&live["fix"]));
        state == "behind_main" || (state == "fixing" && !fixing)
    }

    fn auto_on(&self) -> bool {
        truthy(&self.answer["autoRebase"]["on"]) && self.able() && !self.running() && self.lifts()
    }

    fn comes(&self) -> String {
        let watcher = &self.answer["watcher"];
        let hours = &self.answer["autoReview"]["hours"];
        if truthy(&watcher["off"]) {
            "once you power on".to_string()
        } else if hours["active"] == false {
            match truthy(&hours["from"]) {
                true => format!("when the working hours start ({})", text(&hours["from"])),
                false => "when the working hours start".to_string(),
            }
        } else if watcher["interval"].as_f64() == Some(0.0) {
            "at the next Check now".to_string()
        } else {
            "at the next check".to_string()
        }
    }

    fn suggested(&self) -> Value {
        let conflict = &self.pr["conflict"];
        match truthy(&conflict["suggestions"]) {
            true => {
                json!({"at": said(&conflict["suggestedAt"], self.now), "text": text(&conflict["suggestions"])})
            }
            false => Value::Null,
        }
    }
}

fn lacking(behind: &Value, branch: &str) -> String {
    let of = match truthy(&behind["pr"]) {
        true => format!("{branch} (#{})", js_string(&behind["pr"])),
        false => branch.to_string(),
    };
    match behind["behind"].as_i64().filter(|count| *count > 0) {
        Some(1) => format!("1 commit of {of} is not in this branch"),
        Some(many) => format!("{many} commits of {of} are not in this branch"),
        None => format!("{of} has commits that are not in this branch"),
    }
}

#[cfg(test)]
#[path = "tests/minebehind.rs"]
mod tests;
