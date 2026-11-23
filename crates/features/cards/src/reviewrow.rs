//! One PR of someone else as a row of its band on PR reviews: what it is, whose move it is, how long it has waited and the
//! state's words. The page works the same out in `prRow.mark`, `cardOf` and `lockHtml` of `dashboard/index.html`; the
//! window only draws what is here.
use prw_core::clock;
use serde_json::{json, Value};

use crate::mineentry::{text, truthy};
use crate::minestate::MineState;
use crate::reviewcard::{ReviewCard, Runs};
use crate::reviewgo::ReviewGo;

/// The words of a review that runs, how quiet its lock is and since when.
struct Running {
    words: String,
    tone: &'static str,
    at: Option<String>,
}

/// A PR of someone else in a review band.
pub(crate) struct ReviewRow<'a> {
    pr: &'a Value,
    band: &'a str,
    now: i64,
}

impl<'a> ReviewRow<'a> {
    /// The row of `pr` in `band` (its turn), as the window draws it: `key`, `repo`, `number`, `title`, `url`, `author`,
    /// `authorName`, `lines`, the `mark` (`you`, `run`, `fix` or `idle`), the state's `words` and their `tone` (`slow`,
    /// `stuck`, `paused` or empty), `at` (when it last moved, null when unknown and on a Quiet row), `old` and the
    /// `checks` mark (`green`, `red` or empty), its `card` (`ReviewCard`, null on a Quiet row) and, on a Quiet row of a PR
    /// held by hand, `back` (Back to Your turn, `ReviewGo::back`, else null).
    pub(crate) fn of(pr: &'a Value, band: &'a str, answer: &'a Value, now: i64) -> Value {
        ReviewRow { pr, band, now }.json(answer)
    }

    fn json(&self, answer: &Value) -> Value {
        let pr = self.pr;
        let (words, tone, at, old) = if self.running() {
            let run = self.lock();
            (run.words, run.tone, run.at, false)
        } else {
            let moved = self.moved().filter(|_| !self.quiet());
            let old = moved.is_some_and(|(_, secs)| self.now - secs > clock::AGE_OLD);
            let at = moved.map(|(at, _)| at.to_string());
            (text(&pr["reason"]).to_string(), "", at, old)
        };
        json!({
            "key": format!("{}#{}", text(&pr["repo"]), pr["number"]),
            "repo": pr["repo"], "number": pr["number"], "title": pr["title"], "url": pr["url"],
            "author": pr["author"], "authorName": pr["authorName"], "lines": pr["lines"],
            "mark": self.mark(), "words": words, "tone": tone, "at": at, "old": old,
            "checks": self.checks(),
            "card": ReviewCard::of(pr, answer, self.band, self.runs(), self.now),
            "back": self.back(answer),
        })
    }

    /// Back to Your turn: the Quiet row of a PR held by hand offers it, no other row does.
    fn back(&self, answer: &Value) -> Value {
        match self.quiet() {
            true => ReviewGo::new(self.pr, answer, self.runs(), self.now).back(),
            false => Value::Null,
        }
    }

    /// A lock or a pass of this Mac is reviewing it, whatever band it is in: the one owner of that rule, as `runs` hands it
    /// to the card.
    fn runs_now(&self) -> bool {
        truthy(&self.pr["liveLock"]) || self.pr["background"]["phase"] == "reviewing"
    }

    /// The row shows a review that runs: its band is Reviewing now, or Not reviewed while a pass reads it.
    fn running(&self) -> bool {
        self.band == "reviewing" || self.band == "skipped" && self.runs_now()
    }

    /// What the card is told of the review that runs.
    fn runs(&self) -> Runs {
        Runs {
            live: self.runs_now(),
            shown: self.running(),
        }
    }

    /// Whose move it is, as a mark: you, a review that runs, the author with something to fix, or nobody's now.
    fn mark(&self) -> &'static str {
        if self.running() {
            return "run";
        }
        match self.band {
            "me" | "ready" => "you",
            "author" if self.fix() => "fix",
            _ => "idle",
        }
    }

    /// The author has something to fix: red checks, a conflict, a change request or a red Stale main.
    fn fix(&self) -> bool {
        let pr = self.pr;
        pr["ci"]["state"] == "red"
            || truthy(&pr["behindMain"]["conflicts"])
            || pr["reviewDecision"] == "CHANGES_REQUESTED"
            || pr["staleMain"]["state"] == "red"
    }

    /// The checks mark after the title: green or red; none while they run or when there are none.
    fn checks(&self) -> &'static str {
        match text(&self.pr["ci"]["state"]) {
            "green" => "green",
            "red" => "red",
            _ => "",
        }
    }

    /// It is a Quiet row (approved or a draft): the page's `quietRow` draws no time on it, as the PR may sit there for days.
    fn quiet(&self) -> bool {
        self.band == "done"
    }

    /// When it last moved, as the card keeps it and in seconds; none when unknown.
    fn moved(&self) -> Option<(&'a str, i64)> {
        let at = text(&self.pr["activeAt"]);
        clock::parse(at).map(|secs| (at, secs))
    }

    /// What a review that runs says, and since when: the last move of its lock, else its start. A lock quiet for
    /// `LOCK_SLOW` seconds is slow and for `LOCK_STUCK` stuck, one held by Pause is paused, and a pass with no lock yet is
    /// never stuck (it is slow only while it may wait for your answer).
    fn lock(&self) -> Running {
        let (lock, background) = (&self.pr["lock"], &self.pr["background"]);
        let some = |at: &'a str| Some(at).filter(|at| !at.is_empty());
        let changed = some(text(&lock["changedAt"])).or(some(text(&background["startedAt"])));
        let quiet = changed
            .and_then(clock::parse)
            .map_or(0, |at| (self.now - at).max(0));
        let locked = truthy(&lock["changedAt"]);
        let asking = !locked && truthy(&background["asking"]);
        let held = MineState::held_word(background);
        let tone = if held.is_some() {
            "paused"
        } else if asking {
            "slow"
        } else if !locked {
            ""
        } else if quiet >= clock::LOCK_STUCK {
            "stuck"
        } else if quiet >= clock::LOCK_SLOW {
            "slow"
        } else {
            ""
        };
        let words = match (held, tone) {
            (Some(held), _) => held,
            (None, "stuck") => format!("Lock stuck: no update for {}", clock::span(quiet)),
            (None, "slow") if !asking => format!("Reviewing · no update {}", clock::span(quiet)),
            (None, _) => self.while_it_runs(asking),
        };
        Running {
            words,
            tone,
            at: changed.map(str::to_string),
        }
    }

    /// What a review that is not slow says: it reviews, it holds the lock, it may wait for you or it starts.
    fn while_it_runs(&self, asking: bool) -> String {
        let words = if truthy(&self.pr["lock"]["step"]) {
            "Reviewing"
        } else if truthy(&self.pr["liveLock"]) {
            "Reviewing now"
        } else if asking {
            "May be waiting for your answer"
        } else {
            "Starting in the background"
        };
        words.to_string()
    }
}

#[cfg(test)]
#[path = "tests/reviewrow.rs"]
mod tests;
