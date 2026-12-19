use prw_types::clock;
use prw_types::whole::Whole;
use serde_json::{json, Value};

use crate::did::Did;
use crate::mineentry::{list, said, text, truthy};
use crate::minequeue::hours_start;
use crate::reviewgo::ReviewGo;
use crate::reviewrun::ReviewRun;

const SHOWN: usize = 3;
const MODEL_TIP: &str = "The model it runs with: Settings → Reviews, Model per kind of session";
const NOTHING: &str = "Open terminal starts a closed review session again only while the CLI still has it and its folder can be made again";
pub(crate) const COMMENTS_WHY: &str = ": the review holds the merge while it runs (its lock), then leaves only comments: never an approval or a change request";

struct Outcome {
    tone: &'static str,
    words: String,
}

impl Outcome {
    fn found(open: u64) -> Outcome {
        match open {
            0 => Outcome {
                tone: "green",
                words: "Nothing found".to_string(),
            },
            1 => Outcome {
                tone: "amber",
                words: "1 finding".to_string(),
            },
            many => Outcome {
                tone: "amber",
                words: format!("{many} findings"),
            },
        }
    }
}

struct Stage {
    at: &'static str,
    verdict: &'static str,
    tone: &'static str,
    live: bool,
    done: bool,
}

impl Stage {
    fn active(at: &'static str, verdict: &'static str, tone: &'static str) -> Value {
        Self {
            at,
            verdict,
            tone,
            live: false,
            done: false,
        }
        .json()
    }

    fn live() -> Value {
        Self {
            at: "review",
            verdict: "Approved",
            tone: "blue",
            live: true,
            done: false,
        }
        .json()
    }

    fn done() -> Value {
        Self {
            at: "verdict",
            verdict: "Approved",
            tone: "green",
            live: false,
            done: true,
        }
        .json()
    }

    fn json(self) -> Value {
        json!({
            "at": self.at,
            "verdict": self.verdict,
            "tone": self.tone,
            "live": self.live,
            "done": self.done,
        })
    }
}

fn item(words: impl Into<String>, tone: &str, tip: impl Into<String>) -> Value {
    json!({"words": words.into(), "tone": tone, "tip": tip.into()})
}

fn pill(words: &str, tone: &str, url: &Value, tip: &str) -> Value {
    json!({"words": words, "tone": tone, "url": url, "tip": tip, "busy": false, "folded": false})
}

#[derive(Clone, Copy)]
pub(crate) struct Runs {
    pub(crate) live: bool,
    pub(crate) shown: bool,
}

pub(crate) struct ReviewCard<'a> {
    pr: &'a Value,
    answer: &'a Value,
    band: &'a str,
    runs: Runs,
    now: i64,
}

impl<'a> ReviewCard<'a> {
    pub(crate) fn of(
        pr: &'a Value,
        answer: &'a Value,
        band: &'a str,
        runs: Runs,
        now: i64,
    ) -> Value {
        if band == "draft" {
            return Value::Null;
        }
        let card = ReviewCard {
            pr,
            answer,
            band,
            runs,
            now,
        };
        let go = card.go();
        if band == "not_reviewed" && pr["state"] == "held" {
            return json!({
                "pills": [], "more": Value::Null, "notes": "", "line": [],
                "session": [], "gone": "", "approve": Value::Null, "run": Value::Null,
                "did": Value::Null, "go": go.go(), "resume": Value::Null, "queued": Value::Null,
                "quiet": Value::Null, "stamp": go.stamp(), "stops": [], "autoReview": pr["autoReview"],
                "mergeAfter": pr["mergeAfter"],
                "stage": Stage::active("queued", "Approved", "amber"),
            });
        }
        let (pills, more) = card.pills();
        let queued = go.queued();
        let stage = card.stage(&queued);
        json!({
            "pills": pills, "more": more, "notes": card.notes(), "line": card.line(),
            "session": card.session(), "gone": card.gone(), "approve": card.approve(), "run": card.run(),
            "did": card.did(),
            "go": go.go(), "resume": go.resume(), "queued": queued, "quiet": go.quiet(), "stamp": go.stamp(),
            "stops": pr["stops"], "autoReview": pr["autoReview"], "mergeAfter": pr["mergeAfter"],
            "stage": stage,
        })
    }

