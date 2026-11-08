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
    Late = "late",
    FinishedLate = "finished_late",
    BackOnIt = "back_on_it",
    Resume = "resume",
    AllMerged = "all_merged",
    Reassigned = "reassigned",
    Claimed = "claimed",
    Stop = "stop",
});

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_word_parses_to_its_variant_and_back() {
        for event in StepEvent::ALL {
            assert_eq!(StepEvent::parse(event.as_str()), Some(*event));
        }
    }

    #[test]
    fn a_word_that_is_no_variant_is_refused() {
        assert_eq!(StepEvent::parse("build-it"), None);
        assert_eq!(StepEvent::parse(""), None);
    }

    #[test]
    fn every_word_of_the_table_is_a_variant() {
        let table = crate::step::table();
        for row in &table.rows {
            assert!(StepEvent::parse(row.event).is_some(), "{}", row.event);
        }
    }
}
