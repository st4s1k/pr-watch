use super::*;

#[test]
fn every_outcome_belongs_to_exactly_one_job() {
    for outcome in Outcome::ALL {
        let owners = Job::ALL
            .iter()
            .filter(|job| job.outcomes().contains(outcome))
            .count();
        assert_eq!(owners, 1, "{outcome:?}");
    }
}

#[test]
fn every_job_has_a_state_and_a_kind_of_its_own() {
    for job in Job::ALL {
        assert_eq!(Job::of(job.state()), Some(job));
        assert_eq!(Job::parse(job.kind()), Some(job));
        assert!(!job.outcomes().is_empty(), "{job:?}");
    }
}

#[test]
fn the_kind_of_each_state_is_what_it_was() {
    let old = [
        (Pr::InReview, Some("review")),
        (Pr::Fixing, Some("fix")),
        (Pr::Pushing, Some("push")),
        (Pr::BehindMain, Some("rebase")),
        (Pr::ConflictsWithMain, Some("conflict")),
        (Pr::CheckFailing, Some("check")),
        (Pr::Reworking, Some("build")),
        (Pr::Stopped, None),
        (Pr::WaitingForGate, None),
        (Pr::Merging, Some("merge")),
        (Pr::Draft, None),
        (Pr::ChecksRunning, None),
        (Pr::WaitsForApproval, None),
        (Pr::ReadyToMerge, None),
        (Pr::Staged, None),
        (Pr::YourCall, None),
        (Pr::Held, None),
        (Pr::MergeRefused, None),
        (Pr::Merged, None),
        (Pr::Closed, None),
    ];
    assert_eq!(old.len(), Pr::ALL.len());
    for (state, kind) in old {
        assert_eq!(Job::kind_in(state), kind, "{state:?}");
    }
}

#[test]
fn the_words_of_each_outcome_are_what_they_were() {
    let old = [
        ("review", "findings", Outcome::ReviewFindings),
        ("review", "nothing", Outcome::ReviewNothing),
        ("fix", "fixes_staged", Outcome::FixStaged),
        ("fix", "nothing_to_fix", Outcome::FixNothing),
        ("fix", "your_call", Outcome::FixYourCall),
        ("push", "pushed", Outcome::Pushed),
        ("push", "lease_lost", Outcome::LeaseLost),
        ("push", "push_refused", Outcome::PushRefused),
        ("rebase", "rebased", Outcome::Rebased),
        ("rebase", "conflict", Outcome::RebaseConflict),
        ("rebase", "your_call", Outcome::RebaseYourCall),
        ("rebase", "lease_lost", Outcome::RebaseLeaseLost),
        ("conflict", "solved", Outcome::Solved),
        ("conflict", "your_call", Outcome::ConflictYourCall),
        ("conflict", "lease_lost", Outcome::ConflictLeaseLost),
        ("check", "fix_staged", Outcome::CheckFixStaged),
        ("check", "told_you", Outcome::CheckTold),
        ("merge", "merged", Outcome::Merged),
        ("merge", "refused", Outcome::MergeRefused),
        ("build", "fixes_staged", Outcome::BuildStaged),
        ("build", "your_call", Outcome::BuildYourCall),
    ];
    assert_eq!(old.len(), Outcome::ALL.len());
    for (kind, word, outcome) in old {
        let job = Job::parse(kind).unwrap();
        assert_eq!(job.outcome(word), Some(outcome), "{kind} {word}");
    }
}
