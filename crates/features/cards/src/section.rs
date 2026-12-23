use prw_pr::pr::Pr;

use crate::card::Card;
use crate::tag::Tag;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Section {
    #[default]
    ReviewRequested,
    InReview,
    Approved,
    Draft,
    NotReviewed,
}

impl Section {
    pub const ALL: [Section; 5] = [
        Section::ReviewRequested,
        Section::InReview,
        Section::Approved,
        Section::Draft,
        Section::NotReviewed,
    ];

    pub const fn id(self) -> &'static str {
        match self {
            Section::ReviewRequested => "review_requested",
            Section::InReview => "in_review",
            Section::Approved => "approved",
            Section::Draft => "draft",
            Section::NotReviewed => "not_reviewed",
        }
    }

    pub const fn title(self) -> &'static str {
        match self {
            Section::ReviewRequested => "Review requested",
            Section::InReview => "In review",
            Section::Approved => "Approved",
            Section::Draft => "Draft",
            Section::NotReviewed => "Not reviewed",
        }
    }

    pub const fn folded(self) -> bool {
        match self {
            Section::ReviewRequested | Section::InReview => false,
            Section::Approved | Section::Draft | Section::NotReviewed => true,
        }
    }

    pub const fn said(self) -> &'static str {
        match self {
            Section::ReviewRequested | Section::InReview => "",
            Section::Approved | Section::Draft => "nothing needs you",
            Section::NotReviewed => "no review yet",
        }
    }

    pub const fn empty(self) -> &'static str {
        match self {
            Section::ReviewRequested => "Nobody asks you for a review right now",
            Section::InReview | Section::Approved | Section::Draft | Section::NotReviewed => "",
        }
    }

    pub fn of(card: &Card) -> Section {
        if card.pic.flags.draft {
            return Section::Draft;
        }
        if card
            .pic
            .my_verdict()
            .is_some_and(|review| review.state == "APPROVED")
        {
            return Section::Approved;
        }
        if card.state == Pr::Held {
            return Section::NotReviewed;
        }
        let has_pass = card.review.pass_state.is_some()
            || !card.review.reviewed_at.is_empty()
            || card.review.queued()
            || card.review.running()
            || card.review.lock_live
            || Tag::live_lock(card).is_some()
            || card.review.has_runs;
        if has_pass || card.pic.my_last_review().is_some() {
            return Section::InReview;
        }
        if card.pic.flags.review_requested || card.pic.team_ask.team_requested {
            return Section::ReviewRequested;
        }
        Section::NotReviewed
    }
}

#[cfg(test)]
#[path = "tests/section.rs"]
mod tests;
