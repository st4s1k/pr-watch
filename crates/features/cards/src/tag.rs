use prw_pr::lockline::{Heading, Lock};
use serde_json::{json, Value};

use crate::card::Card;
use crate::section::Section;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tag {
    AutoReview,
    AskedAgain,
    NewCommits,
    Queued,
    Reviewing,
    AsksYou,
    Stopped,
    ReadyToApprove,
    ChangesAsked,
    AllHandled,
    NothingFound,
}

impl Tag {
    pub const fn clean(found_any: bool) -> Tag {
        if found_any {
            Tag::AllHandled
        } else {
            Tag::NothingFound
        }
    }

    pub const fn words(self) -> &'static str {
        match self {
            Tag::AutoReview => "Auto review",
            Tag::AskedAgain => "Asked again",
            Tag::NewCommits => "New commits",
            Tag::Queued => "Queued",
            Tag::Reviewing => "Reviewing",
            Tag::AsksYou => "Asks you",
            Tag::Stopped => "Stopped",
            Tag::ReadyToApprove => "Ready to approve",
            Tag::ChangesAsked => "Changes asked",
            Tag::AllHandled => "All handled",
            Tag::NothingFound => "Nothing found",
        }
    }

    pub const fn tone(self) -> &'static str {
        match self {
            Tag::AsksYou | Tag::NewCommits | Tag::AskedAgain => "amber",
            Tag::Reviewing => "blue",
            Tag::Stopped => "red",
            Tag::ReadyToApprove => "green",
            Tag::AutoReview
            | Tag::Queued
            | Tag::ChangesAsked
            | Tag::AllHandled
            | Tag::NothingFound => "muted",
        }
    }

    pub const fn needs_you(self) -> bool {
        match self {
            Tag::AsksYou | Tag::Stopped | Tag::ReadyToApprove => true,
            Tag::AutoReview
            | Tag::AskedAgain
            | Tag::NewCommits
            | Tag::Queued
            | Tag::Reviewing
            | Tag::ChangesAsked
            | Tag::AllHandled
            | Tag::NothingFound => false,
        }
    }

    pub fn json(self) -> Value {
        json!({"words": self.words(), "tone": self.tone()})
    }

    pub fn live_lock(card: &Card) -> Option<&Lock> {
        if card.review.ended_after(card.read_at) {
            return None;
        }
        card.pic
            .reviews
            .iter()
            .rfind(|review| {
                review.mine && review.state == "CHANGES_REQUESTED" && review.lock.is_some()
            })
            .and_then(|review| review.lock.as_ref())
            .filter(|lock| lock.heading != Heading::Stopped)
    }

    pub fn of(card: &Card, section: Section) -> Option<Tag> {
        match section {
            Section::ReviewRequested => {
                if card.review.running() || card.review.lock_live || Self::live_lock(card).is_some()
                {
                    Some(Tag::Reviewing)
                } else {
                    (card.review.by_itself && card.review.note.not_started.is_none())
                        .then_some(Tag::AutoReview)
                }
            }
            Section::InReview => Some(Self::in_review(card)),
            Section::Approved | Section::Draft | Section::NotReviewed => None,
        }
    }

    fn in_review(card: &Card) -> Tag {
        if card
            .review
            .note
            .background
            .as_ref()
            .is_some_and(|background| background.activity.asking)
        {
            return Tag::AsksYou;
        }
        if card.review.running() || card.review.lock_live || Self::live_lock(card).is_some() {
            return Tag::Reviewing;
        }
        if card.review.queued() {
            return Tag::Queued;
        }
        let head = card.pic.head_str();
        let stopped = card.review.stops.len() >= 2
            || (!head.is_empty() && card.review.stopped.as_deref() == Some(head));
        if stopped {
            return Tag::Stopped;
        }
        if card.review.offered_on(head) && card.pic.must_update().is_none() {
            return Tag::ReadyToApprove;
        }
        if card.pic.flags.review_requested || card.pic.team_ask.team_requested {
            return Tag::AskedAgain;
        }
        if card.pic.head.is_some()
            && card.review.stops.is_empty()
            && !card.review.pass_head.is_empty()
            && card.review.pass_head != head
        {
            return Tag::NewCommits;
        }
        if card.pic.checks.failing > 0
            || card.pic.main_diff.conflicts
            || card.pic.findings > 0
            || !card.pic.changes_url.is_empty()
            || card.pic.asks_changes_by_me()
            || card.pic.stale_main_red()
        {
            return Tag::ChangesAsked;
        }
        Self::clean(card.found_any())
    }
}

#[cfg(test)]
#[path = "tests/tag.rs"]
mod tests;
