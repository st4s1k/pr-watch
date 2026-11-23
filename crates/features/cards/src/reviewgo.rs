//! What a card of someone else's PR offers to start its review, and what it says once it is in line: Review now (then
//! Queued, or Go first while it waits for a worker), the "Review queued ·" line with its words for a limit, a folder, a
//! start that fails and the PR before it, and Move to Quiet (Back to Your turn on its Quiet row). The page works the same
//! out in `reviewNowHtml`, `sentAhead`, `queuedHtml` and `cardFacts` of `dashboard/index.html`, `queueStart`, `bgLine`,
//! `heldPass` and `quietMove` of `dashboard/ui/`; the window only draws what is here.
use serde_json::{json, Value};

use crate::mineentry::{list, text, truthy};
use crate::minequeue::{ordinal, Queue, Workers};
use crate::reviewcard::{Runs, COMMENTS_WHY};

const NOW_TIP: &str = "A full review of this PR in the background now: it goes ahead of the PRs that only came in, after the ones you pressed before, and starts at once when no other review runs";
/// The page's words for a level of none, as they are.
const NONE_TIP: &str = "Comments only: no approval, no change request";
const QUEUED_TIP: &str =
    "Queued for a background review: the line under the title says when it starts";
const FIRST_TIP: &str = "Review this one next, ahead of the others in the queue";
const MOVE_TIP: &str =
    "Set this PR aside. It stays in Quiet until you bring it back, or it is merged or closed.";
const BACK_TIP: &str = "Bring this PR back. Its news decide the band.";
const COPY_WORDS: &str = "Copy as prompt";
const COPY_TIP: &str = "The line that starts this review in a session of yours, to paste there";
const MINE_WORDS: &str = "Open in my session";
/// What the line says while the pass has nothing to wait for.
const STARTING: &str = "Review starting…";

/// The one card of a PR of someone else: whether a review was asked for, and what it offers.
pub(crate) struct ReviewGo<'a> {
    pr: &'a Value,
    answer: &'a Value,
    runs: Runs,
    now: i64,
}

impl<'a> ReviewGo<'a> {
    pub(crate) fn new(pr: &'a Value, answer: &'a Value, runs: Runs, now: i64) -> Self {
        ReviewGo {
            pr,
            answer,
            runs,
            now,
        }
    }

    /// Review now or Go first put it in line, and its pass has not started: its own line says when it starts.
    pub(crate) fn asked(&self) -> bool {
        let queued = &self.pr["queued"];
        Self::sent_ahead(queued)
            && !truthy(&queued["quietUntil"])
            && self.active()
            && !self.runs.live
    }

    /// Review now or Go first put it in line: a retry waits last unless Go first sent it, and one you placed since stands
    /// in your order.
    fn sent_ahead(queued: &Value) -> bool {
        truthy(&queued["asked"])
            && (truthy(&queued["front"]) || !truthy(&queued["retried"]))
            && !truthy(&queued["placed"])
    }

    /// The background starts reviews by itself, or asks before it does.
    fn active(&self) -> bool {
        let background = &self.answer["background"];
        truthy(&background["active"]) || truthy(&background["asks"])
    }

    /// The review hours are on (they are unless the status says they are off).
    fn hours_on(&self) -> bool {
        self.answer["autoReview"]["hours"]["active"] != false
    }

    /// The press of the bar's one review button: `{do, words, tip, off}`, or null when the card offers none. `off` is a
    /// word that says what is so, and cannot be pressed.
    ///
    /// - Queued (off) once a press put it in line;
    /// - Review now while no review runs on it, no session claims it, and it waits for no one's turn: not in line, waiting
    ///   for its author, for the hours, or already reviewed at its head;
    /// - Go first while it is in line and no free worker takes it at once.
    pub(crate) fn go(&self) -> Value {
        if self.asked() {
            return Self::press("Queued", QUEUED_TIP.to_string(), true);
        }
        let queued = &self.pr["queued"];
        if self.runs.live || truthy(&self.pr["claim"]) || !self.active() {
            return Value::Null;
        }
        let in_line = truthy(queued)
            && !Self::sent_ahead(queued)
            && !truthy(&queued["quietUntil"])
            && queued["why"] == "auto"
            && self.hours_on();
        let waits_less = !truthy(queued)
            || truthy(&queued["quietUntil"])
            || (!in_line && !Self::sent_ahead(queued));
        if waits_less {
            return Self::press("Review now", self.now_tip(), false);
        }
        if in_line && !self.soon() {
            return Self::press("Go first", FIRST_TIP.to_string(), false);
        }
        Value::Null
    }

