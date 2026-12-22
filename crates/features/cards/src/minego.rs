use prw_types::AskFor;
use serde_json::{json, Value};

use crate::mineentry::{text, truthy};
use crate::minequeue::{hours_on, queued_review_starts};
use crate::reviewcard::Runs;
use crate::reviewgo::ReviewGo;

const NOW_TIP: &str = "A full private review of this PR now, in the background: the findings show here, nothing goes to GitHub";
const FIRST_TIP: &str = "Review this one next, ahead of your others in the queue";

pub(crate) struct MineGo;

impl MineGo {
    pub(crate) fn json(pr: &Value, answer: &Value, now: i64) -> Value {
        let go = ReviewGo::new(
            pr,
            answer,
            Runs {
                live: false,
                shown: false,
            },
            now,
        );
        let queued = &pr["queued"];
        let background = &answer["background"];
        let running = pr["background"]["phase"] == "reviewing";
        if truthy(&pr["ticketClaim"]) {
            return if running {
                Value::Null
            } else {
                Self::press("Review now", text(&pr["ticketClaim"]["hover"]), true)
            };
        }
        let in_line = truthy(queued) && !running;
        let pushing = in_line && truthy(&queued["pushes"]) && truthy(&queued["quietUntil"]);
        let by_itself = queued["why"] == "auto" && hours_on(answer);
        if in_line
            && !pushing
            && !ReviewGo::sent_ahead(queued)
            && queued_review_starts(pr, answer)
            && by_itself
            && !go.soon()
        {
            return Self::first();
        }
        if running || (in_line && !pushing && (ReviewGo::sent_ahead(queued) || by_itself)) {
            return Value::Null;
        }
        if go.active() {
            return if truthy(&pr["startsByItself"]) {
                Value::Null
            } else {
                let mut now = Self::press("Review now", NOW_TIP, false);
                now["asks"] = json!(!truthy(&pr["autoReview"]["on"]));
                now
            };
        }
        let why = match text(&background["why"]) {
            "" => "they are off",
            said => said,
        };
        Self::press(
            "Review now",
            &format!("Private reviews run in the background: {why}"),
            true,
        )
    }

    fn press(words: &str, tip: &str, off: bool) -> Value {
        json!({"do": "review-mine", "words": words, "tip": tip, "off": off, "asks": false, "askFor": AskFor::Full})
    }

    fn first() -> Value {
        let mut first = Self::press("Go first", FIRST_TIP, false);
        first["askFor"] = json!(AskFor::First);
        first
    }
}

#[cfg(test)]
#[path = "tests/minego.rs"]
mod tests;
