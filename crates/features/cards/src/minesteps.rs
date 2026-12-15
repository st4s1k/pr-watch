use serde_json::{json, Value};
use std::fmt::Write as _;

use crate::mineentry::{already_there, list, said, short, span, text, truthy, Entry};
use crate::tag::Tag;

const STUCK: [&str; 2] = ["stuck", "review stuck"];
const CHECK: &str = "check:";
const UNTOLD: [&str; 3] = ["failed", "not delivered", "not reached"];

#[derive(Clone, Copy, PartialEq, Eq)]
enum State {
    Done,
    Stuck,
    Run,
    You,
    Waits,
    Wait,
}

impl State {
    fn name(self) -> &'static str {
        match self {
            State::Done => "done",
            State::Stuck => "stuck",
            State::Run => "run",
            State::You => "you",
            State::Waits => "waits",
            State::Wait => "wait",
        }
    }

    fn word(self) -> &'static str {
        match self {
            State::Done => "done",
            State::Stuck => "stuck",
            State::Run => "running",
            State::You => "yours",
            State::Waits => "waits",
            State::Wait => "ahead",
        }
    }
}

pub(crate) struct Step {
    name: &'static str,
    state: State,
    fact: String,
    clock: String,
    since: String,
    link: Option<(String, String)>,
    url: String,
    hint: String,
    push: usize,
    person: bool,
    life: &'static str,
    doing: String,
    doing_since: String,
    doing_clock: String,
    said: String,
    session: String,
    session_name: String,
}

impl Step {
    fn new(name: &'static str, state: State, fact: impl Into<String>) -> Step {
        Step {
            name,
            state,
            fact: fact.into(),
            clock: String::new(),
            since: String::new(),
            link: None,
            url: String::new(),
            hint: String::new(),
            push: 0,
            person: false,
            life: "",
            doing: String::new(),
            doing_since: String::new(),
            doing_clock: String::new(),
            said: String::new(),
            session: String::new(),
            session_name: String::new(),
        }
    }

    fn lead(&self) -> &str {
        let tail = match &self.link {
            Some((_, name)) => self.fact.rfind(name.as_str()),
            None if !self.clock.is_empty() => self.fact.len().checked_sub(self.clock.len()),
            None => None,
        };
        tail.map_or(self.fact.as_str(), |at| &self.fact[..at])
    }

    fn label(&self) -> String {
        let said = [self.state.word(), self.fact.as_str()];
        let said: Vec<&str> = said.into_iter().filter(|part| !part.is_empty()).collect();
        let mut label = format!("{}: {}", self.name, said.join(", "));
        if self.push > 0 {
            let _ = write!(label, " · fixed {}", self.push);
        }
        if !self.doing.is_empty() {
            let _ = write!(label, ", {}", self.doing);
            if !self.doing_clock.is_empty() {
                let _ = write!(label, " · {}", self.doing_clock);
            }
        }
        label
    }

    fn json(&self) -> Value {
        let link = self
            .link
            .as_ref()
            .map(|(id, name)| json!({"id": id, "name": name}));
        json!({
            "name": self.name, "state": self.state.name(), "word": self.state.word(), "fact": self.fact,
            "lead": self.lead(), "clock": self.clock, "since": self.since, "link": link, "hint": self.hint,
            "url": self.url,
            "push": self.push, "person": self.person, "life": self.life, "doing": self.doing,
            "doingClock": self.doing_clock, "doingSince": self.doing_since, "said": self.said,
            "session": self.session, "sessionName": self.session_name, "label": self.label(),
        })
    }
}

struct Point {
    kind: String,
    yours: bool,
    short: String,
}

pub struct MineSteps<'a> {
    pr: Entry<'a>,
    now: i64,
}

impl<'a> MineSteps<'a> {
    pub fn json(pr: &'a Value, now: i64) -> Value {
        Value::Array(Self::of(pr, now).iter().map(Step::json).collect())
    }

    fn of(pr: &'a Value, now: i64) -> Vec<Step> {
        let steps = MineSteps { pr: Entry(pr), now };
        let review = steps.review();
        let fix = match review.state {
            State::Done => steps.fix(),
            _ if steps.checks_failing() => steps.fix(),
            State::Stuck | State::Run | State::You | State::Waits | State::Wait => {
                Step::new("Fix", State::Wait, "after the review")
            }
        };
        let push = match fix.state {
            State::Done => steps.push(),
            State::Stuck | State::Run | State::You | State::Waits | State::Wait => {
                Step::new("Push", State::Wait, "after the fixes")
            }
        };
        let merge = steps.merge(push.state == State::Done);
        [review, fix, push, merge]
            .into_iter()
            .map(|step| steps.alive(step))
            .collect()
    }