    fn press(words: &str, tip: String, off: bool) -> Value {
        json!({"do": "review-now", "words": words, "tip": tip, "off": off})
    }

    /// Review now's hover: what a full review is, and what a level of Comments only or none changes.
    fn now_tip(&self) -> String {
        let pr = self.pr;
        match text(&pr["level"]) {
            "none" => NONE_TIP.to_string(),
            "comments" => format!(
                "{NOW_TIP}. Comments only ({}){COMMENTS_WHY}",
                text(&pr["levelWhy"])
            ),
            _ => NOW_TIP.to_string(),
        }
    }

    /// A free worker of its queue takes it at once, as the watcher starts it: its place is within the free workers, the
    /// hours are on, the watcher is not off or in Manual and no start fails.
    fn soon(&self) -> bool {
        let (queued, answer) = (&self.pr["queued"], self.answer);
        let background = &answer["background"];
        let watcher = &answer["watcher"];
        let free = Workers::of(answer, Self::queue_of(queued)).free();
        truthy(&queued["place"])
            && !truthy(&queued["conflict"])
            && self.active()
            && !truthy(&background["failing"])
            && !truthy(&watcher["off"])
            && watcher["interval"].as_f64() != Some(0.0)
            && self.hours_on()
            && queued["place"].as_i64().unwrap_or(0) <= free
    }

