//! A PR's messages: every word the `pr` table holds as an event. The table, the logs and the stored rows keep the
//! word (`as_str`); a word that arrives as text is read back once with `parse`.
use prw_core::events;
use prw_core::table::{TableDef, Who};

use crate::pr::Pr;

events!(PrEvent {
    SeenDraft = "seen_draft",
    SeenOpen = "seen_open",
    SeenReviewed = "seen_reviewed",
    MarkedReady = "marked_ready",
    MarkedReadyReviewed = "marked_ready_reviewed",
    Findings = "findings",
    FixesStaged = "fixes_staged",
    FixesStagedPush = "fixes_staged_push",
    NothingOpen = "nothing_open",
    YourCall = "your_call",
    Push = "push",
    PushHeld = "push_held",
    ReviewAgain = "review_again",
    NewerFix = "newer_fix",
    Pushed = "pushed",
    PushRefused = "push_refused",
    FixAgain = "fix_again",
    CheckAgain = "check_again",
    RebaseAgain = "rebase_again",
    Release = "release",
    Rebased = "rebased",
    MainMoved = "main_moved",
    Conflicts = "conflicts",
    Hold = "hold",
    Solved = "solved",
    Fixed = "fixed",
    CheckFailed = "check_failed",
    ChangeAsked = "change_asked",
    NewHead = "new_head",
    ApprovedAndGreen = "approved_and_green",
    Squashed = "squashed",
    Refused = "refused",
    Retry = "retry",
    Merged = "merged",
    Closed = "closed",
    Reopened = "reopened",
    ReopenedDraft = "reopened_draft",
});

impl PrEvent {
    /// The event that moves a key from `from` to `to` for `who`, if the table has such a row.
    pub fn between(table: &TableDef, from: &str, to: &str, who: Who) -> Option<PrEvent> {
        table
            .rows
            .iter()
            .find(|row| row.from == Some(from) && row.to == to && who.is_among(row.by))
            .and_then(|row| PrEvent::parse(row.event))
    }

    /// The event that leads into `to` when the app picks it from the picture.
    pub fn entering(to: Pr) -> PrEvent {
        match to {
            Pr::ConflictsWithMain => PrEvent::Conflicts,
            Pr::Pushing => PrEvent::Push,
            Pr::BehindMain => PrEvent::MainMoved,
            Pr::Reworking => PrEvent::ChangeAsked,
            Pr::CheckFailing => PrEvent::CheckFailed,
            Pr::Fixing => PrEvent::Findings,
            Pr::InReview => PrEvent::NewHead,
            Pr::Merging => PrEvent::ApprovedAndGreen,
            Pr::WaitsForGitHub => PrEvent::NothingOpen,
            Pr::Draft => PrEvent::MarkedReady,
            Pr::Staged => PrEvent::PushHeld,
            Pr::YourCall => PrEvent::YourCall,
            Pr::Held => PrEvent::Hold,
            Pr::MergeRefused => PrEvent::Refused,
            Pr::Merged => PrEvent::Merged,
            Pr::Closed => PrEvent::Closed,
        }
    }
}

#[cfg(test)]
#[path = "tests/event.rs"]
mod tests;