    fn when(&self, stamp: &Value) -> String {
        said(stamp, self.now)
    }

    fn tell(&self) -> &Value {
        &self.pr["thread"]["tell"]
    }

    fn owners(&self) -> Vec<&Value> {
        let owners = self.pr["thread"]["owners"].as_object();
        let items = owners.into_iter().flatten();
        let items = items.filter(|(id, _)| !id.starts_with(CHECK));
        items.map(|(_, owner)| owner).collect()
    }

    fn line(&self, step: &Step) -> Option<&Value> {
        let fix = step.name == "Fix";
        let lines = list(&self.pr["live"]);
        lines.iter().find(|line| truthy(&line["fix"]) == fix)
    }

    fn review(&self) -> Step {
        let pr = &self.pr;
        let background = &pr["background"];
        let running = background["phase"] == "reviewing";
        let held = truthy(&background["paused"]) || truthy(&background["pausing"]);
        let (state, fact) = if running && held {
            (State::Wait, "paused".to_string())
        } else if running && truthy(&background["asking"]) {
            (State::Run, "may ask you".to_string())
        } else if running {
            let since = self.when(&background["startedAt"]);
            (State::Run, format!("since {since}"))
        } else if pr.current() {
            (State::Done, self.found())
        } else if truthy(&pr["queued"]) {
            (State::Wait, "queued".to_string())
        } else if truthy(&pr["review"]) {
            (State::Wait, "new push".to_string())
        } else if truthy(&pr["startsByItself"]) {
            (State::Wait, "starts by itself".to_string())
        } else {
            (State::Wait, "not yet".to_string())
        };
        Step::new("Review", state, fact)
    }

    fn found(&self) -> String {
        let review = &self.pr["review"];
        let count = match self.pr.found_findings().len() {
            0 => Tag::clean(!list(&review["findings"]).is_empty())
                .words()
                .to_lowercase(),
            found => format!("{found} found"),
        };
        let when = self.when(&review["reviewedAt"]);
        [when, count]
            .into_iter()
            .filter(|part| !part.is_empty())
            .collect::<Vec<_>>()
            .join(" · ")
    }

    fn checks_failing(&self) -> bool {
        text(&self.pr["state"]) == "check_failing"
    }

    fn fix(&self) -> Step {
        let pr = &self.pr;
        if self.checks_failing() {
            return match self.line(&Step::new("Fix", State::Run, "")) {
                Some(_) => Step::new("Fix", State::Run, format!("fixing {}", self.failing())),
                None => Step::new("Fix", State::Wait, "no session at work".to_string()),
            };
        }
        let all = list(&pr["review"]["findings"])
            .iter()
            .filter(|found| !already_there(found))
            .count();
        let left = pr.open_findings().len();
        let comments = list(&pr["fromReviewers"]["threads"]).len();
        let team = pr.open_comments().len();
        let settled = (all - left) + (comments - team);
        if left == 0 && team == 0 {
            let fact = if all == 0 && comments == 0 {
                "nothing to fix".to_string()
            } else {
                format!("{settled} settled")
            };
            return Step::new("Fix", State::Done, fact);
        }
        let owners = self.owners();
        let step = self.holder(&owners);
        let on_it = kind(&owners, "idle").or_else(|| kind(&owners, "on it"));
        Step {
            fact: format!("{settled} of {} · {}", all + comments, step.fact),
            since: on_it.map_or("", |owner| text(&owner["since"])).to_string(),
            ..step
        }
    }

    fn failing(&self) -> String {
        let required = list(&self.pr["ci"]["failing"])
            .iter()
            .filter(|check| truthy(&check["required"]));
        let names: Vec<&str> = required.map(|check| text(&check["name"])).collect();
        if names.is_empty() {
            "the check".to_string()
        } else {
            names.join(", ")
        }
    }

