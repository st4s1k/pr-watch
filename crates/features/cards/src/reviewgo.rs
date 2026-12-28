use prw_answers::background::ReviewSide;
use prw_answers::reviewnote::QueuedNote;
use prw_answers::reviews::{CardGo, CardPress, CardTone, Held, QueuedLine, Said};
use prw_types::{AskFor, PrNumber};

use crate::minequeue::{hours_on, ordinal, TypedQueue, Workers};
use crate::pageheader::PageHeader;
use crate::reviewcard::{Runs, COMMENTS_WHY};
use crate::reviewqueue::Short;
use crate::teammate::{RepoState, TeammateCard};

const NOW_TIP: &str = "A full review of this PR in the background now: it goes ahead of the PRs that only came in, after the ones you pressed before, and starts at once when no other review runs";
const NONE_TIP: &str = "Comments only: no approval, no change request";
const QUEUED_TIP: &str = "Queued for a background review: Open blockers below says when it starts";
const FIRST_TIP: &str = "Review this one next, ahead of the others in the queue";
const COPY_WORDS: &str = "Copy as prompt";
const COPY_TIP: &str = "The line that starts this review in a session of yours, to paste there";
const MINE_WORDS: &str = "Open in my session";
const STARTING: &str = "Review starting…";

pub(crate) struct ReviewGo<'a> {
    pr: &'a TeammateCard,
    header: &'a PageHeader,
    repos: &'a [RepoState],
    runs: Runs,
    now: i64,
}

impl<'a> ReviewGo<'a> {
    pub(crate) fn new(
        pr: &'a TeammateCard,
        header: &'a PageHeader,
        repos: &'a [RepoState],
        runs: Runs,
        now: i64,
    ) -> Self {
        ReviewGo {
            pr,
            header,
            repos,
            runs,
            now,
        }
    }

    pub(crate) fn asked(&self) -> bool {
        let Some(queued) = self.pr.note.queued.as_ref() else {
            return false;
        };
        Self::sent_ahead(queued) && !Self::has_quiet(queued) && self.active() && !self.runs.live
    }

    pub(crate) fn sent_ahead(queued: &QueuedNote) -> bool {
        queued.flags.asked && !queued.flags.placed
    }

    fn has_quiet(queued: &QueuedNote) -> bool {
        queued
            .quiet_until
            .as_deref()
            .is_some_and(|at| !at.is_empty())
    }

    pub(crate) fn active(&self) -> bool {
        let background = &self.header.background;
        background.active || background.asks
    }

    pub(crate) fn go(&self) -> Option<CardGo> {
        if self.asked() {
            return Some(Self::press("Queued", QUEUED_TIP, true));
        }
        if self.runs.live || !self.active() {
            return None;
        }
        let queued = self.pr.note.queued.as_ref();
        let in_line = queued.is_some_and(|queued| {
            !Self::sent_ahead(queued)
                && !Self::has_quiet(queued)
                && queued.usage_wait.is_none()
                && queued.why == "auto"
                && hours_on(self.header)
        });
        let waits_less = queued.is_none_or(|queued| {
            Short::of_queued(queued).is_some()
                || Self::has_quiet(queued)
                || (!in_line && !Self::sent_ahead(queued))
        });
        if waits_less {
            let mut now = Self::press("Review now", &self.now_tip(), false);
            now.asks = !self.pr.auto_review.as_ref().is_some_and(|auto| auto.on);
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
        let stopped = self.pr.stopped.as_deref().filter(|s| !s.is_empty())?;
        if self.runs.live || self.pr.note.queued.is_some() || !self.active() {
            return None;
        }
        let tip = if stopped == self.pr.head {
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
        if self.pr.level == "none" {
            NONE_TIP.to_string()
        } else if self.pr.level == "comments" {
            format!(
                "{NOW_TIP}. Comments only ({}){COMMENTS_WHY}",
                self.pr.level_why
            )
        } else {
            NOW_TIP.to_string()
        }
    }

    pub(crate) fn soon(&self) -> bool {
        let Some(queued) = self.pr.note.queued.as_ref() else {
            return false;
        };
        let header = self.header;
        let watcher = &header.watcher;
        let free = Workers::of(header, Self::queue_of(queued)).free();
        let place = queued.place.unwrap_or(0);
        place > 0
            && self.active()
            && watcher.off_since.is_none()
            && !watcher.manual
            && hours_on(header)
            && place <= free
    }

    fn queue_of(queued: &QueuedNote) -> ReviewSide {
        if queued.wait.private {
            ReviewSide::Mine
        } else {
            ReviewSide::Prs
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
            held: Self::held_for(&self.pr.repo, self.pr.number, self.pr.note.queued.as_ref()),
        })
    }

    fn waits(&self) -> Option<String> {
        let queued = self.pr.note.queued.as_ref()?;
        let queue = Self::queue_of(queued);
        let workers = Workers::of(self.header, queue);
        let running = self.running(queue);
        let limit =
            TypedQueue::of(Some(queued), self.pr.reviewing(), self.now).filter(TypedQueue::limited);
        let place = queued.place.unwrap_or(0);
        let words = if let Some(limit) = limit {
            limit.limit()
        } else {
            let ahead = self.ahead(place, workers.free(), running);
            let note = workers.note();
            let first = Self::place_words(place);
            let manual = self.header.watcher.manual;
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

    fn running(&self, side: ReviewSide) -> Vec<String> {
        let background = &self.header.background;
        let runs = background.runs.for_side(side);
        let keys = if !runs.is_empty()
            || !background.runs.prs.is_empty()
            || !background.runs.mine.is_empty()
        {
            runs
        } else {
            &background.running
        };
        keys.iter().map(|key| Self::spaced(key)).collect()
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
        self.repos
            .iter()
            .flat_map(|repo| &repo.prs)
            .filter(|other| {
                other
                    .note
                    .queued
                    .as_ref()
                    .is_some_and(|queued| !queued.wait.private && queued.place == Some(place - 1))
            })
            .map(|other| format!("{} #{}", other.repo, other.number))
            .collect()
    }

    pub(crate) fn held_for(
        repo: &str,
        number: PrNumber,
        queued: Option<&QueuedNote>,
    ) -> Option<Held> {
        let prompt = queued?
            .usage_wait
            .as_ref()
            .map(|wait| wait.prompt.as_str())
            .filter(|prompt| !prompt.is_empty())?;
        let key = format!("{repo}#{number}");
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
        self.pr.can_move.then(|| CardPress {
            does: "quiet-move".into(),
            words: "Move to Not reviewed".into(),
            tip: "Move this PR to Not reviewed. It stays there until GitHub asks you again.".into(),
        })
    }

    pub(crate) fn stamp(&self) -> String {
        let pr = self.pr;
        format!(
            "{} {} {} {} {}",
            pr.section.id(),
            pr.tag.map_or("", crate::tag::Tag::words),
            pr.head,
            pr.reason,
            pr.note.queued.is_some(),
        )
    }
}

#[cfg(test)]
#[path = "tests/reviewgo.rs"]
mod tests;
