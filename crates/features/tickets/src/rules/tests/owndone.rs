use super::*;

#[test]
fn ended_selects_only_mine_not_yours_own_tasks_with_open_pr() {
    let rows = [
        OwnDoneRow {
            key: "PRJ-1",
            mine: true,
            not_yours: true,
            has_open_pr: true,
            claim: OwnClaim::OwnTask,
        },
        OwnDoneRow {
            key: "PRJ-2",
            mine: true,
            not_yours: true,
            has_open_pr: true,
            claim: OwnClaim::Other,
        },
        OwnDoneRow {
            key: "PRJ-3",
            mine: true,
            not_yours: true,
            has_open_pr: false,
            claim: OwnClaim::OwnTask,
        },
        OwnDoneRow {
            key: "PRJ-4",
            mine: false,
            not_yours: true,
            has_open_pr: true,
            claim: OwnClaim::OwnTask,
        },
        OwnDoneRow {
            key: "PRJ-5",
            mine: true,
            not_yours: false,
            has_open_pr: true,
            claim: OwnClaim::OwnTask,
        },
    ];
    assert_eq!(OwnDonePlan::ended(&rows), vec!["PRJ-1"]);
}

#[test]
fn on_outcome_clears_on_ok_and_logs_refusal_only_once() {
    assert_eq!(
        OwnDonePlan::on_outcome("PRJ-1", true, "", None),
        OwnDoneNote::Clear
    );
    assert_eq!(
        OwnDonePlan::on_outcome("PRJ-1", false, "PR #40 by ana", None),
        OwnDoneNote::KeepAndLog("PRJ-1: stays your own task: PR #40 by ana".into())
    );
    assert_eq!(
        OwnDonePlan::on_outcome("PRJ-1", false, "PR #40 by ana", Some("PR #40 by ana")),
        OwnDoneNote::Unchanged
    );
}

#[test]
fn on_outcome_clears_even_when_prior_note_existed() {
    assert_eq!(
        OwnDonePlan::on_outcome("PRJ-1", true, "", Some("old error")),
        OwnDoneNote::Clear
    );
}

#[test]
fn on_outcome_updates_when_refusal_reason_changes() {
    assert_eq!(
        OwnDonePlan::on_outcome("PRJ-1", false, "PR #41 by bob", Some("PR #40 by ana")),
        OwnDoneNote::KeepAndLog("PRJ-1: stays your own task: PR #41 by bob".into())
    );
}
