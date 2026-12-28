use prw_answers::background::ReviewSide;
use prw_answers::reviewnote::{BlockedByNote, QueuedNote};
use prw_types::clock;

use crate::mineentry::said_str;
use crate::owncard::OwnCard;
use crate::pageheader::PageHeader;

const BLOCKED: [(&str, &str); 4] = [
    ("working", "working"),
    ("waits_for_approval", "waits for approval"),
    ("waits_for_answer", "waits for your answer"),
    ("open_in_terminal", "open in a terminal"),
];

pub(crate) struct Queue<'a> {
    queued: &'a QueuedNote,
    header: &'a PageHeader,
    now: i64,
}

impl<'a> Queue<'a> {
    pub(crate) fn of(pr: &'a OwnCard, header: &'a PageHeader, now: i64) -> Option<Queue<'a>> {
        let queued = pr.note.queued.as_ref().filter(|_| !pr.reviewing())?;
        Some(Queue {
            queued,
            header,
            now,
        })
    }

    pub(crate) fn words(&self) -> String {
        let queued = self.queued;
        if self.pushing() && !self.limited() {
            return if self.by_hours() {
                self.at_hours()
            } else {
                self.quiet()
            };
        }
        let place = queued.place.unwrap_or(0);
        let workers = Workers::of(self.header, ReviewSide::Mine);
        if self.limited() {
            self.limit()
        } else if queued.why == "hours" {
            self.at_hours()
        } else if queued.blocked_by.is_some() {
            self.blocked()
        } else if place > workers.free().max(1) {
            format!("{}{}", ordinal(place), workers.note())
        } else {
            "starts next".to_string()
        }
    }

    pub(crate) fn ticks(&self) -> Option<&'a str> {
        let until = self.queued.quiet_until.as_deref().unwrap_or("");
        (self.pushing() && !self.by_hours()).then_some(until)
    }

    fn pushing(&self) -> bool {
        self.queued.wait.pushes == Some(true)
            && self
                .queued
                .quiet_until
                .as_deref()
                .is_some_and(|s| !s.is_empty())
    }

    pub(crate) fn limited(&self) -> bool {
        self.queued
            .plan_until
            .as_deref()
            .is_some_and(|s| !s.is_empty())
            || self.queued.usage_wait.is_some()
    }

    fn by_hours(&self) -> bool {
        self.queued.why == "hours" || self.header.watcher.after_hours.is_some()
    }

    fn at_hours(&self) -> String {
        format!("starts at {}", hours_start(self.header))
    }

    pub(crate) fn limit(&self) -> String {
        limit_words(self.queued, self.now)
    }

    fn quiet(&self) -> String {
        let until = self.queued.quiet_until.as_deref();
        let end = until.and_then(clock::parse);
        let over = end.is_some_and(|end| end <= self.now);
        let manual = self.header.watcher.manual;
        let at = said_str(until, self.now);
        match (over, manual) {
            (true, _) => "starts next".to_string(),
            (false, true) => {
                format!("waits until you stop pushing · starts at a Check now from {at}")
            }
            (false, false) => format!("waits until you stop pushing · starts {at}"),
        }
    }

    pub(crate) fn blocked(&self) -> String {
        let Some(by) = &self.queued.blocked_by else {
            return String::new();
        };
        blocked_words(by, self.now)
    }
}

pub(crate) struct Workers {
    most: i64,
    busy: i64,
}

impl Workers {
    pub(crate) fn of(header: &PageHeader, side: ReviewSide) -> Workers {
        let background = &header.background;
        let most = i64::from(background.at_once.for_side(side));
        let busy = i64::try_from(background.runs.for_side(side).len()).unwrap_or(i64::MAX);
        Workers {
            most: if most == 0 { 1 } else { most },
            busy,
        }
    }

    pub(crate) fn most(&self) -> i64 {
        self.most
    }

    pub(crate) fn busy(&self) -> i64 {
        self.busy
    }

    pub(crate) fn free(&self) -> i64 {
        self.most - self.busy
    }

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

pub(crate) struct TypedQueue<'a> {
    queued: &'a QueuedNote,
    now: i64,
}

impl<'a> TypedQueue<'a> {
    pub(crate) fn of(
        queued: Option<&'a QueuedNote>,
        reviewing: bool,
        now: i64,
    ) -> Option<TypedQueue<'a>> {
        let queued = queued.filter(|_| !reviewing)?;
        Some(TypedQueue { queued, now })
    }

    pub(crate) fn limited(&self) -> bool {
        self.queued
            .plan_until
            .as_deref()
            .is_some_and(|s| !s.is_empty())
            || self.queued.usage_wait.is_some()
    }

    pub(crate) fn limit(&self) -> String {
        limit_words(self.queued, self.now)
    }

    pub(crate) fn blocked(&self) -> String {
        let Some(by) = &self.queued.blocked_by else {
            return String::new();
        };
        blocked_words(by, self.now)
    }
}

fn limit_words(queued: &QueuedNote, now: i64) -> String {
    if let Some(plan) = queued.plan_until.as_deref().filter(|s| !s.is_empty()) {
        let about = said_str(Some(plan), now);
        return format!("waits: your plan's limit · goes on about {about}");
    }
    if let Some(usage) = &queued.usage_wait {
        let until = said_str(usage.until.as_deref(), now);
        return if until.is_empty() {
            "Waiting for gate".to_string()
        } else {
            format!("Waiting for gate · until {until}")
        };
    }
    String::new()
}

fn blocked_words(by: &BlockedByNote, now: i64) -> String {
    let doing = BLOCKED
        .iter()
        .find(|(name, _)| *name == by.state)
        .map_or(by.state.as_str(), |(_, doing)| doing);
    let heard = clock::parse(&by.at).map_or_else(String::new, |at| clock::when(at, now));
    format!(
        "Review waits for {} to close ({doing}, last heard {heard})",
        by.session
    )
}

pub(crate) fn reviews_start_for_auto(auto_on: bool, header: &PageHeader) -> bool {
    header.background.active || auto_on
}

pub(crate) fn queued_review_starts_typed(
    queued: &QueuedNote,
    auto_on: bool,
    header: &PageHeader,
) -> bool {
    queued.flags.asked || reviews_start_for_auto(auto_on, header)
}

pub(crate) fn reviews_start_for(pr: &OwnCard, header: &PageHeader) -> bool {
    reviews_start_for_auto(pr.auto_review.as_ref().is_some_and(|auto| auto.on), header)
}

pub(crate) fn queued_review_starts(pr: &OwnCard, header: &PageHeader) -> bool {
    pr.note.queued.as_ref().is_some_and(|q| q.flags.asked) || reviews_start_for(pr, header)
}

pub(crate) fn hours_on(header: &PageHeader) -> bool {
    header.auto_review.hours.active
}

pub(crate) fn hours_start(header: &PageHeader) -> &str {
    if header.auto_review.hours.from.is_empty() {
        "the start of the hours"
    } else {
        &header.auto_review.hours.from
    }
}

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
