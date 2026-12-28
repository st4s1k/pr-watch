use prw_core::events;

events!(StepEvent {
    Read = "read",
    Plan = "plan",
    Wait = "wait",
    Defer = "defer",
    Written = "written",
    SiblingDone = "sibling_done",
    OnIt = "on_it",
    Changes = "changes",
    BuildIt = "build_it",
    NotBuilt = "not_built",
    Test = "test",
    Fix = "fix",
    PrOpened = "pr_opened",
    ChangeAsked = "change_asked",
    Merged = "merged",
    PrClosed = "pr_closed",
    Delivered = "delivered",
    ByHand = "by_hand",
    Worked = "worked",
    InJira = "in_jira",
    NotNow = "not_now",
    NoWay = "no_way",
    Way = "way",
    Late = "late",
    FinishedLate = "finished_late",
    BackOnIt = "back_on_it",
    Resume = "resume",
    AllMerged = "all_merged",
    Reassigned = "reassigned",
    Claimed = "claimed",
    Stop = "stop",
    Reopened = "reopened",
    GateHold = "gate_hold",
    GateOpen = "gate_open",
});

#[cfg(test)]
#[path = "tests/event.rs"]
mod tests;
