//! A PR is in one state at a time, and that state owns it (dev/specs/state-machine.md). A check sends only Merged and
//! Closed as moves; every other fact it reads is for the owner.
use prw_core::states;
use prw_core::table::{build, First, Move, Owner, StateDef, TableDef, Who};

states!(Pr {
    Draft,
    InReview,
    Fixing,
    WaitsForGitHub,
    Pushing,
    Staged,
    YourCall,
    Held,
    BehindMain,
    ConflictsWithMain,
    CheckFailing,
    Reworking,
    Merging,
    MergeRefused,
    Merged,
    Closed,
});

const fn waits(id: &'static str, word: &'static str, owner: Owner, limit: Option<u32>) -> StateDef {
    StateDef {
        id,
        word,
        owner,
        limit,
        end: false,
    }
}

const fn over(id: &'static str, word: &'static str) -> StateDef {
    StateDef {
        id,
        word,
        owner: Owner::Nobody,
        limit: None,
        end: true,
    }
}

fn def(state: Pr) -> StateDef {
    match state {
        Pr::Draft => waits("draft", "Draft", Owner::You, None),
        Pr::InReview => waits("in_review", "In review", Owner::Session("review"), Some(10)),
        Pr::Fixing => waits("fixing", "Fixing", Owner::Session("fix"), Some(70)),
        Pr::WaitsForGitHub => waits("waits_for_github", "Waits for GitHub", Owner::Github, None),
        Pr::Pushing => waits("pushing", "Pushing", Owner::App, Some(55)),
        Pr::Staged => waits("staged", "Staged", Owner::App, None),
        Pr::YourCall => waits("your_call", "Your call", Owner::You, None),
        Pr::Held => waits("held", "Held", Owner::You, None),
        Pr::BehindMain => waits("behind_main", "Behind main", Owner::App, Some(25)),
        Pr::ConflictsWithMain => waits(
            "conflicts_with_main",
            "Conflicts with main",
            Owner::Session("conflict"),
            Some(200),
        ),
        Pr::CheckFailing => waits(
            "check_failing",
            "Check failing",
            Owner::Session("check"),
            Some(60),
        ),
        Pr::Reworking => waits("reworking", "Reworking", Owner::Session("build"), Some(60)),
        Pr::Merging => waits("merging", "Merging", Owner::App, Some(10)),
        Pr::MergeRefused => waits("merge_refused", "Merge refused", Owner::You, None),
        Pr::Merged => over("merged", "Merged"),
        Pr::Closed => over("closed", "Closed"),
    }
}

/// The states a PR is in while it goes on: a conflict, falling behind main or a failed check can come from any.
const OPEN: [Pr; 6] = [
    Pr::InReview,
    Pr::Fixing,
    Pr::WaitsForGitHub,
    Pr::Pushing,
    Pr::Staged,
    Pr::YourCall,
];

const CHECK: &[Who] = &[Who::Check];
const APP: &[Who] = &[Who::App];
const YOU: &[Who] = &[Who::You];
const SESSION: &[Who] = &[Who::Session];
const APP_OR_CHECK: &[Who] = &[Who::App, Who::Check];
const APP_OR_SESSION: &[Who] = &[Who::App, Who::Session];
const YOU_OR_APP: &[Who] = &[Who::You, Who::App];
const YOU_OR_SESSION: &[Who] = &[Who::You, Who::Session];

/// A PR prw sees for the first time gets its first state from its facts, once.
const FIRST: [First<Pr>; 3] = [
    ("seen_draft", Pr::Draft, CHECK),
    ("seen_open", Pr::InReview, CHECK),
    ("seen_reviewed", Pr::WaitsForGitHub, CHECK),
];

fn moves() -> Vec<Move<Pr>> {
    let mut rows: Vec<Move<Pr>> = vec![
        (Pr::Draft, "marked_ready", Pr::InReview, CHECK),
        (
            Pr::Draft,
            "marked_ready_reviewed",
            Pr::WaitsForGitHub,
            CHECK,
        ),
        (Pr::InReview, "findings", Pr::Fixing, APP_OR_SESSION),
        (Pr::InReview, "fixes_staged", Pr::Pushing, SESSION),
        (
            Pr::InReview,
            "nothing_open",
            Pr::WaitsForGitHub,
            APP_OR_SESSION,
        ),
        (Pr::WaitsForGitHub, "comment", Pr::Fixing, APP_OR_CHECK),
        (Pr::WaitsForGitHub, "new_head", Pr::InReview, APP_OR_CHECK),
        (Pr::WaitsForGitHub, "approved_and_green", Pr::Merging, APP),
        (Pr::Fixing, "fixes_staged", Pr::Staged, SESSION),
        (Pr::Fixing, "fixes_staged_push", Pr::Pushing, SESSION),
        (
            Pr::Fixing,
            "nothing_open",
            Pr::WaitsForGitHub,
            APP_OR_SESSION,
        ),
        (Pr::Fixing, "your_call", Pr::YourCall, SESSION),
        (Pr::Staged, "push", Pr::Pushing, YOU_OR_APP),
        (Pr::Staged, "review_again", Pr::InReview, YOU),
        (Pr::Pushing, "newer_fix", Pr::Staged, APP),
        (Pr::Pushing, "pushed", Pr::InReview, APP),
        (Pr::Pushing, "push_refused", Pr::InReview, APP),
        (Pr::YourCall, "fix_again", Pr::Fixing, YOU),
        (Pr::YourCall, "review_again", Pr::InReview, YOU),
        (Pr::Held, "release", Pr::InReview, YOU),
        (Pr::BehindMain, "rebased", Pr::InReview, APP),
        (Pr::BehindMain, "conflicts", Pr::ConflictsWithMain, APP),
        (Pr::BehindMain, "hold", Pr::Held, YOU),
        (Pr::ConflictsWithMain, "solved", Pr::InReview, SESSION),
        (Pr::ConflictsWithMain, "your_call", Pr::YourCall, SESSION),
        (Pr::ConflictsWithMain, "hold", Pr::Held, YOU),
        (Pr::CheckFailing, "fixed", Pr::InReview, APP_OR_SESSION),
        (Pr::CheckFailing, "your_call", Pr::YourCall, SESSION),
        (Pr::CheckFailing, "hold", Pr::Held, YOU),
        (Pr::Reworking, "fixes_staged", Pr::Pushing, SESSION),
        (Pr::Merging, "squashed", Pr::Merged, APP),
        (Pr::Merging, "refused", Pr::MergeRefused, APP),
        (Pr::MergeRefused, "retry", Pr::Merging, YOU_OR_APP),
    ];
    for state in OPEN {
        rows.push((state, "hold", Pr::Held, YOU));
        rows.push((state, "main_moved", Pr::BehindMain, APP_OR_CHECK));
        rows.push((state, "conflicts", Pr::ConflictsWithMain, APP_OR_CHECK));
        rows.push((state, "check_failed", Pr::CheckFailing, CHECK));
        rows.push((state, "change_asked", Pr::Reworking, YOU_OR_SESSION));
    }
    for state in Pr::ALL.iter().filter(|state| !def(**state).end) {
        rows.push((*state, "merged", Pr::Merged, CHECK));
        rows.push((*state, "closed", Pr::Closed, CHECK));
    }
    rows
}

pub fn table() -> TableDef {
    build("pr", Pr::ALL, def, &FIRST, &moves())
}
