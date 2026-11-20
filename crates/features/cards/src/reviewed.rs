#![allow(clippy::enum_variant_names)] // Not reviewed is a state of a reviewed PR
//! The ten states of a teammate's PR you review, as one table after `dev/specs/review-states.md`: the Stages map's
//! boxes and arrows, and the card's band named in its words (`Turn::stage`). The door keeps nothing for it: the card's
//! band is worked out at every read, so no `Registry` holds this table.
use prw_core::session::Kind;
use prw_core::states;
use prw_core::table::{build, First, Limit, Move, Owner, StateDef, TableDef, Who};

states!(Reviewed {
    Draft,
    Queued,
    YourTurn,
    ReviewingNow,
    Ready,
    AuthorsTurn,
    Approved,
    Quiet,
    NotReviewed,
    Merged,
    Closed,
});

use Reviewed::{
    Approved, AuthorsTurn, Closed, Draft, Merged, NotReviewed, Queued, Quiet, Ready, ReviewingNow,
    YourTurn,
};

/// The states a PR that is open and not a draft is in (and a rule can leave out, a draft or a close take).
const OPEN: [Reviewed; 7] = [
    Queued,
    YourTurn,
    ReviewingNow,
    Ready,
    AuthorsTurn,
    Approved,
    Quiet,
];
/// The states after a review.
pub const AFTER: [Reviewed; 4] = [Ready, AuthorsTurn, Approved, Quiet];

const CHECK: &[Who] = &[Who::Check];

impl Reviewed {
    pub const fn id(self) -> &'static str {
        match self {
            Draft => "draft",
            Queued => "queued",
            YourTurn => "your_turn",
            ReviewingNow => "reviewing_now",
            Ready => "ready",
            AuthorsTurn => "authors_turn",
            Approved => "approved",
            Quiet => "quiet",
            NotReviewed => "not_reviewed",
            Merged => "merged",
            Closed => "closed",
        }
    }

    /// The word the page shows for the state.
    pub const fn word(self) -> &'static str {
        match self {
            Draft => "Draft",
            Queued => "Queued",
            YourTurn => "Your turn",
            ReviewingNow => "Reviewing now",
            Ready => "Ready for your approval",
            AuthorsTurn => "Author's turn",
            Approved => "Approved",
            Quiet => "Reviewed, nothing open",
            NotReviewed => "Not reviewed",
            Merged => "Merged",
            Closed => "Closed",
        }
    }

    /// Whose move it is, in the words the card and the box use.
    pub const fn who(self) -> &'static str {
        match self {
            Draft | AuthorsTurn => "the author",
            Queued => "the app",
            YourTurn | Ready => "you",
            ReviewingNow => "review session",
            Approved => "the author merges",
            Quiet => "comments only",
            NotReviewed => "a rule of yours",
            Merged => "the author, or auto-merge",
            Closed => "the author, not merged",
        }
    }

    /// The state after this one on the way to Merged, one at a time; none for an end.
    const fn next(self) -> Option<Reviewed> {
        match self {
            Draft => Some(Queued),
            Queued | YourTurn => Some(ReviewingNow),
            Ready | AuthorsTurn => Some(Approved),
            ReviewingNow | Approved | Quiet | NotReviewed => Some(Merged),
            Merged | Closed => None,
        }
    }

    /// The states still to go from this one, to an end.
    pub fn way(self) -> Vec<Reviewed> {
        std::iter::successors(self.next(), |state| state.next()).collect()
    }

    fn def(self) -> StateDef {
        let (owner, end) = match self {
            Draft | AuthorsTurn | Approved | Quiet => (Owner::Github, false),
            Queued => (Owner::App, false),
            YourTurn | Ready | NotReviewed => (Owner::You, false),
            ReviewingNow => (Owner::Session(Kind::Review), false),
            Merged | Closed => (Owner::Nobody, true),
        };
        StateDef {
            id: self.id(),
            word: self.word(),
            owner,
            // no key is kept for it: the band is worked out again at every read, so no time passes in a state
            limit: (!end).then_some(Limit::Wait("its band is worked out at every read")),
            end,
        }
    }

    /// The moves the picture draws.
    fn moves() -> Vec<Move<Reviewed>> {
        let mut moves: Vec<Move<Reviewed>> = vec![
            (Draft, "marked_ready", Queued, CHECK),
            (Draft, "marked_ready", YourTurn, CHECK),
            (Queued, "Auto_review_off", YourTurn, CHECK),
            (YourTurn, "Auto_review_on", Queued, CHECK),
            (Queued, "a_free_worker", ReviewingNow, CHECK),
            (ReviewingNow, "time_limit", Queued, CHECK),
            (YourTurn, "Review_now", ReviewingNow, CHECK),
            (ReviewingNow, "stopped", YourTurn, CHECK),
            (ReviewingNow, "nothing_open", Ready, CHECK),
            (ReviewingNow, "something_open", AuthorsTurn, CHECK),
            (ReviewingNow, "approved", Approved, CHECK),
            (ReviewingNow, "comments_only", Quiet, CHECK),
            (Ready, "Stale_main_red", AuthorsTurn, CHECK),
            (Approved, "a_check_fails", AuthorsTurn, CHECK),
            (AuthorsTurn, "approved", Approved, CHECK),
            (AuthorsTurn, "Stale_main_green", Ready, CHECK),
            (Quiet, "teammate_approves", Approved, CHECK),
            (Ready, "you_approve", Approved, CHECK),
        ];
        for state in AFTER {
            moves.extend([
                (state, "Review_now", ReviewingNow, CHECK),
                (state, "a_push_or_a_comment", Queued, CHECK),
                (state, "a_push_or_a_comment", YourTurn, CHECK),
            ]);
        }
        for state in OPEN {
            moves.extend([
                (state, "made_a_draft", Draft, CHECK),
                (state, "a_rule", NotReviewed, CHECK),
                (state, "closed", Closed, CHECK),
                (state, "merged", Merged, CHECK),
                (NotReviewed, "rule_lifted", state, CHECK),
            ]);
        }
        moves
    }

    pub fn table() -> TableDef {
        build(
            "reviewed",
            Reviewed::ALL,
            Reviewed::def,
            &FIRST,
            &Reviewed::moves(),
        )
        .quiet(Reviewed::def, &UNDRAWN)
    }
}

const FIRST: [First<Reviewed>; 2] = [("opened", Queued, CHECK), ("opened", YourTurn, CHECK)];

/// Moves a draft, a rule and a comments-only card also make, which the picture leaves out: too many, and no box says more.
const UNDRAWN: [Move<Reviewed>; 7] = [
    (Draft, "a_rule", NotReviewed, CHECK),
    (Draft, "closed", Closed, CHECK),
    (Draft, "merged", Merged, CHECK),
    (NotReviewed, "made_a_draft", Draft, CHECK),
    (NotReviewed, "closed", Closed, CHECK),
    (NotReviewed, "merged", Merged, CHECK),
    (Quiet, "a_check_fails", AuthorsTurn, CHECK),
];

#[cfg(test)]
#[path = "tests/reviewed.rs"]
mod tests;
