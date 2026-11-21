//! A ticket's messages: every word the `step` table holds as an event. The table, the logs and the stored rows keep
//! the word (`as_str`); a word that arrives as text is read back once with `parse`.
use prw_core::events;

events!(StepEvent {
    Read = "read",
    Plan = "plan",
    Wait = "wait",
    Written = "written",
    SiblingDone = "sibling_done",
    OnIt = "on_it",
    Changes = "changes",
    BuildIt = "build_it",
    Test = "test",
    Fix = "fix",
    PrOpened = "pr_opened",
    ChangeAsked = "change_asked",
    Merged = "merged",
    PrClosed = "pr_closed",
    Delivered = "delivered",
    InJira = "in_jira",
    NotNow = "not_now",
    Late = "late",
    FinishedLate = "finished_late",
    BackOnIt = "back_on_it",
    Resume = "resume",
    AllMerged = "all_merged",
    Reassigned = "reassigned",
    Claimed = "claimed",
    Stop = "stop",
    Reopened = "reopened",
});

#[cfg(test)]
#[path = "tests/event.rs"]
mod tests;
