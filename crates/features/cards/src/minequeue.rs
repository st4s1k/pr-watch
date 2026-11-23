//! Where a queued PR of yours waits, in its card's words: "2nd · 2 workers, both busy", "starts next", "starts at
//! 09:00", "waits until you stop pushing · starts 16:07". The page says the same of the other queue, with "Queued · "
//! before it (`queueLineText` in dashboard/index.html): keep both alike.
use prw_core::clock;
use serde_json::Value;

use crate::mineentry::{list, said, text, truthy};

/// What a session that holds the review back is doing, as the card says it; a state not here is said as it is.
const BLOCKED: [(&str, &str); 4] = [
    ("working", "working"),
    ("waits_for_approval", "waits for approval"),
    ("waits_for_answer", "waits for your answer"),
    ("open_in_terminal", "open in a terminal"),
];

/// One entry's place in the My PRs queue, in the status it came with.
pub(crate) struct Queue<'a> {
    queued: &'a Value,
    answer: &'a Value,
    now: i64,
}

impl<'a> Queue<'a> {
    /// The place of an entry that waits in line; none for one whose review runs or that is not queued.
    pub(crate) fn of(pr: &'a Value, answer: &'a Value, now: i64) -> Option<Queue<'a>> {
        let waits = truthy(&pr["queued"]) && pr["background"]["phase"] != "reviewing";
        waits.then_some(Queue {
            queued: &pr["queued"],
            answer,
            now,
        })
    }

    /// Where it waits and what for. A limit holds every start, so it is said before a wait for your pushes.
    pub(crate) fn words(&self) -> String {
        let queued = self.queued;
        if self.pushing() && !self.limited() {
            return match self.by_hours() {
                true => self.at_hours(),
                false => self.quiet(),
            };
        }
        let place = queued["place"].as_i64().unwrap_or(0);
        let workers = Workers::of(self.answer, "mine");
        let said = if self.limited() {
            self.limit()
        } else if queued["why"] == "hours" {
            self.at_hours()
        } else if truthy(&queued["folderBusy"]) {
            let ahead = text(&queued["folderBusy"]).replacen('#', " #", 1);
            format!("after {ahead} (one at a time in its own folder)")
        } else if truthy(&queued["blockedBy"]) {
            self.blocked()
        } else if place > workers.free().max(1) {
            format!("{}{}", ordinal(place), workers.note())
        } else {
            "starts next".to_string()
        };
        match truthy(&queued["front"]) {
            true => format!("{said} · you sent it to the front"),
            false => said,
        }
    }

    /// It waits until you stop pushing, and the end of that wait is a time of day: the page's clock keeps it right.
    pub(crate) fn ticks(&self) -> Option<&'a str> {
        let until = text(&self.queued["quietUntil"]);
        (self.pushing() && !self.by_hours()).then_some(until)
    }

    /// Your pushes hold it back until a quiet moment.
    fn pushing(&self) -> bool {
        truthy(&self.queued["pushes"]) && truthy(&self.queued["quietUntil"])
    }

    /// Claude's plan limit or a Usage limit holds it.
    pub(crate) fn limited(&self) -> bool {
        truthy(&self.queued["planUntil"]) || truthy(&self.queued["usageWait"])
    }

    /// The review hours hold it: its own reason, or the watcher is outside them.
    fn by_hours(&self) -> bool {
        self.queued["why"] == "hours" || truthy(&self.answer["watcher"]["afterHours"])
    }

    fn at_hours(&self) -> String {
        format!("starts at {}", hours_start(self.answer))
    }

    /// Which limit holds it and until when.
    pub(crate) fn limit(&self) -> String {
        let (plan, usage) = (&self.queued["planUntil"], &self.queued["usageWait"]);
        if truthy(plan) {
            let about = said(plan, self.now);
            return format!("waits: your plan's limit · goes on about {about}");
        }
        let until = said(&usage["until"], self.now);
        format!("Waits: {} · {until}", text(&usage["limit"]))
    }

    /// The wait for a quiet moment: over, or until when. In Manual a Check now starts it.
    fn quiet(&self) -> String {
        let until = &self.queued["quietUntil"];
        let end = until.as_str().and_then(clock::parse);
        let over = end.is_some_and(|end| end <= self.now);
        let manual = self.answer["watcher"]["interval"].as_f64() == Some(0.0);
        let at = said(until, self.now);
        match (over, manual) {
            (true, _) => "starts next".to_string(),
            (false, true) => {
                format!("waits until you stop pushing · starts at a Check now from {at}")
            }
            (false, false) => format!("waits until you stop pushing · starts {at}"),
        }
    }

    /// A session of the PR that the review cannot close.
    fn blocked(&self) -> String {
        let by = &self.queued["blockedBy"];
        let state = text(&by["state"]);
        let doing = BLOCKED
            .iter()
            .find(|(name, _)| *name == state)
            .map_or(state, |(_, doing)| doing);
        let heard = said(&by["at"], self.now);
        format!(
            "Review waits for {} to close ({doing}, last heard {heard})",
            text(&by["session"])
        )
    }
}

/// The workers of one review queue (`mine` or `prs`): how many it has at once and how many of them a pass takes now. The My
/// PRs queue's words and a PR of someone else's queued line both say them.
pub(crate) struct Workers {
    most: i64,
    busy: i64,
}

impl Workers {
    /// The workers of `queue` in the status `answer`: one when it names no number.
    pub(crate) fn of(answer: &Value, queue: &str) -> Workers {
        let background = &answer["background"];
        let most = background["atOnce"][queue].as_i64().filter(|n| *n != 0);
        let busy = list(&background["runs"][queue]).len() as i64;
        Workers {
            most: most.unwrap_or(1),
            busy,
        }
    }

    /// How many workers the queue has at once.
    pub(crate) fn most(&self) -> i64 {
        self.most
    }

    /// How many of them a pass takes now.
    pub(crate) fn busy(&self) -> i64 {
        self.busy
    }

    /// The workers no pass takes.
    pub(crate) fn free(&self) -> i64 {
        self.most - self.busy
    }

    /// " · 2 workers, both busy": said only of a queue with several workers and one of them busy.
    pub(crate) fn note(&self) -> String {
        let (most, busy) = (self.most, self.busy);
        if most < 2 || busy == 0 {
            return String::new();
        }
        let taken = match (busy >= most, most) {
            (true, 2) => "both busy".to_string(),
            (true, _) => "all busy".to_string(),
            (false, _) => format!("{busy} busy"),
        };
        format!(" · {most} workers, {taken}")
    }
}

/// The review hours are on (they are unless the status says they are off): the one reader, which a card's Review now and a
/// queue row's wait for the hours both ask.
pub(crate) fn hours_on(answer: &Value) -> bool {
    answer["autoReview"]["hours"]["active"] != false
}

/// When the review hours start, as the cards say it: the time the status gives, else "the start of the hours". The My PRs
/// queue and PR reviews' card notes both say it.
pub(crate) fn hours_start(answer: &Value) -> &str {
    match text(&answer["autoReview"]["hours"]["from"]) {
        "" => "the start of the hours",
        from => from,
    }
}

/// "1st", "2nd", "3rd", "11th": a place in line.
pub(crate) fn ordinal(place: i64) -> String {
    let end = match (place % 100, place % 10) {
        (11..=13, _) => "th",
        (_, 1) => "st",
        (_, 2) => "nd",
        (_, 3) => "rd",
        _ => "th",
    };
    format!("{place}{end}")
}
