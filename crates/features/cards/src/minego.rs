use prw_answers::background::ReviewSide;
use prw_answers::myprs::Go;
use prw_answers::reviewnote::QueuedNote;
use prw_types::AskFor;

use crate::minequeue::{hours_on, queued_review_starts, Workers};
use crate::owncard::OwnCard;
use crate::pageheader::PageHeader;

const NOW_TIP: &str = "A full private review of this PR now, in the background: the findings show here, nothing goes to GitHub";
const FIRST_TIP: &str = "Review this one next, ahead of your others in the queue";

pub(crate) struct MineGo;

impl MineGo {
    fn sent_ahead(queued: &QueuedNote) -> bool {
        queued.flags.asked && !queued.flags.placed
    }

    fn active(header: &PageHeader) -> bool {
        header.background.active || header.background.asks
    }

    fn soon(queued: &QueuedNote, header: &PageHeader) -> bool {
        let side = if queued.wait.private {
            ReviewSide::Mine
        } else {
            ReviewSide::Prs
        };
        let watcher = &header.watcher;
        let free = Workers::of(header, side).free();
        queued.place.is_some_and(|place| place > 0 && place <= free)
            && Self::active(header)
            && watcher.off_since.is_none()
            && !watcher.manual
            && hours_on(header)
    }

    pub(crate) fn of(pr: &OwnCard, header: &PageHeader, _now: i64) -> Option<Go> {
        let queued = pr.note.queued.as_ref();
        let background = &header.background;
        let running = pr.reviewing();
        if let Some(claim) = &pr.ticket_claim {
            return (!running).then(|| Self::press("Review now", &claim.hover, true));
        }
        let in_line = queued.is_some() && !running;
        let pushing = in_line
            && queued.is_some_and(|q| {
                q.wait.pushes == Some(true)
                    && q.quiet_until
                        .as_deref()
                        .is_some_and(|until| !until.is_empty())
            });
        let by_itself = queued.is_some_and(|q| q.why == "auto") && hours_on(header);
        let usage_gated = queued.is_some_and(|q| q.usage_wait.is_some());
        if let Some(q) = queued.filter(|_| in_line) {
            if !pushing
                && !Self::sent_ahead(q)
                && q.usage_wait.is_none()
                && queued_review_starts(pr, header)
                && by_itself
                && !Self::soon(q, header)
            {
                return Some(Self::first());
            }
            if running || (!pushing && q.usage_wait.is_none() && (Self::sent_ahead(q) || by_itself))
            {
                return None;
            }
        } else if running {
            return None;
        }
        if Self::active(header) {
            return (!pr.starts_by_itself || usage_gated).then(|| {
                let mut now = Self::press("Review now", NOW_TIP, false);
                now.asks = !pr.auto_review.as_ref().is_some_and(|auto| auto.on);
                now
            });
        }
        let why = background
            .why
            .as_deref()
            .filter(|said| !said.is_empty())
            .unwrap_or("they are off");
        Some(Self::press(
            "Review now",
            &format!("Private reviews run in the background: {why}"),
            true,
        ))
    }

    fn press(words: &str, tip: &str, off: bool) -> Go {
        Go {
            word: "review-mine".into(),
            words: words.into(),
            tip: tip.into(),
            off,
            asks: false,
            ask_for: AskFor::Full,
        }
    }

    fn first() -> Go {
        let mut first = Self::press("Go first", FIRST_TIP, false);
        first.ask_for = AskFor::First;
        first
    }
}

#[cfg(test)]
#[path = "tests/minego.rs"]
mod tests;
