use prw_answers::background::ReviewSide;
use prw_answers::myprs::Go;
use prw_types::AskFor;
use serde_json::Value;

use crate::mineentry::{text, truthy};
use crate::minequeue::{hours_on, queued_review_starts, Workers};
use crate::pageheader::PageHeader;

const NOW_TIP: &str = "A full private review of this PR now, in the background: the findings show here, nothing goes to GitHub";
const FIRST_TIP: &str = "Review this one next, ahead of your others in the queue";

pub(crate) struct MineGo;

impl MineGo {
    fn sent_ahead(queued: &Value) -> bool {
        truthy(&queued["asked"]) && !truthy(&queued["placed"])
    }

    fn active(header: &PageHeader) -> bool {
        header.background.active || header.background.asks
    }

    fn soon(queued: &Value, header: &PageHeader) -> bool {
        let side = if truthy(&queued["private"]) {
            ReviewSide::Mine
        } else {
            ReviewSide::Prs
        };
        let watcher = &header.watcher;
        let free = Workers::of(header, side).free();
        truthy(&queued["place"])
            && Self::active(header)
            && watcher.off_since.is_none()
            && !watcher.manual
            && hours_on(header)
            && queued["place"].as_i64().unwrap_or(0) <= free
    }

    pub(crate) fn of(pr: &Value, header: &PageHeader, _now: i64) -> Option<Go> {
        let queued = &pr["queued"];
        let background = &header.background;
        let running = pr["background"]["phase"] == "reviewing";
        if truthy(&pr["ticketClaim"]) {
            return (!running)
                .then(|| Self::press("Review now", text(&pr["ticketClaim"]["hover"]), true));
        }
        let in_line = truthy(queued) && !running;
        let pushing = in_line && truthy(&queued["pushes"]) && truthy(&queued["quietUntil"]);
        let by_itself = queued["why"] == "auto" && hours_on(header);
        if in_line
            && !pushing
            && !Self::sent_ahead(queued)
            && queued_review_starts(pr, header)
            && by_itself
            && !Self::soon(queued, header)
        {
            return Some(Self::first());
        }
        if running || (in_line && !pushing && (Self::sent_ahead(queued) || by_itself)) {
            return None;
        }
        if Self::active(header) {
            return (!truthy(&pr["startsByItself"])).then(|| {
                let mut now = Self::press("Review now", NOW_TIP, false);
                now.asks = !truthy(&pr["autoReview"]["on"]);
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
