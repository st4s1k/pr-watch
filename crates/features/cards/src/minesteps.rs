//! Where an opened My PRs card stands: Review, Fix, Push and Merge, each with one state and one fact. Worked out here
//! from the card's entry in `myPrs` and only read: by the band's opened cards (`minerow`, `mine_steps.html`) and by the
//! page (`mineSteps` of the status: the state map, the tour's sample). A step is the first row that holds in its
//! table; the steps after one that is not done wait.
use serde_json::{json, Value};

use crate::mineentry::{list, said, short, span, text, truthy, Entry};

const STUCK: [&str; 2] = ["stuck", "review stuck"];
const CHECK: &str = "check:";
/// How a told session's last message failed to come to it.
const UNTOLD: [&str; 3] = ["failed", "not delivered", "not reached"];

/// A step's state: the colour of its dot and its one word.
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

    /// The state in one word: a screen reader's, a phone's fact.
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

/// One step. Every text is plain: the page escapes it.
pub(crate) struct Step {
    name: &'static str,
    state: State,
    fact: String,
    /// The end of the fact that ticks ("3 min"), kept after `since`.
    clock: String,
    since: String,
    /// The session the fact names, as `(id, name)`: it ends the fact.
    link: Option<(String, String)>,
    /// An outside link the fact opens.
    url: String,
    hint: String,
    /// How many items PR Watch's push of this head fixed.
    push: usize,
    /// What Merge waits for is a person's move.
    person: bool,
    /// "active": its session works; "waiting": a person's move; else "".
    life: &'static str,
    /// What its session does now, with its clock.
    doing: String,
    doing_since: String,
    doing_clock: String,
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
        }
    }

    /// The fact up to where its clock or its session's link takes over.
    fn lead(&self) -> &str {
        let tail = match &self.link {
            Some((_, name)) => self.fact.rfind(name.as_str()),
            None if !self.clock.is_empty() => self.fact.len().checked_sub(self.clock.len()),
            None => None,
        };
        tail.map_or(self.fact.as_str(), |at| &self.fact[..at])
    }

    /// The step's sentence for a screen reader.
    fn label(&self) -> String {
        let said = [self.state.word(), self.fact.as_str()];
        let said: Vec<&str> = said.into_iter().filter(|part| !part.is_empty()).collect();
        let mut label = format!("{}: {}", self.name, said.join(", "));
        if self.push > 0 {
            label.push_str(&format!(" · fixed {}", self.push));
        }
        if !self.doing.is_empty() {
            label.push_str(&format!(", {}", self.doing));
            if !self.doing_clock.is_empty() {
                label.push_str(&format!(" · {}", self.doing_clock));
            }
        }
        label
    }

    /// The step as the page and the template read it: every key is there.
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
            "doingClock": self.doing_clock, "doingSince": self.doing_since, "label": self.label(),
        })
    }
}

