//! The opened card of one PR of someone else on PR reviews, as `prw` works it out: the pills under its row (stale main,
//! a change request, a conflict, each failing check, the level), the note of what the background does next, the review
//! line (how the last review ended), the facts of its session, Approve (or Approve again), and while a review runs its
//! nine steps with their presses. The page works the same out in `cardOf`, `lockHtml` and `approveButton` of
//! `dashboard/index.html` and `ui/`; the window only draws what is here. Review now, Go first, the queued line and Move to
//! Quiet are `ReviewGo`'s. What it did (`did`) is the pass's panel, worded by `Did`. Not here yet, with no part to carry it:
//! the "✓ Reviewed in 6 min · 6 steps · 61 actions" line of Your turn and Ready.
use prw_core::clock;
use serde_json::{json, Value};

use crate::did::Did;
use crate::mineentry::{list, said, text, truthy};
use crate::minequeue::hours_start;
use crate::reviewgo::ReviewGo;
use crate::reviewrun::ReviewRun;

/// How many failing checks a card shows before "+N more".
const SHOWN: usize = 3;
const MODEL_TIP: &str = "The model it runs with: Settings → Reviews, Model per review";
const NOTHING: &str = "Open terminal starts a closed review session again only while Claude Code still has it and its folder can be made again";
pub(crate) const COMMENTS_WHY: &str = ": the review holds the merge while it runs (its lock), then leaves only comments: never an approval or a change request";
/// The turns whose opened card has the review line.
const LINE_TURNS: [&str; 4] = ["reviewing", "author", "skipped", "queued"];

/// The last review's result on the review line: its tone (`green`, `amber` or `red`) and its words.
struct Outcome {
    tone: &'static str,
    words: String,
}

impl Outcome {
    /// What the review found: green with nothing, amber with some.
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

/// One run of words of a line: `{words, tone, tip}`, the tone empty for muted.
fn item(words: impl Into<String>, tone: &str, tip: impl Into<String>) -> Value {
    json!({"words": words.into(), "tone": tone, "tip": tip.into()})
}

/// A pill under the row: `{words, tone, url, tip, busy, folded}`.
fn pill(words: &str, tone: &str, url: Value, tip: &str) -> Value {
    json!({"words": words, "tone": tone, "url": url, "tip": tip, "busy": false, "folded": false})
}

/// Whether a review runs on the PR, as `ReviewRow` works it out (the one owner of the rule): `live` when a lock or a pass of
/// this Mac is reviewing it, whatever band it is in; `shown` when its card draws that review, its band being Reviewing
/// now, or Not reviewed while a pass reads it.
#[derive(Clone, Copy)]
pub(crate) struct Runs {
    pub(crate) live: bool,
    pub(crate) shown: bool,
}

/// The one card of a PR of someone else, in its band.
pub(crate) struct ReviewCard<'a> {
    pr: &'a Value,
    answer: &'a Value,
    band: &'a str,
    runs: Runs,
    now: i64,
}

impl<'a> ReviewCard<'a> {
    /// The card of `pr` in `band` (its turn), `runs` says whether a review runs on it; `answer` is the status. Null on a Quiet
    /// row, which has no card. Otherwise `{pills, more, notes, line, session, gone, approve, run}`:
    /// - `pills` are `{words, tone (red, amber or plain), url, tip, busy, folded}`, each failing check past the third
    ///   `folded`, and `more` is `{words, less, tip, lessTip, tone}` for them (null with three or fewer);
    /// - `notes` is what the background does next, `line` how the last review ended and `session` the facts of its
    ///   session, each a list of `{words, tone, tip}` (the tone empty for muted);
    /// - `gone` says a review dropped your approval, `approve` is `{words, tip, head}` or null;
    /// - `run` is `{meta, steps, presses, session}` while a review runs, with no steps for a lock only on GitHub, and
    ///   null when it runs with nothing to draw;
    /// - `go`, `queued` and `quiet` are `ReviewGo`'s: Review now (or Queued, or Go first), the line of a PR put in line, and
    ///   Move to Quiet, each null when the card offers none; `stamp` is what a refusal of Review now depends on.
    pub(crate) fn of(
        pr: &'a Value,
        answer: &'a Value,
        band: &'a str,
        runs: Runs,
        now: i64,
    ) -> Value {
        if band == "done" {
            return Value::Null;
        }
        let card = ReviewCard {
            pr,
            answer,
            band,
            runs,
            now,
        };
        let (pills, more) = card.pills();
        let go = card.go();
        json!({
            "pills": pills, "more": more, "notes": card.notes(), "line": card.line(),
            "session": card.session(), "gone": card.gone(), "approve": card.approve(), "run": card.run(),
            "did": card.did(),
            "go": go.go(), "queued": go.queued(), "quiet": go.quiet(), "stamp": go.stamp(),
        })
    }

