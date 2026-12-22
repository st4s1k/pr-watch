use prw_answers::reviews::{CardGo, CardPress, CardTone, Held, QueuedLine, Said};
use prw_types::AskFor;
use serde_json::Value;

use crate::mineentry::{list, text, truthy};
use crate::minequeue::{hours_on, ordinal, Queue, Workers};
use crate::reviewcard::{Runs, COMMENTS_WHY};
use crate::reviewqueue::Short;

const NOW_TIP: &str = "A full review of this PR in the background now: it goes ahead of the PRs that only came in, after the ones you pressed before, and starts at once when no other review runs";
const NONE_TIP: &str = "Comments only: no approval, no change request";
const QUEUED_TIP: &str = "Queued for a background review: Open blockers below says when it starts";
const FIRST_TIP: &str = "Review this one next, ahead of the others in the queue";
const COPY_WORDS: &str = "Copy as prompt";
const COPY_TIP: &str = "The line that starts this review in a session of yours, to paste there";
const MINE_WORDS: &str = "Open in my session";
const STARTING: &str = "Review starting…";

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

    pub(crate) fn asked(&self) -> bool {
        let queued = &self.pr["queued"];
        Self::sent_ahead(queued)
            && !truthy(&queued["quietUntil"])
            && self.active()
            && !self.runs.live
    }

    pub(crate) fn sent_ahead(queued: &Value) -> bool {
        truthy(&queued["asked"]) && !truthy(&queued["placed"])
    }

    pub(crate) fn active(&self) -> bool {
        let background = &self.answer["background"];
        truthy(&background["active"]) || truthy(&background["asks"])
    }

    pub(crate) fn go(&self) -> Option<CardGo> {
        if self.asked() {
            return Some(Self::press("Queued", QUEUED_TIP, true));
        }
        let queued = &self.pr["queued"];
        if self.runs.live || truthy(&self.pr["claim"]) || !self.active() {
            return None;
        }
        let in_line = truthy(queued)
            && !Self::sent_ahead(queued)
            && !truthy(&queued["quietUntil"])
            && queued["why"] == "auto"
            && hours_on(self.answer);
        let waits_less = !truthy(queued)
            || Short::of(queued).is_some()
            || truthy(&queued["quietUntil"])
            || (!in_line && !Self::sent_ahead(queued));
        if waits_less {
            let mut now = Self::press("Review now", &self.now_tip(), false);
            now.asks = !truthy(&self.pr["autoReview"]["on"]);
            return Some(now);
        }
        if in_line && !self.soon() {
            return Some(Self::first());
        }
        None
    }

    fn press(words: &str, tip: &str, off: bool) -> CardGo {
        CardGo {
            does: "review-now".into(),
            words: words.into(),
            tip: tip.into(),
            off,
            asks: false,
            ask_for: AskFor::Full,
        }
    }

    fn first() -> CardGo {
        CardGo {
            ask_for: AskFor::First,
            ..Self::press("Go first", FIRST_TIP, false)
        }
    }

    pub(crate) fn resume(&self) -> Option<CardGo> {
        let stopped = text(&self.pr["stopped"]);
        if stopped.is_empty() || self.runs.live || truthy(&self.pr["queued"]) || !self.active() {
            return None;
        }
        let tip = if stopped == text(&self.pr["head"]) {
            "Resume in the same conversation while this head is unchanged"
        } else {
            "The PR has a new head: Resume starts a fresh pass"
        };
        Some(CardGo {
            does: "review-resume".into(),
            words: "Resume".into(),
            tip: tip.into(),
            ..CardGo::default()
        })
    }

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

    pub(crate) fn soon(&self) -> bool {
        let (queued, answer) = (&self.pr["queued"], self.answer);
        let background = &answer["background"];
        let watcher = &answer["watcher"];
        let free = Workers::of(answer, Self::queue_of(queued)).free();
        truthy(&queued["place"])
            && self.active()
            && !truthy(&background["failing"])
            && !truthy(&watcher["off"])
            && !truthy(&watcher["manual"])
            && hours_on(self.answer)
            && queued["place"].as_i64().unwrap_or(0) <= free
    }

    fn queue_of(queued: &Value) -> &'static str {
        if truthy(&queued["private"]) {
            "mine"
        } else {
            "prs"
        }
    }

    pub(crate) fn queued(&self) -> Option<QueuedLine> {
        if !self.asked() {
            return None;
        }
        let words = self.waits();
        let spin = words.is_none();
        Some(QueuedLine {
            words: words.unwrap_or_else(|| STARTING.to_string()),
            spin,
            held: Self::held(self.pr),
        })
    }

    fn waits(&self) -> Option<String> {
        let (pr, queued) = (self.pr, &self.pr["queued"]);
        let queue = Self::queue_of(queued);
        let workers = Workers::of(self.answer, queue);
        let running = self.running(queue);
        let limit = Queue::of(pr, self.answer, self.now).filter(Queue::limited);
        let place = queued["place"].as_i64().unwrap_or(0);
        let words = if let Some(limit) = limit {
            limit.limit()
        } else if let Some(why) = self.stuck(running.len()) {
            format!("can't start yet: {why}")
        } else {
            let ahead = self.ahead(place, workers.free(), running);
            let note = workers.note();
            let first = Self::place_words(place);
            let manual = truthy(&self.answer["watcher"]["manual"]);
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

    fn place_words(place: i64) -> String {
        if place > 1 {
            format!("{} · ", ordinal(place))
        } else {
            String::new()
        }
    }

    fn running(&self, queue: &str) -> Vec<String> {
        let background = &self.answer["background"];
        let runs = &background["runs"][queue];
        let keys = if runs.is_array() {
            list(runs)
        } else {
            list(&background["running"])
        };
        keys.iter().map(|key| Self::spaced(text(key))).collect()
    }

    fn spaced(key: &str) -> String {
        key.replacen('#', " #", 1)
    }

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

    pub(crate) fn held(pr: &Value) -> Option<Held> {
        let prompt = text(&pr["queued"]["usageWait"]["prompt"]);
        if prompt.is_empty() {
            return None;
        }
        let repo = text(&pr["repo"]);
        let key = format!("{repo}#{}", pr["number"]);
        let mine_tip = format!(
            "Your own session on this PR, in your folder of {repo}, started with that line"
        );
        Some(Held {
            prompt: prompt.to_string(),
            key,
            copy: Said {
                words: COPY_WORDS.into(),
                tone: CardTone::Muted,
                tip: COPY_TIP.into(),
            },
            mine: Said {
                words: MINE_WORDS.into(),
                tone: CardTone::Muted,
                tip: mine_tip,
            },
        })
    }

    pub(crate) fn quiet(&self) -> Option<CardPress> {
        truthy(&self.pr["move"]).then(|| CardPress {
            does: "quiet-move".into(),
            words: "Move to Not reviewed".into(),
            tip: "Move this PR to Not reviewed. It stays there until GitHub asks you again.".into(),
        })
    }

    pub(crate) fn stamp(&self) -> String {
        let pr = self.pr;
        format!(
            "{} {} {} {} {}",
            text(&pr["section"]),
            text(&pr["tag"]["words"]),
            text(&pr["head"]),
            text(&pr["reason"]),
            truthy(&pr["queued"]),
        )
    }
}

#[cfg(test)]
#[path = "tests/reviewgo.rs"]
mod tests;