/// One open point of the ready check, as Merge says it.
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
    /// The steps of one entry of `myPrs` at `now`, as the page reads them.
    pub fn json(pr: &'a Value, now: i64) -> Value {
        Value::Array(Self::of(pr, now).iter().map(Step::json).collect())
    }

    /// Review, Fix, Push and Merge: each after the one before it is done waits for it.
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

    /// The owners of the open items, the checks left out.
    fn owners(&self) -> Vec<&Value> {
        let owners = self.pr["thread"]["owners"].as_object();
        let items = owners.into_iter().flatten();
        let items = items.filter(|(id, _)| !id.starts_with(CHECK));
        items.map(|(_, owner)| owner).collect()
    }

    /// The PR's live line of its session: the fix session's for Fix, the review's for the rest.
    fn line(&self, step: &Step) -> Option<&Value> {
        let fix = step.name == "Fix";
        let lines = list(&self.pr["live"]);
        lines.iter().find(|line| truthy(&line["fix"]) == fix)
    }

    /// Where the private review stands.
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

    /// A done review's fact: when it ran and how many it found, no stray " · ".
    fn found(&self) -> String {
        let review = &self.pr["review"];
        let found = list(&review["findings"]).len();
        let count = match found {
            0 => "nothing found".to_string(),
            found => format!("{found} found"),
        };
        let when = self.when(&review["reviewedAt"]);
        [when, count]
            .into_iter()
            .filter(|part| !part.is_empty())
            .collect::<Vec<_>>()
            .join(" · ")
    }

    /// The PR is in Check failing: Fix is the check session's, whether or not a review ran.
    fn checks_failing(&self) -> bool {
        text(&self.pr["state"]) == "check_failing"
    }

    /// The review's findings and the teammates' comments: who has the open ones.
    fn fix(&self) -> Step {
        let pr = &self.pr;
        if self.checks_failing() {
            return match self.line(&Step::new("Fix", State::Run, "")) {
                Some(_) => Step::new("Fix", State::Run, format!("fixing {}", self.failing())),
                None => Step::new("Fix", State::Wait, "no session at work".to_string()),
            };
        }
        let all = list(&pr["review"]["findings"]);
        let left = all.iter().filter(|found| !truthy(&found["mark"])).count();
        let comments = list(&pr["fromReviewers"]["threads"]).len();
        let team = pr.open_comments().len();
        let settled = (all.len() - left) + (comments - team);
        if left == 0 && team == 0 {
            let fact = match all.is_empty() && comments == 0 {
                true => "nothing to fix".to_string(),
                false => format!("{settled} settled"),
            };
            return Step::new("Fix", State::Done, fact);
        }
        let owners = self.owners();
        let step = self.holder(&owners);
        let on_it = kind(&owners, "idle").or_else(|| kind(&owners, "on it"));
        Step {
            fact: format!("{settled} of {} · {}", all.len() + comments, step.fact),
            since: on_it.map_or("", |owner| text(&owner["since"])).to_string(),
            ..step
        }
    }

    /// The names of the required checks that fail, joined.
    fn failing(&self) -> String {
        let required = list(&self.pr["ci"]["failing"])
            .iter()
            .filter(|check| truthy(&check["required"]));
        let names: Vec<&str> = required.map(|check| text(&check["name"])).collect();
        match names.is_empty() {
            true => "the check".to_string(),
            false => names.join(", "),
        }
    }

    /// Who has the open items, as the sentence says it: the first row that holds.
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
        if text(&pr["state"]) == "your_call" || !list(&pr["calls"]).is_empty() {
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
            return match name.is_empty() {
                true => fix(State::Run, "Auto-fix".to_string()),
                false => {
                    let short = short(name, text(&pr["repo"]));
                    Step {
                        link: Some((text(&tell["session"]).to_string(), short.clone())),
                        ..fix(State::Run, format!("with {short}"))
                    }
                }
            };
        }
        fix(State::You, "yours".to_string())
    }

    /// The session told is on the open items, or Auto-fix starts one: its tone is blue.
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

    /// The fixes made here and not pushed yet.
    fn push(&self) -> Step {
        let pr = &self.pr;
        let unpushed = &pr["unpushed"];
        if truthy(unpushed) {
            let ends = match truthy(&unpushed["ends"]) {
                true => format!(", ≈ {}", self.when(&unpushed["ends"])),
                false => String::new(),
            };
            let sha: String = text(&unpushed["sha"]).chars().take(7).collect();
            let fact = format!("rebased {sha} · push waits for the build{ends}");
            return Step::new("Push", State::Run, fact);
        }
        if !pr.fixed_locally() {
            let head: String = text(&pr["head"]).chars().take(7).collect();
            let fact = match head.is_empty() {
                true => "nothing to push".to_string(),
                false => format!("pushed {head}"),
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
            // an open conflict with nothing staged: the push waits for the fix that solves it
            let state = if pr.conflict_waits() {
                State::Wait
            } else {
                State::Run
            };
            return Step::new("Push", state, "Auto-push");
        }
        Step::new("Push", State::You, "yours to push")
    }

    /// How many items PR Watch's push of this head fixed, 0 when its push was another head's.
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

    /// What Merge waits for: its first open point, else what is missing in order, else its own line's word.
    /// `now_due`: every step before it is done.
    fn merge(&self, now_due: bool) -> Step {
        let pr = &self.pr;
        if !now_due {
            return Step::new("Merge", State::Wait, "after the push");
        }
        // Merge's own row (a refused merge) is the Merge step's word below, not a point that holds it.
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

    /// The card's open points, in the ready check's order: the first is Merge's label.
    fn points(&self) -> Vec<Point> {
        let ready = &self.pr["ready"];
        let items = match truthy(ready) {
            true => list(&ready["line"]["items"]),
            false => &[],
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

    /// What Merge waits for, in order: `(words, yours, a person's move)`.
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

    /// "active" while its session works (its dot breathes, a line says what it does), "waiting" on a person's move.
    fn alive(&self, step: Step) -> Step {
        let line = self.line(&step);
        let busy = line.is_some_and(|line| truthy(&line["busy"]));
        if step.state == State::Run && busy {
            let line = line.unwrap_or(&Value::Null);
            let (doing, since) = match truthy(&line["now"]) {
                true => (text(&line["now"]), text(&line["nowSince"])),
                false => (text(&line["doing"]), ""),
            };
            let clock = match since.is_empty() {
                true => String::new(),
                false => span(since, self.now),
            };
            return Step {
                life: "active",
                doing: doing.to_string(),
                doing_since: since.to_string(),
                doing_clock: clock,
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

/// The first owner of a kind.
fn kind<'v>(owners: &[&'v Value], wanted: &str) -> Option<&'v Value> {
    owners
        .iter()
        .find(|owner| text(&owner["kind"]) == wanted)
        .copied()
}