    /// The queue a queued entry waits in: your own PRs' private reviews, or the reviews of others'.
    fn queue_of(queued: &Value) -> &'static str {
        match truthy(&queued["private"]) {
            true => "mine",
            false => "prs",
        }
    }

    /// The line of a PR that was put in line, `{words, spin, held}`: when its pass starts, or why it cannot. `spin` turns
    /// while it has nothing to wait for; `held` carries the line a session of yours runs for a pass a limit holds. Null
    /// while nothing was asked.
    pub(crate) fn queued(&self) -> Value {
        if !self.asked() {
            return Value::Null;
        }
        let words = self.waits();
        json!({
            "words": words.clone().unwrap_or_else(|| STARTING.to_string()),
            "spin": words.is_none(),
            "held": self.held(),
        })
    }

    /// Where it waits and what for, as the line says it ("Review queued · 2nd · starts after api #90 · 2 workers, both
    /// busy"); none when it waits for nothing.
    fn waits(&self) -> Option<String> {
        let (pr, queued) = (self.pr, &self.pr["queued"]);
        let queue = Self::queue_of(queued);
        let workers = Workers::of(self.answer, queue);
        let running = self.running(queue);
        let limit = Queue::of(pr, self.answer, self.now).filter(Queue::limited);
        let place = queued["place"].as_i64().unwrap_or(0);
        let words = if let Some(limit) = limit {
            limit.limit()
        } else if truthy(&queued["folderBusy"]) {
            let ahead = Self::spaced(text(&queued["folderBusy"]));
            format!(
                "starts after {ahead}: one review at a time in {}'s own folder",
                text(&pr["repo"])
            )
        } else if let Some(why) = self.stuck(running.len()) {
            format!("can't start yet: {why}")
        } else {
            let ahead = self.ahead(place, workers.free(), running);
            let note = workers.note();
            let first = self.place_words(place);
            let manual = self.answer["watcher"]["interval"].as_f64() == Some(0.0);
            if !ahead.is_empty() {
                let check = if manual {
                    "at the first Check now "
                } else {
                    ""
                };
                format!("{first}starts {check}after {}{note}", ahead.join(", "))
            } else if place > workers.free() {
                format!("{first}starts after the one before it{note}")
            } else {
                return None;
            }
        };
        Some(format!("Review queued · {words}"))
    }

    /// "you sent it to the front · 2nd · ": where it stands, before "starts".
    fn place_words(&self, place: i64) -> String {
        let front = if truthy(&self.pr["queued"]["front"]) {
            "you sent it to the front · "
        } else {
            ""
        };
        match place > 1 {
            true => format!("{front}{} · ", ordinal(place)),
            false => front.to_string(),
        }
    }

    /// The passes of `queue` that run, as "web #77": the status's list for that queue, else every pass that runs.
    fn running(&self, queue: &str) -> Vec<String> {
        let background = &self.answer["background"];
        let runs = &background["runs"][queue];
        let keys = match runs.is_array() {
            true => list(runs),
            false => list(&background["running"]),
        };
        keys.iter().map(|key| Self::spaced(text(key))).collect()
    }

    /// "web#77" as the page says it: "web #77".
    fn spaced(key: &str) -> String {
        key.replacen('#', " #", 1)
    }

    /// What it starts after: the PR before it in its queue, or the passes that run when it is first; nothing when a free
    /// worker takes its place.
    fn ahead(&self, place: i64, free: i64, running: Vec<String>) -> Vec<String> {
        let at = if place == 0 { 1 } else { place };
        if at <= free {
            return Vec::new();
        }
        if place <= 1 {
            return running;
        }
        list(&self.answer["repos"])
            .iter()
            .flat_map(|repo| list(&repo["prs"]))
            .filter(|other| {
                let queued = &other["queued"];
                truthy(queued)
                    && !truthy(&queued["private"])
                    && queued["place"].as_i64() == Some(place - 1)
            })
            .map(|other| format!("{} #{}", text(&other["repo"]), other["number"]))
            .collect()
    }

    /// Why its review cannot start: its own start's (the status's `held`), or while no pass runs the one that stops every
    /// start (`failing`).
    fn stuck(&self, running: usize) -> Option<&'a str> {
        let background = &self.answer["background"];
        let pr = self.pr;
        let key = format!("{}#{}", text(&pr["repo"]), pr["number"]);
        let held = &background["held"][key.as_str()];
        let from = match (truthy(held), running) {
            (true, _) => held,
            (false, 0) => &background["failing"],
            (false, _) => &Value::Null,
        };
        Some(text(&from["why"])).filter(|why| !why.is_empty())
    }

    /// Copy as prompt and Open in my session, for a pass a limit of Settings › Usage holds: the prompt and the PR's key they
    /// send, and the words and hover text of each.
    fn held(&self) -> Value {
        let prompt = text(&self.pr["queued"]["usageWait"]["prompt"]);
        if prompt.is_empty() {
            return Value::Null;
        }
        let repo = text(&self.pr["repo"]);
        let key = format!("{repo}#{}", self.pr["number"]);
        let mine_tip = format!(
            "Your own Claude session on this PR, in your folder of {repo}, started with that line"
        );
        json!({
            "prompt": prompt,
            "key": key,
            "copy": {"words": COPY_WORDS, "tip": COPY_TIP},
            "mine": {"words": MINE_WORDS, "tip": mine_tip},
        })
    }

    /// Move to Quiet, on a teammate's PR in Your turn, Ready or Author's turn: it stays in Quiet until you bring it back.
    pub(crate) fn quiet(&self) -> Value {
        match self.pr["quiet"] == "move" {
            true => json!({"do": "quiet-move", "words": "Move to Quiet", "tip": MOVE_TIP}),
            false => Value::Null,
        }
    }

    /// Back to Your turn, on the Quiet row of a PR held by hand.
    pub(crate) fn back(&self) -> Value {
        match self.pr["quiet"] == "back" {
            true => json!({"do": "quiet-back", "words": "Back to Your turn", "tip": BACK_TIP}),
            false => Value::Null,
        }
    }

    /// What a refusal of Review now depends on, as the page's `cardFacts`: while these stay, the card says why it did not
    /// start; a push, a pass or a new limit changes them, and the refusal goes.
    pub(crate) fn stamp(&self) -> String {
        let pr = self.pr;
        format!(
            "{} {} {} {} {}",
            text(&pr["turn"]),
            text(&pr["head"]),
            text(&pr["reason"]),
            truthy(&pr["queued"]),
            text(&pr["review"]["text"]),
        )
    }
}

#[cfg(test)]
#[path = "tests/reviewgo.rs"]
mod tests;