    fn holder(&self, owners: &[&Value]) -> Step {
        let pr = &self.pr;
        let tell = self.tell();
        let name = text(&tell["name"]);
        let fix = |state, fact: String| Step::new("Fix", state, fact);
        if owners
            .iter()
            .any(|owner| STUCK.contains(&text(&owner["kind"])))
        {
            return fix(State::Stuck, "stuck".to_string());
        }
        if text(&pr["state"]) == "your_call" {
            return fix(State::You, "your call".to_string());
        }
        if let Some(owner) = kind(owners, "idle") {
            let clock = span(text(&owner["since"]), self.now);
            return Step {
                clock: clock.clone(),
                ..fix(State::Waits, format!("idle {clock}"))
            };
        }
        if let Some(owner) = kind(owners, "on it") {
            let clock = span(text(&owner["since"]), self.now);
            return Step {
                clock: clock.clone(),
                ..fix(State::Run, format!("on it {clock}"))
            };
        }
        if let Some(owner) = kind(owners, "sent") {
            return fix(State::Run, format!("told {}", self.when(&owner["at"])));
        }
        if let Some(owner) = kind(owners, "holds") {
            let hint = format!("{name} waits; it starts when your session lets go");
            return Step {
                hint: if name.is_empty() { String::new() } else { hint },
                ..fix(State::Run, format!("with {}", text(&owner["who"])))
            };
        }
        if self.session_runs() {
            return if name.is_empty() {
                fix(State::Run, "Auto-fix".to_string())
            } else {
                let short = short(name, text(&pr["repo"]));
                Step {
                    link: Some((text(&tell["session"]).to_string(), short.clone())),
                    ..fix(State::Run, format!("with {short}"))
                }
            };
        }
        if let Some(line) = self.line(&Step::new("Fix", State::Run, "")) {
            let short = short(text(&line["who"]), text(&pr["repo"]));
            return fix(State::Run, format!("with {short}"));
        }
        if !list(&pr["calls"]).is_empty() {
            return fix(State::You, "your call".to_string());
        }
        if truthy(&pr["autoFix"]["on"]) {
            return fix(State::Wait, "PR Watch starts a session".to_string());
        }
        fix(State::You, "yours".to_string())
    }

    fn session_runs(&self) -> bool {
        let tell = self.tell();
        let status = text(&tell["told"]["status"]);
        let untold = truthy(&tell["told"]) && UNTOLD.iter().any(|word| status.contains(word));
        match text(&tell["state"]) {
            "no messaging" | "starting" => true,
            "telling" | "started" => !untold,
            _ => false,
        }
    }

    fn push(&self) -> Step {
        let pr = &self.pr;
        let unpushed = &pr["unpushed"];
        if truthy(unpushed) {
            let ends = if truthy(&unpushed["ends"]) {
                format!(", ≈ {}", self.when(&unpushed["ends"]))
            } else {
                String::new()
            };
            let sha: String = text(&unpushed["sha"]).chars().take(7).collect();
            let fact = format!("rebased {sha} · push waits for the build{ends}");
            return Step::new("Push", State::Run, fact);
        }
        if !pr.fixed_locally() {
            let head: String = text(&pr["head"]).chars().take(7).collect();
            let fact = if head.is_empty() {
                "nothing to push".to_string()
            } else {
                format!("pushed {head}")
            };
            return Step {
                push: self.pushed(),
                ..Step::new("Push", State::Done, fact)
            };
        }
        let line = &pr["fixPush"]["line"];
        if truthy(&line["needs"]) {
            return Step::new("Push", State::You, "held");
        }
        if truthy(&pr["autoFix"]["on"]) && truthy(&pr["fixPush"]["on"]) {
            let state = if pr.conflict_waits() {
                State::Wait
            } else {
                State::Run
            };
            return Step::new("Push", state, "Auto-push");
        }
        Step::new("Push", State::You, "yours to push")
    }

    fn pushed(&self) -> usize {
        let line = &self.pr["fixPush"]["line"];
        let count = list(&line["ids"]).len() + list(&line["others"]).len();
        let ours = truthy(&line["sha"]) && line["sha"] == self.pr["head"];
        if ours {
            count
        } else {
            0
        }
    }