    /// What the card offers to start its review.
    fn go(&self) -> ReviewGo<'a> {
        ReviewGo::new(self.pr, self.answer, self.runs, self.now)
    }

    /// The card has the review line: the turns of a review that ran or waits, not Your turn and Ready.
    fn has_line(&self) -> bool {
        LINE_TURNS.contains(&self.band)
    }

    /// The pills in the order the page lists them, and the `more` pill that folds the failing checks past the third.
    fn pills(&self) -> (Vec<Value>, Value) {
        let pr = self.pr;
        let mut pills = Vec::new();
        if pr["staleMain"]["state"] == "red" {
            let tip = match text(&pr["staleMain"]["text"]) {
                "" => "Stale main: update this branch",
                said => said,
            };
            pills.push(pill("Stale main", "red", pr["url"].clone(), tip));
        }
        if pr["reviewDecision"] == "CHANGES_REQUESTED" {
            let tip = "The change request, on GitHub";
            pills.push(pill(
                "Changes requested",
                "plain",
                pr["changesUrl"].clone(),
                tip,
            ));
        }
        if truthy(&pr["behindMain"]["conflicts"]) {
            pills.push(pill("Conflicts", "red", Value::Null, ""));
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
            let mut one = pill(text(&check["name"]), tone, check["url"].clone(), &tip);
            one["folded"] = json!(at >= SHOWN);
            pills.push(one);
        }
        if pr["ci"]["state"] == "running" {
            let url = json!(format!("{}/checks", text(&pr["url"])));
            let mut one = pill("Checks running", "plain", url, "The PR's checks, on GitHub");
            one["busy"] = json!(true);
            pills.push(one);
        }
        let (base, main) = (text(&pr["base"]), text(&pr["defaultBranch"]));
        if !base.is_empty() && !main.is_empty() && base != main {
            pills.push(pill(&format!("→ {base}"), "plain", Value::Null, ""));
        }
        if let Some(words) = self.level_words().filter(|_| !self.says_comments_only()) {
            pills.push(pill(words, "plain", Value::Null, &self.level_tip()));
        }
        (pills, Self::more(failing))
    }

    /// Why a failing check matters, on hover.
    fn needed(required: bool) -> &'static str {
        match required {
            true => "GitHub requires it: it blocks the merge",
            false => "Not required: it does not block the merge",
        }
    }

    /// The `+2 more` pill for the failing checks past the third: red when one of them is required, their names on hover.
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

    /// The words of the level's pill: "Comments only" or "Not reviewed"; none for a full review.
    fn level_words(&self) -> Option<&'static str> {
        match text(&self.pr["level"]) {
            "comments" => Some("Comments only"),
            "none" => Some("Not reviewed"),
            _ => None,
        }
    }

    /// The review line says "comments only", so the level's pill is left out.
    fn says_comments_only(&self) -> bool {
        self.has_line() && self.pr["level"] == "comments"
    }

    /// The level's why, on hover: its pill's and the review line's "comments only".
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

    /// What the background does next with a PR that waits in line, one note; "" when it says nothing (a PR sent ahead says
    /// it on its own line, `ReviewGo`'s).
    fn notes(&self) -> String {
        let (pr, bg) = (self.pr, &self.answer["background"]);
        let queued = &pr["queued"];
        if self.runs.live || self.go().asked() {
            return String::new();
        }
        if truthy(queued) && truthy(&bg["active"]) {
            return self.waiting(queued);
        }
        let review = &pr["review"];
        match (
            truthy(review) && pr["level"] != "none",
            text(&review["text"]),
        ) {
            (true, words) if !words.is_empty() => {
                let auto = if truthy(&review["auto"]) {
                    "review: "
                } else {
                    ""
                };
                format!("{auto}{words}")
            }
            _ => String::new(),
        }
    }

    /// A PR that waits for a background pass: for its author, for the hours, for a retry, or for its turn.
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

    /// The wait for the author's answers: how many comments are unanswered and when it starts at the latest. In Manual a
    /// Check now starts it.
    fn quiet(&self, queued: &Value) -> String {
        let until = clock::parse(text(&queued["quietUntil"]));
        if until.is_none_or(|until| until <= self.now) {
            return "review: next in the background".to_string();
        }
        let count = |key: &str| queued[key].as_f64().unwrap_or(0.0) as i64;
        let (unanswered, open) = (count("unanswered"), count("open"));
        let at = said(&queued["quietUntil"], self.now);
        let what = match (unanswered, open) {
            (0, _) | (_, 0) => "waits for the author".to_string(),
            (_, 1) => "waits: your comment unanswered".to_string(),
            (unanswered, open) => format!("waits: {unanswered} of your {open} comments unanswered"),
        };
        match self.answer["watcher"]["interval"].as_f64() == Some(0.0) {
            true => format!("{what} · starts at a Check now once all are answered, or from {at}"),
            false => format!("{what} · starts by {at} at the latest"),
        }
    }

    /// The pass of this Mac as a review: none for a short pass (a failing check's, a conflict's).
    fn pass(&self) -> Option<&'a Value> {
        let background = &self.pr["background"];
        let short = truthy(&background["checks"]) || truthy(&background["conflict"]);
        (truthy(background) && !short).then_some(background)
    }

    /// The last review's result here, none when no review of this Mac's: a closed one with no finished step stopped early,
    /// a PR it left ready found nothing, and else what is open or how it ended.
    fn result(&self) -> Option<Outcome> {
        let pr = self.pr;
        let closed = self.pass().filter(|pass| pass["phase"] != "reviewing");
        if closed.is_some_and(|pass| !truthy(&pass["reviewed"])) {
            return Some(Outcome {
                tone: "red",
                words: "stopped early".to_string(),
            });
        }
        if closed.is_none() && !truthy(&pr["past"]) {
            return None;
        }
        if truthy(&pr["readyAt"]) || truthy(&pr["myOpenThreads"]) {
            let open = match truthy(&pr["readyAt"]) {
                true => 0,
                false => pr["myOpenThreads"].as_u64().unwrap_or(0),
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

    /// How the last review ended, as the opened card's one line: "Approved · eae8a23 · yesterday 11:17 · 3 min, 4 steps,
    /// 26 actions", with "comments only" after the result when the level is Comments only. With no review yet: "Not
    /// reviewed yet · comments only", or nothing. Empty on a card that has no review line, and while a review runs.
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
        let (background, past) = (&pr["background"], &pr["past"]);
        let done = match truthy(background) {
            true => &background["reviewed"],
            false => &past["reviewed"],
        };
        let head: String = text(first([&done["head"], &past["head"], &pr["head"]]))
            .chars()
            .take(7)
            .collect();
        let at = said(
            first([&done["endedAt"], &background["passEndedAt"], &past["at"]]),
            self.now,
        );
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

    /// "3 min, 4 steps, 26 actions" of a finished pass: its time, the steps done (skipped ones not counted) and its
    /// actions; none when it ran no step, and none when it has neither a time, a step done nor an action.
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
            counted(actions as usize, "action"),
        ];
        let said = said.into_iter().flatten().collect::<Vec<_>>().join(", ");
        (!said.is_empty()).then_some(said)
    }

    /// The facts of the session the watcher started for it, or of the one that closed (this Mac only), as muted runs: its
    /// model, whether it asks or is open for questions, who claimed the pass; or when the closed one was, how it ended and
    /// why it cannot reopen. `by_line` says the review line stands above them, as the page's `quiet` and its result: it
    /// says the closed one's time and head and how it ended, so they stay out here. A running review's meta line has no
    /// such line.
    fn facts(&self, by_line: bool) -> Vec<Value> {
        let (pr, now) = (self.pr, self.now);
        let (background, past) = (&pr["background"], &pr["past"]);
        if truthy(background) {
            let running = background["phase"] == "reviewing";
            let what = if running && truthy(&background["asking"]) {
                format!(
                    "open the terminal to answer (tmux {})",
                    text(&background["name"])
                )
            } else if running {
                String::new()
            } else {
                let ended = self
                    .result()
                    .is_some_and(|result| result.tone == "red" && by_line);
                let (end, until) = (if ended { "ended" } else { "done" }, self.until(background));
                format!("review {end} · open {until}")
            };
            let model = text(&background["model"]);
            return [
                (!what.is_empty()).then(|| item(what, "", self.tip_of(background))),
                (!model.is_empty()).then(|| item(model, "", MODEL_TIP)),
                self.claim(),
            ]
            .into_iter()
            .flatten()
            .collect();
        }
        if !truthy(past) {
            return Vec::new();
        }
        let ago = said(&past["at"], now);
        let before = match truthy(&past["head"]) {
            true => format!("review of {} · ", text(&past["head"])),
            false => String::new(),
        };
        let why = text(&past["why"]);
        [
            (!by_line).then(|| item(format!("{before}{ago}"), "", "")),
            (truthy(&past["ended"]) && !truthy(&past["open"]))
                .then(|| item(text(&past["ended"]), "", "")),
            (!why.is_empty()).then(|| item(format!("Nothing to reopen: {why}"), "", NOTHING)),
        ]
        .into_iter()
        .flatten()
        .collect()
    }

    /// "for questions until 15:40", or "until it answers your session" while the review owes it an answer.
    fn until(&self, background: &Value) -> String {
        match truthy(&background["owes"]) {
            true => "until it answers your session".to_string(),
            false => format!(
                "for questions until {}",
                said(&background["closesAt"], self.now)
            ),
        }
    }

    /// Open terminal's hover: the terminal command, and when a review that runs stops by itself.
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

    /// "by session 35fba710": who claimed the pass, the whole id on hover.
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

    /// The facts of a card that shows no review: while a review runs they stand in its meta line instead.
    fn session(&self) -> Vec<Value> {
        match self.runs.shown {
            true => Vec::new(),
            false => self.facts(self.has_line()),
        }
    }

    /// Says a review dropped your approval of the head you gave it, "" when none did and while a review runs (the page's
    /// running card never says it).
    fn gone(&self) -> String {
        match text(&self.pr["approvalDropped"]) {
            head if head.is_empty() || self.runs.shown => String::new(),
            head => {
                format!("Your approval of {head} was dropped by this review: its findings stand")
            }
        }
    }

    /// Approve while its review left it ready for your approval; Approve again while a review's lock took your approval
    /// out of GitHub's count and none runs. It posts at the head `prw` names. Null otherwise.
    fn approve(&self) -> Value {
        let pr = self.pr;
        let head = text(&pr["head"]);
        let (words, tip) = if self.band == "ready" {
            let tip = format!("Post your approval of {head}, the head its review found nothing outstanding in. A new push takes this away.");
            ("Approve", tip)
        } else if truthy(&pr["approvalDropped"]) && self.band != "reviewing" {
            let tip = format!("Post your approval of {head} again, over the findings that stand. A new push takes this away.");
            ("Approve again", tip)
        } else {
            return Value::Null;
        };
        json!({"words": words, "tip": tip, "head": head})
    }

    /// What it did, for the panel the card's What it did opens: the running pass's steps and rows while a review runs, else the
    /// last finished pass with its result. Null when the pass has no step kept (a stopped one, or none at all).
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
            let done = match truthy(&pr["background"]) {
                true => &pr["background"]["reviewed"],
                false => &pr["past"]["reviewed"],
            };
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

    /// A running review: its meta line (the actions so far, the claim while no background runs it, the facts of its
    /// session), its nine steps, its presses and its session. A lock only on GitHub has the meta line and no steps, as
    /// the page's `lockHtml` shows it. Null while there is nothing to draw.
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

/// The first of these that the page would take as there; null when none is.
fn first(keys: [&Value; 3]) -> &Value {
    keys.into_iter()
        .find(|key| truthy(key))
        .unwrap_or(&Value::Null)
}

/// The words with their first letter capital.
fn capital(words: &str) -> String {
    let mut chars = words.chars();
    chars.next().map_or_else(String::new, |first| {
        first.to_uppercase().chain(chars).collect()
    })
}

#[cfg(test)]
#[path = "tests/reviewcard.rs"]
mod tests;