    fn go(&self) -> ReviewGo<'a> {
        ReviewGo::new(self.pr, self.answer, self.runs, self.now)
    }

    fn has_line(&self) -> bool {
        (self.band == "in_review"
            && !matches!(
                text(&self.pr["tag"]["words"]),
                "Queued" | "Reviewing" | "Asks you"
            ))
            || (self.band == "not_reviewed" && self.pr["state"] != "held")
            || self.band == "approved"
    }

    fn pills(&self) -> (Vec<Value>, Value) {
        let pr = self.pr;
        let mut pills = Vec::new();
        if pr["staleMain"]["state"] == "red" {
            let tip = match text(&pr["staleMain"]["text"]) {
                "" => "Stale main: update this branch",
                said => said,
            };
            pills.push(pill("Stale main", "red", &pr["url"], tip));
        }
        if pr["reviewDecision"] == "CHANGES_REQUESTED" {
            let tip = "The change request, on GitHub";
            pills.push(pill("Changes requested", "plain", &pr["changesUrl"], tip));
        }
        if truthy(&pr["behindMain"]["conflicts"]) {
            pills.push(pill("Conflicts", "red", &Value::Null, ""));
        }
        let failing = list(&pr["ci"]["failing"]);
        for (at, check) in failing.iter().enumerate() {
            let required = truthy(&check["required"]);
            let tone = if required { "red" } else { "amber" };
            let tip = format!(
                "{} failed. {}",
                text(&check["name"]),
                Self::needed(required)
            );
            let mut one = pill(text(&check["name"]), tone, &check["url"], &tip);
            one["folded"] = json!(at >= SHOWN);
            pills.push(one);
        }
        if pr["ci"]["state"] == "running" {
            let url = json!(format!("{}/checks", text(&pr["url"])));
            let mut one = pill(
                "Checks running",
                "plain",
                &url,
                "The PR's checks, on GitHub",
            );
            one["busy"] = json!(true);
            pills.push(one);
        }
        let (base, main) = (text(&pr["base"]), text(&pr["defaultBranch"]));
        if !base.is_empty() && !main.is_empty() && base != main {
            pills.push(pill(&format!("→ {base}"), "plain", &Value::Null, ""));
        }
        if let Some(words) = self.level_words().filter(|_| !self.says_comments_only()) {
            pills.push(pill(words, "plain", &Value::Null, &self.level_tip()));
        }
        (pills, Self::more(failing))
    }

    fn needed(required: bool) -> &'static str {
        if required {
            "GitHub requires it: it blocks the merge"
        } else {
            "Not required: it does not block the merge"
        }
    }

    fn more(failing: &[Value]) -> Value {
        let rest = failing.get(SHOWN..).unwrap_or_default();
        if rest.is_empty() {
            return Value::Null;
        }
        let names: Vec<String> = rest
            .iter()
            .map(|check| {
                let required = if truthy(&check["required"]) {
                    "required"
                } else {
                    "not required"
                };
                format!("{} ({required})", text(&check["name"]))
            })
            .collect();
        let red = rest.iter().any(|check| truthy(&check["required"]));
        json!({
            "words": format!("+{} more", rest.len()), "less": "Show less", "tip": names.join(", "),
            "lessTip": "Show the first 3 only", "tone": if red { "red" } else { "amber" },
        })
    }

    fn level_words(&self) -> Option<&'static str> {
        match text(&self.pr["level"]) {
            "comments" => Some("Comments only"),
            "none" => Some("Not reviewed"),
            _ => None,
        }
    }

    fn says_comments_only(&self) -> bool {
        self.has_line() && self.pr["level"] == "comments"
    }

    fn level_tip(&self) -> String {
        let pr = self.pr;
        let comments = if pr["level"] == "comments" {
            COMMENTS_WHY
        } else {
            ""
        };
        let level = self.level_words().unwrap_or_default();
        format!(
            "{} → {level}{comments} (Settings → Rules)",
            text(&pr["levelWhy"])
        )
    }

    fn notes(&self) -> String {
        let (pr, bg) = (self.pr, &self.answer["background"]);
        let queued = &pr["queued"];
        if self.runs.live || self.go().asked() {
            return String::new();
        }
        if truthy(queued) && truthy(&bg["active"]) {
            return self.waiting(queued);
        }
        String::new()
    }

    fn waiting(&self, queued: &Value) -> String {
        if truthy(&queued["quietUntil"]) {
            return self.quiet(queued);
        }
        if queued["why"] == "hours" {
            return format!("review: at {}, in the background", hours_start(self.answer));
        }
        if truthy(&queued["retried"]) {
            return "review: once more in the background (stopped at its time limit)".to_string();
        }
        let waited = clock::parse(text(&queued["waitingSince"]))
            .map(|since| format!(" · waited {}, goes first", clock::span(self.now - since)));
        format!(
            "review: next in the background{}",
            waited.unwrap_or_default()
        )
    }

    fn quiet(&self, queued: &Value) -> String {
        let until = clock::parse(text(&queued["quietUntil"]));
        if until.is_none_or(|until| until <= self.now) {
            return "review: next in the background".to_string();
        }
        let count = |key: &str| Whole::of(queued[key].as_f64().unwrap_or(0.0));
        let (unanswered, open) = (count("unanswered"), count("open"));
        let at = said(&queued["quietUntil"], self.now);
        let what = match (unanswered, open) {
            (0, _) | (_, 0) => "waits for the author".to_string(),
            (_, 1) => "waits: your comment unanswered".to_string(),
            (unanswered, open) => format!("waits: {unanswered} of your {open} comments unanswered"),
        };
        if truthy(&self.answer["watcher"]["manual"]) {
            format!("{what} · starts at a Check now once all are answered, or from {at}")
        } else {
            format!("{what} · starts by {at} at the latest")
        }
    }

    fn result(&self) -> Option<Outcome> {
        let pr = self.pr;
        if !truthy(&pr["past"]) {
            return None;
        }
        if truthy(&pr["readyAt"]) || truthy(&pr["myOpenThreads"]) {
            let open = if truthy(&pr["readyAt"]) {
                0
            } else {
                pr["myOpenThreads"].as_u64().unwrap_or(0)
            };
            return Some(Outcome::found(open));
        }
        let words = if pr["reviewDecision"] == "APPROVED" {
            "Approved"
        } else {
            "Reviewed"
        };
        Some(Outcome {
            tone: "green",
            words: words.to_string(),
        })
    }

    fn stage(&self, queued: &Value) -> Value {
        let pr = self.pr;
        let tag = text(&pr["tag"]["words"]);
        if self.runs.shown || matches!(tag, "Reviewing" | "Asks you") {
            return Stage::live();
        }
        if !queued.is_null() || tag == "Queued" {
            return Stage::active("queued", "Approved", "amber");
        }
        let dropped = !text(&pr["approvalDropped"]).is_empty();
        if !dropped && (self.band == "approved" || tag == "Approved") {
            return Stage::done();
        }
        if !dropped && tag == "Ready to approve" {
            return Stage::active("verdict", "Approved", "green");
        }
        let changes_asked = dropped
            || tag == "Changes asked"
            || pr["reviewDecision"] == "CHANGES_REQUESTED"
            || self.result().is_some_and(|outcome| outcome.tone != "green");
        if changes_asked {
            return Stage::active("verdict", "Changes asked", "red");
        }
        if matches!(tag, "Ready" | "All handled" | "Nothing found") || !self.approve().is_null() {
            return Stage::active("verdict", "Approved", "green");
        }
        if matches!(tag, "New commits" | "Asked again" | "Stopped") {
            return Stage::active("review", "Approved", "amber");
        }
        Stage::active("queued", "Approved", "amber")
    }

    fn line(&self) -> Vec<Value> {
        if !self.has_line() || self.runs.shown {
            return Vec::new();
        }
        let pr = self.pr;
        let only = (pr["level"] == "comments").then(|| item("comments only", "", self.level_tip()));
        let Some(result) = self.result() else {
            let said = item("Not reviewed yet", "", "");
            return only.map(|only| vec![said, only]).unwrap_or_default();
        };
        let past = &pr["past"];
        let done = &past["reviewed"];
        let head: String = text(first([&done["head"], &past["head"], &pr["head"]]))
            .chars()
            .take(7)
            .collect();
        let at = said(first([&done["endedAt"], &past["at"]]), self.now);
        let words = capital(&result.words);
        let parts = [
            Some(item(words, result.tone, "")),
            only,
            (!head.is_empty()).then(|| item(head, "", "")),
            (!at.is_empty()).then(|| item(at, "", "")),
            Self::brief(done).map(|brief| item(brief, "", "")),
        ];
        parts.into_iter().flatten().collect()
    }

    fn brief(done: &Value) -> Option<String> {
        let steps = list(&done["steps"]);
        if steps.is_empty() {
            return None;
        }
        let at = |key: &str| clock::parse(text(&done[key]));
        let took = at("endedAt")
            .zip(at("startedAt"))
            .map(|(end, start)| end - start)
            .filter(|took| *took >= 0);
        let finished = steps.iter().filter(|step| step["state"] == "done").count();
        let actions: i64 = steps
            .iter()
            .map(|step| step["actions"].as_i64().unwrap_or(0))
            .sum();
        let counted = |n: usize, one: &str| match n {
            0 => None,
            1 => Some(format!("1 {one}")),
            many => Some(format!("{many} {one}s")),
        };
        let said = [
            took.map(clock::span),
            counted(finished, "step"),
            counted(usize::try_from(actions).unwrap_or_default(), "action"),
        ];
        let said = said.into_iter().flatten().collect::<Vec<_>>().join(", ");
        (!said.is_empty()).then_some(said)
    }

    fn facts(&self, by_line: bool) -> Vec<Value> {
        let (pr, now) = (self.pr, self.now);
        let (background, past) = (&pr["background"], &pr["past"]);
        if truthy(background) {
            let what = if truthy(&background["asking"]) {
                "open the terminal to answer".to_string()
            } else {
                String::new()
            };
            let model = text(&background["model"]);
            let both = truthy(&self.answer["bothProviders"]);
            return [
                (!what.is_empty()).then(|| item(what, "", self.tip_of(background))),
                (!model.is_empty()).then(|| item(model, "", MODEL_TIP)),
            ]
            .into_iter()
            .flatten()
            .chain(provider_items(both, background))
            .chain(self.claim())
            .collect();
        }
        if !truthy(past) {
            return Vec::new();
        }
        let ago = said(&past["at"], now);
        let before = if truthy(&past["head"]) {
            format!("review of {} · ", text(&past["head"]))
        } else {
            String::new()
        };
        let why = text(&past["why"]);
        let both = truthy(&self.answer["bothProviders"]);
        [
            (!by_line).then(|| item(format!("{before}{ago}"), "", "")),
            (truthy(&past["ended"]) && !truthy(&past["open"]))
                .then(|| item(text(&past["ended"]), "", "")),
        ]
        .into_iter()
        .flatten()
        .chain(provider_items(both, past))
        .chain((!why.is_empty()).then(|| item(format!("Nothing to reopen: {why}"), "", NOTHING)))
        .collect()
    }

    fn tip_of(&self, background: &Value) -> String {
        let attach = format!("{} in a terminal opens it", text(&background["attach"]));
        match (
            background["phase"] == "reviewing",
            truthy(&background["endsAt"]),
        ) {
            (true, true) => format!(
                "{attach}; stopped at {} if still running",
                said(&background["endsAt"], self.now)
            ),
            _ => attach,
        }
    }

    fn claim(&self) -> Option<Value> {
        let claim = &self.pr["claim"];
        let session = text(&claim["session"]);
        (!session.is_empty()).then(|| {
            let id: String = session.chars().take(8).collect();
            let tip = format!(
                "Session {session} claimed this pass at {}",
                said(&claim["at"], self.now)
            );
            item(format!("by session {id}"), "", tip)
        })
    }

    fn session(&self) -> Vec<Value> {
        if self.runs.shown {
            Vec::new()
        } else {
            self.facts(self.has_line())
        }
    }

    fn gone(&self) -> String {
        match text(&self.pr["approvalDropped"]) {
            head if head.is_empty() || self.runs.shown => String::new(),
            head => {
                format!("Your approval of {head} was dropped by this review: its findings stand")
            }
        }
    }

    fn approve(&self) -> Value {
        let pr = self.pr;
        let head = text(&pr["head"]);
        let tag = text(&pr["tag"]["words"]);
        let (words, tip) = if tag == "Ready to approve" {
            let tip = format!("Post your approval of {head}, the head its review found nothing outstanding in. A new push takes this away.");
            ("Approve", tip)
        } else if truthy(&pr["approvalDropped"]) && !matches!(tag, "Reviewing" | "Asks you") {
            let tip = format!("Post your approval of {head} again, over the findings that stand. A new push takes this away.");
            ("Approve again", tip)
        } else {
            return Value::Null;
        };
        json!({"words": words, "tip": tip, "head": head})
    }

    fn did(&self) -> Value {
        let (pr, key) = (
            self.pr,
            format!("{}#{}", text(&self.pr["repo"]), self.pr["number"]),
        );
        let given = if self.runs.shown {
            let progress = &pr["background"]["progress"];
            let lock = &pr["lock"];
            let from = if list(&progress["steps"]).is_empty() {
                lock
            } else {
                progress
            };
            json!({"key": key, "running": true, "done": {"steps": from["steps"], "did": from["did"], "title": ""}, "result": null})
        } else {
            let done = &pr["past"]["reviewed"];
            let Some(result) = self.result() else {
                return Value::Null;
            };
            json!({"key": key, "running": false, "done": done, "result": {"tone": result.tone, "words": result.words}})
        };
        if list(&given["done"]["steps"]).is_empty() {
            return Value::Null;
        }
        Did::panel(&given, self.now)
    }

    fn run(&self) -> Value {
        if !self.runs.shown {
            return Value::Null;
        }
        let pr = self.pr;
        let actions = pr["lock"]["actions"].as_i64().map(|actions| {
            let plural = if actions == 1 { "" } else { "s" };
            item(format!("{actions} action{plural}"), "", "")
        });
        let claim = (!truthy(&pr["background"])).then(|| self.claim()).flatten();
        let meta: Vec<Value> = actions
            .into_iter()
            .chain(claim)
            .chain(self.facts(false))
            .collect();
        let steps = ReviewRun::steps(pr, self.now);
        if meta.is_empty() && list(&steps).is_empty() {
            return Value::Null;
        }
        json!({
            "meta": meta, "steps": steps, "presses": ReviewRun::presses(pr, false),
            "session": ReviewRun::session(pr),
        })
    }
}

fn provider_items(both: bool, holder: &Value) -> Vec<Value> {
    if !both {
        return Vec::new();
    }
    let chain = list(&holder["sessions"]);
    if chain.len() > 1 {
        return chain
            .iter()
            .filter_map(|one| {
                let name = text(&one["cliName"]);
                if name.is_empty() {
                    return None;
                }
                let why = text(&one["cliWhy"]);
                Some(item(name, "", if why.is_empty() { name } else { why }))
            })
            .collect();
    }
    let name = text(&holder["cliName"]);
    if name.is_empty() {
        return Vec::new();
    }
    let why = text(&holder["cliWhy"]);
    vec![item(name, "", if why.is_empty() { name } else { why })]
}

fn first<const N: usize>(keys: [&Value; N]) -> &Value {
    keys.into_iter()
        .find(|key| truthy(key))
        .unwrap_or(&Value::Null)
}

fn capital(words: &str) -> String {
    let mut chars = words.chars();
    chars.next().map_or_else(String::new, |first| {
        first.to_uppercase().chain(chars).collect()
    })
}

#[cfg(test)]
#[path = "tests/reviewcard.rs"]
mod tests;
