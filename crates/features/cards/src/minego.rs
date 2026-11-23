//! What a card of your own PR offers to start its private review: Review now, Go first while it waits for a worker, and
//! Review now cut off with the words that say why when private reviews do not run. A review that runs offers none here:
//! its presses are `ReviewRun`'s. The page works the same out in `mineButton` of `dashboard/index.html`; the window only
//! draws what is here.
use serde_json::{json, Value};

use crate::mineentry::{text, truthy};
use crate::minequeue::hours_on;
use crate::reviewcard::Runs;
use crate::reviewgo::ReviewGo;

const NOW_TIP: &str = "A full private review of this PR now, in the background: the findings show here, nothing goes to GitHub";
const FIRST_TIP: &str = "Review this one next, ahead of your others in the queue";

/// The one review button of a card of your own PR.
pub(crate) struct MineGo;

impl MineGo {
    /// The press of the card's review button: `{do, words, tip, off}`, or null when the card offers none. `off` says it
    /// cannot be pressed.
    ///
    /// - Go first while it is in line, ordered by itself, the hours are on and no free worker takes it at once;
    /// - nothing while it runs, or while it waits in line for your pushes or because you sent it ahead;
    /// - Review now while the background starts reviews (or asks first) and the check does not start this one by itself;
    /// - Review now, off, with the reason when the background does not run reviews.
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
        let in_line = truthy(queued) && !running;
        let pushing = in_line && truthy(&queued["pushes"]) && truthy(&queued["quietUntil"]);
        let by_itself = queued["why"] == "auto" && hours_on(answer);
        if in_line
            && !pushing
            && !ReviewGo::sent_ahead(queued)
            && truthy(&background["active"])
            && by_itself
            && !go.soon()
        {
            return Self::press("Go first", FIRST_TIP, false);
        }
        if running || (in_line && !pushing && (ReviewGo::sent_ahead(queued) || by_itself)) {
            return Value::Null;
        }
        if go.active() {
            return match truthy(&pr["startsByItself"]) {
                true => Value::Null,
                false => Self::press("Review now", NOW_TIP, false),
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
        json!({"do": "review-mine", "words": words, "tip": tip, "off": off})
    }
}

#[cfg(test)]
#[path = "tests/minego.rs"]
mod tests;