    fn merge(&self, now_due: bool) -> Step {
        let pr = &self.pr;
        if !now_due {
            return Step::new("Merge", State::Wait, "after the push");
        }
        let points: Vec<Point> = self
            .points()
            .into_iter()
            .filter(|point| point.kind != "merge")
            .collect();
        if let Some(first) = points.first() {
            let state = if points.iter().any(|point| point.yours) {
                State::You
            } else if points
                .iter()
                .all(|point| matches!(point.kind.as_str(), "approval" | "running"))
            {
                State::Wait
            } else if first.kind == "reviewing" {
                State::Run
            } else {
                State::Waits
            };
            return Step::new("Merge", state, first.short.clone());
        }
        let waits = self.waits();
        let fact = waits
            .iter()
            .map(|wait| wait.0)
            .collect::<Vec<_>>()
            .join(", ");
        if !waits.is_empty() {
            let state = if waits.iter().any(|wait| wait.1) {
                State::You
            } else {
                State::Waits
            };
            return Step {
                person: waits.iter().all(|wait| wait.2),
                ..Step::new("Merge", state, fact)
            };
        }
        let merge = &pr["merge"];
        if !truthy(merge) {
            return Step::new("Merge", State::You, "yours to merge");
        }
        match text(&merge["kind"]) {
            "merge-you" => Step {
                url: text(&merge["url"]).to_string(),
                ..Step::new("Merge", State::You, "Merge on GitHub ↗")
            },
            "ready" => Step::new("Merge", State::Run, "merges next"),
            "held" => Step::new("Merge", State::You, "held"),
            "refused" => {
                let state = if truthy(&merge["yours"]) {
                    State::You
                } else {
                    State::Waits
                };
                Step::new("Merge", state, "refused")
            }
            "blocked" => Step::new("Merge", State::You, "blocked"),
            "base" => Step::new("Merge", State::You, "another base"),
            "merged" => Step::new("Merge", State::Done, "merged"),
            _ => {
                let waiting = text(&merge["text"]);
                let said = waiting
                    .strip_prefix("waits: ")
                    .or_else(|| waiting.strip_prefix("waits for "))
                    .unwrap_or(waiting);
                Step::new("Merge", State::Waits, said)
            }
        }
    }

    fn points(&self) -> Vec<Point> {
        let ready = &self.pr["ready"];
        let items = if truthy(ready) {
            list(&ready["line"]["items"])
        } else {
            &[]
        };
        let point = |item: &Value| {
            let (owner, say) = (text(&item["owner"]), text(&item["say"]));
            let bare = say.strip_suffix(&format!(" · {owner}")).unwrap_or(say);
            let short = match text(&item["kind"]) {
                "base" => format!("after {owner}"),
                "fixed" => say.split(" · ").next().unwrap_or_default().to_string(),
                _ => bare.to_string(),
            };
            Point {
                kind: text(&item["kind"]).to_string(),
                yours: owner == "you",
                short,
            }
        };
        items.iter().map(point).collect()
    }

    fn waits(&self) -> Vec<(&'static str, bool, bool)> {
        let pr = &self.pr;
        let ci = text(&pr["ci"]["state"]);
        let decision = text(&pr["reviewDecision"]);
        let table = [
            (
                truthy(&pr["behindMain"]["conflicts"]),
                "the conflict",
                true,
                false,
            ),
            (ci == "red", "the check", true, false),
            (ci == "running", "checks", false, false),
            (truthy(&pr["draft"]), "a draft", true, false),
            (
                decision == "CHANGES_REQUESTED",
                "changes asked",
                false,
                true,
            ),
            (
                !["APPROVED", "CHANGES_REQUESTED"].contains(&decision),
                "an approval",
                false,
                true,
            ),
        ];
        let holds = |row: &&(bool, &'static str, bool, bool)| row.0;
        let rows = table.iter().filter(holds);
        rows.map(|row| (row.1, row.2, row.3)).collect()
    }

    fn alive(&self, step: Step) -> Step {
        let line = self.line(&step);
        let busy = line.is_some_and(|line| truthy(&line["busy"]));
        if step.state == State::Run && busy {
            let line = line.unwrap_or(&Value::Null);
            let (doing, since) = if truthy(&line["now"]) {
                (text(&line["now"]), text(&line["nowSince"]))
            } else {
                (text(&line["doing"]), "")
            };
            let clock = if since.is_empty() {
                String::new()
            } else {
                span(since, self.now)
            };
            return Step {
                life: "active",
                doing: doing.to_string(),
                doing_since: since.to_string(),
                doing_clock: clock,
                said: text(&line["said"]).to_string(),
                session: text(&line["who"]).to_string(),
                session_name: text(&line["name"]).to_string(),
                ..step
            };
        }
        let waiting = step.name == "Merge" && step.state == State::Waits && step.person;
        Step {
            life: if waiting { "waiting" } else { "" },
            ..step
        }
    }
}

fn kind<'v>(owners: &[&'v Value], wanted: &str) -> Option<&'v Value> {
    owners
        .iter()
        .find(|owner| text(&owner["kind"]) == wanted)
        .copied()
}

#[cfg(test)]
#[path = "tests/minesteps.rs"]
mod tests;
