use prw_answers::reviews::{
    CardTone, Checks, PassState, ReviewRow as ReviewRowAnswer, RowKind, RunTone, Said,
};
use prw_types::{clock, PrNumber};
use serde_json::Value;

use crate::mineentry::{text, truthy};
use crate::minestate::MineState;
use crate::pageheader::PageHeader;
use crate::reviewcard::{ReviewCard, Runs};

struct Running {
    words: String,
    tone: RunTone,
    at: Option<String>,
}

pub(crate) struct ReviewRow<'a> {
    pr: &'a Value,
    band: &'a str,
    now: i64,
}

impl<'a> ReviewRow<'a> {
    pub(crate) fn of(
        pr: &'a Value,
        band: &'a str,
        header: &'a PageHeader,
        cards: &'a Value,
        now: i64,
    ) -> ReviewRowAnswer {
        ReviewRow { pr, band, now }.typed(header, cards)
    }

    fn typed(&self, header: &PageHeader, cards: &Value) -> ReviewRowAnswer {
        let pr = self.pr;
        let (words, tone, at, old) = if self.running() {
            let run = self.lock();
            (run.words, run.tone, run.at, false)
        } else {
            let moved = self.moved();
            let old = moved.is_some_and(|(_, secs)| self.now - secs > clock::AGE_OLD);
            let at = moved.map(|(at, _)| at.to_string());
            (text(&pr["reason"]).to_string(), RunTone::Calm, at, old)
        };
        ReviewRowAnswer {
            key: format!("{}#{}", text(&pr["repo"]), pr["number"]),
            repo: text(&pr["repo"]).to_string(),
            number: PrNumber::new(pr["number"].as_u64().unwrap_or(0)),
            title: text(&pr["title"]).to_string(),
            url: text(&pr["url"]).to_string(),
            author: text(&pr["author"]).to_string(),
            author_name: text(&pr["authorName"]).to_string(),
            lines: pr["lines"].as_u64().and_then(|n| u32::try_from(n).ok()),
            mark: self.mark(),
            words,
            tone,
            at,
            old,
            last_read: crate::github::last_read(&pr["lastRead"], self.now),
            checks: self.checks(),
            pass: self.pass(),
            tag: self.tag(),
            needs_you: Some(truthy(&self.pr["needsYou"])),
            card: ReviewCard::of(pr, header, cards, self.band, self.runs(), self.now),
        }
    }

    fn pass(&self) -> Option<PassState> {
        let pass = &self.pr["pass"];
        pass.is_object().then(|| PassState {
            state: text(&pass["state"]).to_string(),
            since: pass["since"].as_i64().unwrap_or(0),
        })
    }

    fn tag(&self) -> Option<Said> {
        let tag = &self.pr["tag"];
        tag.is_object().then(|| Said {
            words: text(&tag["words"]).to_string(),
            tone: CardTone::of(text(&tag["tone"])),
            tip: text(&tag["tip"]).to_string(),
        })
    }

    fn tag_words(&self) -> &str {
        text(&self.pr["tag"]["words"])
    }

    fn runs_now(&self) -> bool {
        truthy(&self.pr["liveLock"]) || self.pr["background"]["phase"] == "reviewing"
    }

    fn running(&self) -> bool {
        matches!(self.tag_words(), "Reviewing" | "Asks you")
            || (self.band == "not_reviewed" && self.runs_now())
    }

    fn runs(&self) -> Runs {
        Runs {
            live: self.runs_now(),
            shown: self.running(),
        }
    }

    fn mark(&self) -> RowKind {
        match self.tag_words() {
            "Stopped" => RowKind::Fix,
            "Asks you" | "Ready to approve" => RowKind::You,
            "Reviewing" => RowKind::Run,
            "Changes asked" if self.fix() => RowKind::Fix,
            "" if self.band == "review_requested" => RowKind::You,
            _ if truthy(&self.pr["needsYou"]) => RowKind::You,
            _ if self.running() => RowKind::Run,
            _ => RowKind::Idle,
        }
    }

    fn fix(&self) -> bool {
        let pr = self.pr;
        pr["ci"]["state"] == "red"
            || truthy(&pr["behindMain"]["conflicts"])
            || pr["reviewDecision"] == "CHANGES_REQUESTED"
            || pr["staleMain"]["state"] == "red"
    }

    fn checks(&self) -> Checks {
        match text(&self.pr["ci"]["state"]) {
            "green" => Checks::Green,
            "red" => Checks::Red,
            _ => Checks::None,
        }
    }

    fn moved(&self) -> Option<(&'a str, i64)> {
        let at = text(&self.pr["activeAt"]);
        clock::parse(at).map(|secs| (at, secs))
    }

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
            RunTone::Paused
        } else if asking {
            RunTone::Slow
        } else if !locked {
            RunTone::Calm
        } else if quiet >= clock::LOCK_STUCK {
            RunTone::Stuck
        } else if quiet >= clock::LOCK_SLOW {
            RunTone::Slow
        } else {
            RunTone::Calm
        };
        let words = match (held, tone) {
            (Some(held), _) => held,
            (None, RunTone::Stuck) => format!("Lock stuck: no update for {}", clock::span(quiet)),
            (None, RunTone::Slow) if !asking => {
                format!("Reviewing · no update {}", clock::span(quiet))
            }
            (None, _) => self.while_it_runs(asking),
        };
        Running {
            words,
            tone,
            at: changed.map(str::to_string),
        }
    }

    fn while_it_runs(&self, asking: bool) -> String {
        let lock = &self.pr["lock"];
        if let (Some(step), Some(of)) = (
            lock["step"].as_u64().filter(|s| *s > 0),
            lock["of"].as_u64().filter(|o| *o > 0),
        ) {
            let detail = text(&lock["detail"]);
            let name = text(&lock["name"]);
            let what = if !asking && !detail.is_empty() {
                detail
            } else {
                name
            };
            if !what.is_empty() {
                return format!("Step {step} of {of} · {what}");
            }
        }
        if truthy(&self.pr["lock"]["step"]) || truthy(&self.pr["liveLock"]) {
            "Reviewing".to_string()
        } else if asking {
            "May be waiting for your answer".to_string()
        } else {
            "Starting in the background".to_string()
        }
    }
}

#[cfg(test)]
#[path = "tests/reviewrow.rs"]
mod tests;
