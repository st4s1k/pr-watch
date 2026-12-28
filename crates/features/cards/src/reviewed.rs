use prw_core::session::Kind;
use prw_core::states;
use prw_core::table::{build, First, Limit, Move, Mover, Owner, StateDef, TableDef, Who};

states!(Reviewed {
    Draft,
    Queued,
    YourTurn,
    ReviewingNow,
    Ready,
    AuthorsTurn,
    Approved,
    Quiet,
    WaitingForGate,
    Skipped,
    Merged,
    Closed,
});

use Reviewed::{
    Approved, AuthorsTurn, Closed, Draft, Merged, Queued, Quiet, Ready, ReviewingNow, Skipped,
    WaitingForGate, YourTurn,
};

const OPEN: [Reviewed; 7] = [
    Queued,
    YourTurn,
    ReviewingNow,
    Ready,
    AuthorsTurn,
    Approved,
    Quiet,
];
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
            WaitingForGate => "waiting_for_gate",
            Skipped => "not_reviewed",
            Merged => "merged",
            Closed => "closed",
        }
    }

    pub const fn word(self) -> &'static str {
        match self {
            Draft => "Draft",
            Queued => "Queued",
            YourTurn => "Your turn",
            ReviewingNow => "Reviewing now",
            Ready => "Ready for your approval",
            AuthorsTurn => "Author's turn",
            Approved => "Approved",
            Quiet => "Reviewed, nothing found",
            WaitingForGate => "Waiting for gate",
            Skipped => "Not reviewed",
            Merged => "Merged",
            Closed => "Closed",
        }
    }

    pub const fn word_of(self, found_any: bool) -> &'static str {
        match self {
            Quiet if found_any => "Reviewed, all handled",
            _ => self.word(),
        }
    }

    pub const fn who(self) -> &'static str {
        match self {
            Draft | AuthorsTurn => "the author",
            Queued => "the app",
            YourTurn | Ready => "you",
            ReviewingNow => "review session",
            Approved => "the author merges",
            Quiet => "comments only",
            WaitingForGate => "PR Watch",
            Skipped => "a rule of yours",
            Merged => "the author, or auto-merge",
            Closed => "the author, not merged",
        }
    }

    const fn next(self) -> Option<Reviewed> {
        match self {
            Draft => Some(Queued),
            Queued | YourTurn | WaitingForGate => Some(ReviewingNow),
            Ready | AuthorsTurn => Some(Approved),
            ReviewingNow | Approved | Quiet | Skipped => Some(Merged),
            Merged | Closed => None,
        }
    }

    pub fn way(self) -> Vec<Reviewed> {
        std::iter::successors(self.next(), |state| state.next()).collect()
    }

    fn def(self) -> StateDef {
        let wait = Limit::Wait("its band is worked out at every read");
        match self {
            Draft | AuthorsTurn | Approved | Quiet => StateDef::waits(
                self.id(),
                self.word(),
                Mover::Check {
                    owner: Owner::Github,
                    fact: "band_read",
                    limit: wait,
                },
            ),
            Queued => StateDef::waits(
                self.id(),
                self.word(),
                Mover::Check {
                    owner: Owner::App,
                    fact: "worker_free",
                    limit: wait,
                },
            ),
            WaitingForGate => StateDef::waits(
                self.id(),
                self.word(),
                Mover::Check {
                    owner: Owner::App,
                    fact: "gate_open",
                    limit: Limit::Wait("usage gate reopens"),
                },
            ),
            YourTurn | Ready | Skipped => StateDef::waits(
                self.id(),
                self.word(),
                Mover::You {
                    press: "act on card",
                    limit: wait,
                },
            ),
            ReviewingNow => StateDef::waits(
                self.id(),
                self.word(),
                Mover::Session {
                    kind: Kind::Review,
                    limit: wait,
                    to: "queued",
                },
            ),
            Merged | Closed => StateDef::over(self.id(), self.word()),
        }
    }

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
                (state, "a_rule", Skipped, CHECK),
                (state, "closed", Closed, CHECK),
                (state, "merged", Merged, CHECK),
                (Skipped, "rule_lifted", state, CHECK),
            ]);
        }
        moves
    }

    pub fn table_of(found_any: bool) -> TableDef {
        let mut table = Self::table();
        for state in &mut table.states {
            if state.id == Quiet.id() {
                state.word = Quiet.word_of(found_any);
            }
        }
        table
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

const UNDRAWN: [Move<Reviewed>; 15] = [
    (Draft, "a_rule", Skipped, CHECK),
    (Draft, "closed", Closed, CHECK),
    (Draft, "merged", Merged, CHECK),
    (Skipped, "made_a_draft", Draft, CHECK),
    (Skipped, "closed", Closed, CHECK),
    (Skipped, "merged", Merged, CHECK),
    (Quiet, "a_check_fails", AuthorsTurn, CHECK),
    (Queued, "gate_hold", WaitingForGate, CHECK),
    (WaitingForGate, "gate_open", Queued, CHECK),
    (WaitingForGate, "gate_open", ReviewingNow, CHECK),
    (WaitingForGate, "Auto_review_off", YourTurn, CHECK),
    (WaitingForGate, "made_a_draft", Draft, CHECK),
    (WaitingForGate, "a_rule", Skipped, CHECK),
    (WaitingForGate, "closed", Closed, CHECK),
    (WaitingForGate, "merged", Merged, CHECK),
];

#[cfg(test)]
#[path = "tests/reviewed.rs"]
mod tests;
