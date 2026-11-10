//! A PR is in one state at a time, and that state owns it (dev/specs/state-machine.md). A check sends only Merged and
//! Closed as moves, Closed's way out once GitHub shows the PR open again, and Draft's way out once GitHub says ready; every other fact it reads is for the owner.
use crate::event::PrEvent;
use crate::flow::PICKS;
use prw_core::session::Kind;
use prw_core::states;
use prw_core::table::{build, Expect, Move, Owner, StateDef, TableDef, Who};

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

pub const fn def(state: Pr) -> StateDef {
    match state {
        Pr::Draft => waits("draft", "Draft", Owner::You, None),
        Pr::InReview => waits(
            "in_review",
            "In review",
            Owner::Session(Kind::Review),
            Some(10),
        ),
        Pr::Fixing => waits("fixing", "Fixing", Owner::Session(Kind::Fix), Some(70)),
        Pr::WaitsForGitHub => waits("waits_for_github", "Waits for GitHub", Owner::Github, None),
        Pr::Pushing => waits("pushing", "Pushing", Owner::App, Some(55)),
        Pr::Staged => waits("staged", "Staged", Owner::App, None),
        Pr::YourCall => waits("your_call", "Your call", Owner::You, None),
        Pr::Held => waits("held", "Held", Owner::You, None),
        Pr::BehindMain => waits("behind_main", "Behind main", Owner::App, Some(25)),
        Pr::ConflictsWithMain => waits(
            "conflicts_with_main",
            "Conflicts with main",
            Owner::Session(Kind::Conflict),
            Some(200),
        ),
        Pr::CheckFailing => waits(
            "check_failing",
            "Check failing",
            Owner::Session(Kind::Check),
            Some(60),
        ),
        Pr::Reworking => waits(
            "reworking",
            "Reworking",
            Owner::Session(Kind::Build),
            Some(60),
        ),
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
const FIRST: [(PrEvent, Pr, &[Who]); 3] = [
    (PrEvent::SeenDraft, Pr::Draft, CHECK),
    (PrEvent::SeenOpen, Pr::WaitsForGitHub, CHECK),
    (PrEvent::SeenReviewed, Pr::WaitsForGitHub, CHECK),
];

/// A move: (from, event, to, who may send it).
type Row = (Pr, PrEvent, Pr, &'static [Who]);

/// The moves, and apart from them those the picture leaves out.
fn moves() -> (Vec<Row>, Vec<Row>) {
    let mut rows: Vec<Row> = vec![
        (Pr::Draft, PrEvent::MarkedReady, Pr::InReview, CHECK),
        (
            Pr::Draft,
            PrEvent::MarkedReadyReviewed,
            Pr::WaitsForGitHub,
            CHECK,
        ),
        (Pr::InReview, PrEvent::Findings, Pr::Fixing, APP_OR_SESSION),
        (Pr::InReview, PrEvent::FixesStaged, Pr::Pushing, SESSION),
        (
            Pr::InReview,
            PrEvent::NothingOpen,
            Pr::WaitsForGitHub,
            APP_OR_SESSION,
        ),
        (Pr::Fixing, PrEvent::FixesStaged, Pr::Staged, SESSION),
        (Pr::Fixing, PrEvent::FixesStagedPush, Pr::Pushing, SESSION),
        (
            Pr::Fixing,
            PrEvent::NothingOpen,
            Pr::WaitsForGitHub,
            APP_OR_SESSION,
        ),
        (Pr::Fixing, PrEvent::YourCall, Pr::YourCall, APP_OR_SESSION),
        (Pr::Staged, PrEvent::Push, Pr::Pushing, YOU_OR_APP),
        (Pr::Staged, PrEvent::ReviewAgain, Pr::InReview, YOU),
        (Pr::Pushing, PrEvent::NewerFix, Pr::Staged, APP),
        (Pr::Pushing, PrEvent::Pushed, Pr::InReview, APP),
        (Pr::Pushing, PrEvent::PushRefused, Pr::YourCall, APP),
        (Pr::YourCall, PrEvent::FixAgain, Pr::Fixing, YOU),
        (Pr::YourCall, PrEvent::ReviewAgain, Pr::InReview, YOU),
        (Pr::YourCall, PrEvent::RebaseAgain, Pr::BehindMain, YOU),
        (Pr::Held, PrEvent::Release, Pr::InReview, YOU),
        (Pr::BehindMain, PrEvent::Rebased, Pr::InReview, APP),
        (
            Pr::BehindMain,
            PrEvent::Conflicts,
            Pr::ConflictsWithMain,
            APP,
        ),
        (Pr::BehindMain, PrEvent::YourCall, Pr::YourCall, APP),
        (Pr::BehindMain, PrEvent::Hold, Pr::Held, YOU),
        (
            Pr::ConflictsWithMain,
            PrEvent::Solved,
            Pr::InReview,
            SESSION,
        ),
        (
            Pr::ConflictsWithMain,
            PrEvent::YourCall,
            Pr::YourCall,
            APP_OR_SESSION,
        ),
        (Pr::ConflictsWithMain, PrEvent::Hold, Pr::Held, YOU),
        (
            Pr::CheckFailing,
            PrEvent::Fixed,
            Pr::InReview,
            APP_OR_SESSION,
        ),
        (
            Pr::CheckFailing,
            PrEvent::YourCall,
            Pr::YourCall,
            APP_OR_SESSION,
        ),
        (Pr::CheckFailing, PrEvent::Hold, Pr::Held, YOU),
        (Pr::Reworking, PrEvent::FixesStaged, Pr::Pushing, SESSION),
        (
            Pr::Reworking,
            PrEvent::YourCall,
            Pr::YourCall,
            APP_OR_SESSION,
        ),
        (Pr::Merging, PrEvent::Squashed, Pr::Merged, APP),
        (Pr::Merging, PrEvent::Refused, Pr::MergeRefused, APP),
        (Pr::MergeRefused, PrEvent::Retry, Pr::Merging, YOU_OR_APP),
    ];
    for state in OPEN {
        rows.push((state, PrEvent::Hold, Pr::Held, YOU));
    }
    // The app picks the next state from the picture: from a state that runs a job (its done) or waits for GitHub,
    // any state the priority can pick.
    let mut quiet = Vec::new();
    for from in WAITS_OR_RUNS {
        for to in PICKS {
            let event = PrEvent::entering(to);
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
    quiet.push((
        Pr::Draft,
        PrEvent::entering(Pr::InReview),
        Pr::InReview,
        APP,
    ));
    for state in Pr::ALL.iter().filter(|state| !def(**state).end) {
        quiet.push((*state, PrEvent::Merged, Pr::Merged, CHECK));
        quiet.push((*state, PrEvent::Closed, Pr::Closed, CHECK));
    }
    // a PR closed and opened again by hand leaves Closed: Merged stays final, GitHub cannot reopen a merged PR
    quiet.push((Pr::Closed, PrEvent::Reopened, Pr::InReview, CHECK));
    quiet.push((Pr::Closed, PrEvent::ReopenedDraft, Pr::Draft, CHECK));
    (rows, quiet)
}

/// The rows with the words the table keeps.
fn worded(rows: &[Row]) -> Vec<Move<Pr>> {
    rows.iter()
        .map(|&(from, event, to, by)| (from, event.as_str(), to, by))
        .collect()
}

impl Pr {
    /// The word the db keeps for a state.
    pub const fn id(self) -> &'static str {
        def(self).id
    }

    /// Merged or Closed: nothing more happens to the PR.
    pub fn has_ended(self) -> bool {
        def(self).end
    }

    /// The PR waits for you to answer: your call, or a merge GitHub refused.
    pub fn needs_your_call(self) -> bool {
        match self {
            Pr::YourCall | Pr::MergeRefused => true,
            Pr::Draft
            | Pr::InReview
            | Pr::Fixing
            | Pr::WaitsForGitHub
            | Pr::Pushing
            | Pr::Staged
            | Pr::Held
            | Pr::BehindMain
            | Pr::ConflictsWithMain
            | Pr::CheckFailing
            | Pr::Reworking
            | Pr::Merging
            | Pr::Merged
            | Pr::Closed => false,
        }
    }

    /// A review of it can be asked for: it is in review or waits for GitHub.
    pub fn takes_a_review(self) -> bool {
        matches!(self, Pr::InReview | Pr::WaitsForGitHub)
    }

    /// You set it aside: a draft, or held.
    pub fn is_set_aside(self) -> bool {
        matches!(self, Pr::Draft | Pr::Held)
    }

    /// Whether its owner has the branch: a PR built on it waits.
    pub fn holds_the_branch(self) -> bool {
        match self {
            Pr::BehindMain | Pr::ConflictsWithMain | Pr::Pushing | Pr::Staged => true,
            Pr::Draft
            | Pr::InReview
            | Pr::Fixing
            | Pr::WaitsForGitHub
            | Pr::YourCall
            | Pr::Held
            | Pr::Reworking
            | Pr::Merging
            | Pr::MergeRefused
            | Pr::CheckFailing
            | Pr::Merged
            | Pr::Closed => false,
        }
    }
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
    let first = FIRST.map(|(event, to, by)| (event.as_str(), to, by));
    let table = build("pr", Pr::ALL, def, &first, &worded(&told))
        .quiet(def, &worded(&quiet))
        .undraw(|row| row.from.is_none())
        .expecting(Pr::Merged.id(), THEN_FINISHING)
        .true_while(&[Pr::Merging.id()], &["open", "merged", "gone"])
        .true_while(&[Pr::Merged.id()], &["merged", "gone"])
        .true_while(&[Pr::Closed.id()], &["gone"]);
    let rest: Vec<&str> = Pr::ALL
        .iter()
        .map(|state| state.id())
        .filter(|state| table.truth_of(state).is_none())
        .collect();
    table.true_while(&rest, OPEN_FACTS)
}
