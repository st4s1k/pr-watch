//! A PR is in one state at a time, and that state owns it (dev/specs/state-machine.md). A check sends only Merged and
//! Closed as moves, and Draft's way out once GitHub says ready; every other fact it reads is for the owner.
use crate::flow::{entering, PICKS};
use prw_core::states;
use prw_core::table::{build, Expect, First, Move, Owner, StateDef, TableDef, Who};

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

/// The states a PR is in while it goes on: it can be held from any, and merged or closed.
const OPEN: [Pr; 6] = [
    Pr::InReview,
    Pr::Fixing,
    Pr::WaitsForGitHub,
    Pr::Pushing,
    Pr::Staged,
    Pr::YourCall,
];

/// The states the app leaves by what the picture says: those that run a job, and the one that waits for GitHub.
const WAITS_OR_RUNS: [Pr; 10] = [
    Pr::InReview,
    Pr::Fixing,
    Pr::WaitsForGitHub,
    Pr::Pushing,
    Pr::Staged,
    Pr::BehindMain,
    Pr::ConflictsWithMain,
    Pr::CheckFailing,
    Pr::Reworking,
    Pr::Merging,
];

/// The app's picks the picture draws: the ways in and out of Waits for GitHub, and from Pushing, that the old picture
/// drew. Every other pick (66 of them) is left out: the box a PR is in says where it goes next.
const DRAWN_PICKS: [(Pr, Pr); 5] = [
    (Pr::WaitsForGitHub, Pr::Fixing),
    (Pr::WaitsForGitHub, Pr::InReview),
    (Pr::WaitsForGitHub, Pr::Merging),
    (Pr::Pushing, Pr::WaitsForGitHub),
    (Pr::Pushing, Pr::Fixing),
];

const CHECK: &[Who] = &[Who::Check];
const APP: &[Who] = &[Who::App];
const YOU: &[Who] = &[Who::You];
const SESSION: &[Who] = &[Who::Session];
const APP_OR_SESSION: &[Who] = &[Who::App, Who::Session];
const YOU_OR_APP: &[Who] = &[Who::You, Who::App];

/// A PR prw sees for the first time gets its first state from its facts, once.
const FIRST: [First<Pr>; 3] = [
    ("seen_draft", Pr::Draft, CHECK),
    ("seen_open", Pr::WaitsForGitHub, CHECK),
    ("seen_reviewed", Pr::WaitsForGitHub, CHECK),
];

/// The moves, and apart from them those the picture leaves out.
fn moves() -> (Vec<Move<Pr>>, Vec<Move<Pr>>) {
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
        (Pr::Fixing, "fixes_staged", Pr::Staged, SESSION),
        (Pr::Fixing, "fixes_staged_push", Pr::Pushing, SESSION),
        (
            Pr::Fixing,
            "nothing_open",
            Pr::WaitsForGitHub,
            APP_OR_SESSION,
        ),
        (Pr::Fixing, "your_call", Pr::YourCall, APP_OR_SESSION),
        (Pr::Staged, "push", Pr::Pushing, YOU_OR_APP),
        (Pr::Staged, "review_again", Pr::InReview, YOU),
        (Pr::Pushing, "newer_fix", Pr::Staged, APP),
        (Pr::Pushing, "pushed", Pr::InReview, APP),
        (Pr::Pushing, "push_refused", Pr::YourCall, APP),
        (Pr::YourCall, "fix_again", Pr::Fixing, YOU),
        (Pr::YourCall, "review_again", Pr::InReview, YOU),
        (Pr::YourCall, "rebase_again", Pr::BehindMain, YOU),
        (Pr::Held, "release", Pr::InReview, YOU),
        (Pr::BehindMain, "rebased", Pr::InReview, APP),
        (Pr::BehindMain, "conflicts", Pr::ConflictsWithMain, APP),
        (Pr::BehindMain, "your_call", Pr::YourCall, APP),
        (Pr::BehindMain, "hold", Pr::Held, YOU),
        (Pr::ConflictsWithMain, "solved", Pr::InReview, SESSION),
        (
            Pr::ConflictsWithMain,
            "your_call",
            Pr::YourCall,
            APP_OR_SESSION,
        ),
        (Pr::ConflictsWithMain, "hold", Pr::Held, YOU),
        (Pr::CheckFailing, "fixed", Pr::InReview, APP_OR_SESSION),
        (Pr::CheckFailing, "your_call", Pr::YourCall, APP_OR_SESSION),
        (Pr::CheckFailing, "hold", Pr::Held, YOU),
        (Pr::Reworking, "fixes_staged", Pr::Pushing, SESSION),
        (Pr::Reworking, "your_call", Pr::YourCall, APP_OR_SESSION),
        (Pr::Merging, "squashed", Pr::Merged, APP),
        (Pr::Merging, "refused", Pr::MergeRefused, APP),
        (Pr::MergeRefused, "retry", Pr::Merging, YOU_OR_APP),
    ];
    for state in OPEN {
        rows.push((state, "hold", Pr::Held, YOU));
    }
    // The app picks the next state from the picture: from a state that runs a job (its done) or waits for GitHub,
    // any state the priority can pick.
    let mut quiet = Vec::new();
    for from in WAITS_OR_RUNS {
        for to in PICKS {
            let event = entering(to);
            if from != to && !rows.iter().any(|row| row.0 == from && row.1 == event) {
                let row = (from, event, to, APP);
                if DRAWN_PICKS.contains(&(from, to)) {
                    rows.push(row);
                } else {
                    quiet.push(row);
                }
            }
        }
    }
    // a draft of yours is reviewed in private too: its review starts from Draft (the picture draws no way out of it)
    quiet.push((Pr::Draft, entering(Pr::InReview), Pr::InReview, APP));
    for state in Pr::ALL.iter().filter(|state| !def(**state).end) {
        quiet.push((*state, "merged", Pr::Merged, CHECK));
        quiet.push((*state, "closed", Pr::Closed, CHECK));
    }
    (rows, quiet)
}

/// The word the db keeps for a state.
pub fn id(state: Pr) -> &'static str {
    def(state).id
}

/// The state a db word names, if it names one.
pub fn parse(id: &str) -> Option<Pr> {
    Pr::ALL.iter().copied().find(|state| def(*state).id == id)
}

/// What GitHub may say of a PR: it is open (and maybe in conflict or red), merged, or gone (closed).
const OPEN_FACTS: &[&str] = &["open", "conflicts", "failing"];

/// A merged PR is followed within 10 minutes by its ticket's step, finishing.
const THEN_FINISHING: Expect = Expect {
    table: "step",
    states: &["finishing"],
    minutes: 10,
};

pub fn table() -> TableDef {
    let (told, quiet) = moves();
    let table = build("pr", Pr::ALL, def, &FIRST, &told)
        .quiet(def, &quiet)
        .undraw(|row| row.from.is_none())
        .expecting(id(Pr::Merged), THEN_FINISHING)
        .true_while(&[id(Pr::WaitsForGitHub)], &["open"])
        .true_while(&[id(Pr::Merging)], &["open", "merged", "gone"])
        .true_while(&[id(Pr::Merged)], &["merged", "gone"])
        .true_while(&[id(Pr::Closed)], &["gone"]);
    let rest: Vec<&str> = Pr::ALL
        .iter()
        .map(|state| id(*state))
        .filter(|state| table.truth_of(state).is_none())
        .collect();
    table.true_while(&rest, OPEN_FACTS)
}
