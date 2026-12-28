use prw_pr::lockline::Lock;
use prw_pr::pr::Pr;

use crate::card::Card;
use crate::minequeue::ordinal;
use crate::reviewed::Reviewed;
use crate::section::Section;
use crate::tag::Tag;

pub(crate) struct Place<'a> {
    card: &'a Card,
    section: Section,
    tag: Option<Tag>,
}

impl<'a> Place<'a> {
    pub(crate) fn new(card: &'a Card) -> Self {
        let section = Section::of(card);
        let tag = Tag::of(card, section);
        Self { card, section, tag }
    }

    pub(crate) fn section(&self) -> Section {
        self.section
    }

    pub(crate) fn tag(&self) -> Option<Tag> {
        self.tag
    }

    pub(crate) fn needs_you(&self) -> bool {
        self.tag.is_some_and(Tag::needs_you)
    }

    pub(crate) fn can_move(&self) -> bool {
        matches!(self.section, Section::ReviewRequested | Section::InReview)
    }

    pub(crate) fn lock(&self) -> Option<&'a Lock> {
        Tag::live_lock(self.card)
    }

    fn who(&self) -> &str {
        let card = self.card;
        if card.pic.author.is_empty() {
            "the author"
        } else if card.author_name.is_empty() {
            card.pic.author.as_str()
        } else {
            card.author_name.as_str()
        }
    }

    fn asked_whom(&self) -> Option<&'static str> {
        if self.card.pic.flags.review_requested {
            Some("you")
        } else if self.card.pic.team_ask.team_requested {
            Some("your team")
        } else {
            None
        }
    }

    fn asked_detail(&self) -> String {
        self.asked_whom().map_or_else(
            || "Review requested".into(),
            |whom| format!("{} asked {whom}", self.who()),
        )
    }

    fn asked_again_detail(&self) -> String {
        match self.asked_whom() {
            Some(whom) if self.card.pic.reviewed() => format!(
                "{} asked {whom} again · nothing new since your review",
                self.who()
            ),
            _ => self.asked_detail(),
        }
    }

    pub(crate) fn detail(&self) -> String {
        let card = self.card;
        match self.section {
            Section::ReviewRequested => self.asked_detail(),
            Section::InReview => self.in_review_detail(),
            Section::Approved => "Approved".into(),
            Section::Draft => "Draft".into(),
            Section::NotReviewed => {
                if card.state == Pr::Held {
                    "You moved it here · until GitHub asks you again".into()
                } else if card.level == "none" {
                    if card.level_why.is_empty() || card.level_why == "global" {
                        "No auto review rule takes it".into()
                    } else {
                        format!("Auto review is off for {}", card.level_why)
                    }
                } else {
                    "No auto review rule takes it".into()
                }
            }
        }
    }

    fn in_review_detail(&self) -> String {
        let card = self.card;
        let who = self.who();
        match self.tag {
            Some(Tag::AsksYou) => self.step_or("Waiting for your answer"),
            Some(Tag::Reviewing) => self.step_or("Reviewing now"),
            Some(Tag::Queued) => card
                .review
                .note
                .queued
                .as_ref()
                .and_then(|queued| queued.place)
                .filter(|place| *place > 0)
                .map_or_else(
                    || "Waits in the queue".into(),
                    |place| format!("{} in the queue", ordinal(place)),
                ),
            Some(Tag::Stopped) => match card.review.stops.len() {
                0 => "Stopped by you".into(),
                1 => "1 try · no verdict".into(),
                n => format!("{n} tries · no verdict"),
            },
            Some(Tag::ReadyToApprove) => {
                let sha = card.pic.head_str().get(..7).unwrap_or(card.pic.head_str());
                format!("Nothing outstanding at {sha}")
            }
            Some(Tag::AskedAgain) => self.asked_again_detail(),
            Some(Tag::NewCommits) => format!("{who} pushed new commits"),
            Some(Tag::ChangesAsked) => self.changes_detail(who),
            Some(Tag::AllHandled | Tag::NothingFound) => {
                if card.level == "comments" {
                    "Comments only · all threads resolved".into()
                } else {
                    "All threads resolved".into()
                }
            }
            Some(Tag::AutoReview) | None => card.say(),
        }
    }

    fn step_or(&self, fallback: &str) -> String {
        self.lock().map_or_else(
            || fallback.into(),
            |lock| {
                if lock.step == 0 {
                    fallback.into()
                } else {
                    format!("Step {} of {} · {}", lock.step, lock.of, lock.name)
                }
            },
        )
    }

    fn changes_detail(&self, who: &str) -> String {
        let pic = &self.card.pic;
        if pic.checks.failing > 0 {
            "Checks failing".into()
        } else if pic.main_diff.conflicts {
            "Conflict with main".into()
        } else if pic.findings > 0 {
            let n = pic.findings;
            if n == 1 {
                format!("1 thread open · waits for {who}")
            } else {
                format!("{n} threads open · waits for {who}")
            }
        } else if !pic.changes_url.is_empty() || pic.asks_changes_by_me() {
            "Changes asked".into()
        } else if pic.stale_main_red() {
            "Author must update the branch".into()
        } else {
            self.card.say()
        }
    }

    pub(crate) fn stage(&self) -> Reviewed {
        let card = self.card;
        if card.pic.merged {
            return Reviewed::Merged;
        }
        if card.pic.closed {
            return Reviewed::Closed;
        }
        if card.state == Pr::WaitingForGate
            || card
                .review
                .note
                .queued
                .as_ref()
                .is_some_and(|queued| queued.usage_wait.is_some())
        {
            return Reviewed::WaitingForGate;
        }
        match self.section {
            Section::Draft => Reviewed::Draft,
            Section::Approved => Reviewed::Approved,
            Section::NotReviewed => Reviewed::Skipped,
            Section::ReviewRequested => match self.tag {
                Some(Tag::Reviewing) => Reviewed::ReviewingNow,
                Some(Tag::AutoReview) => Reviewed::Queued,
                _ => Reviewed::YourTurn,
            },
            Section::InReview => match self.tag {
                Some(Tag::AsksYou | Tag::AskedAgain | Tag::NewCommits | Tag::Stopped) => {
                    Reviewed::YourTurn
                }
                Some(Tag::Reviewing) => Reviewed::ReviewingNow,
                Some(Tag::Queued) => Reviewed::Queued,
                Some(Tag::ReadyToApprove) => Reviewed::Ready,
                Some(Tag::ChangesAsked | Tag::AutoReview) | None => Reviewed::AuthorsTurn,
                Some(Tag::AllHandled | Tag::NothingFound) => Reviewed::Quiet,
            },
        }
    }
}

#[cfg(test)]
#[path = "tests/place.rs"]
mod tests;
