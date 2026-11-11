//! A PR is in one state at a time, and that state owns it (dev/specs/state-machine.md). A check sends only Merged and
//! Closed as moves, Closed's way out once GitHub shows the PR open again, and Draft's way out once GitHub says ready; every other fact it reads is for the owner.
use crate::engine::PR;
use crate::event::PrEvent;
use crate::flow::PICKS;
use prw_core::session::Kind;
use prw_core::state::{link, table_of, Link, State};
use prw_core::states;
use prw_core::table::{Expect, Owner, StateDef, TableDef, Who};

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

impl State for Pr {
    type Event = PrEvent;
    const TABLE: &'static str = PR;
    const ALL: &'static [Pr] = Pr::ALL;

    fn def(self) -> StateDef {
        def(self)
    }

    fn links(self) -> &'static [Link<Pr>] {
        match self {
            Pr::Draft => {
                const {
                    &[
                        link(PrEvent::MarkedReady, Pr::InReview, CHECK),
                        link(PrEvent::MarkedReadyReviewed, Pr::WaitsForGitHub, CHECK),
                        // a draft of yours is reviewed in private too: its review starts from Draft
                        link(PrEvent::NewHead, Pr::InReview, APP).quiet(),
                    ]
                }
            }
            Pr::InReview => {
                const {
                    &[
                        link(PrEvent::Findings, Pr::Fixing, APP_OR_SESSION),
                        link(PrEvent::FixesStaged, Pr::Pushing, SESSION),
                        link(PrEvent::NothingOpen, Pr::WaitsForGitHub, APP_OR_SESSION),
                    ]
                }
            }
            Pr::Fixing => {
                const {
                    &[
                        link(PrEvent::FixesStaged, Pr::Staged, SESSION),
                        link(PrEvent::FixesStagedPush, Pr::Pushing, SESSION),
                        link(PrEvent::NothingOpen, Pr::WaitsForGitHub, APP_OR_SESSION),
                        link(PrEvent::YourCall, Pr::YourCall, APP_OR_SESSION),
                    ]
                }
            }
            // its ways out are the app's picks, in `shared`
            Pr::WaitsForGitHub => &[],
            Pr::Pushing => {
                const {
                    &[
                        link(PrEvent::NewerFix, Pr::Staged, APP),
                        link(PrEvent::Pushed, Pr::InReview, APP),
                        link(PrEvent::PushRefused, Pr::YourCall, APP),
                    ]
                }
            }
            Pr::Staged => {
                const {
                    &[
                        link(PrEvent::Push, Pr::Pushing, YOU_OR_APP),
                        link(PrEvent::ReviewAgain, Pr::InReview, YOU),
                    ]
                }
            }
            Pr::YourCall => {
                const {
                    &[
                        link(PrEvent::FixAgain, Pr::Fixing, YOU),
                        link(PrEvent::ReviewAgain, Pr::InReview, YOU),
                        link(PrEvent::RebaseAgain, Pr::BehindMain, YOU),
                    ]
                }
            }
            Pr::Held => const { &[link(PrEvent::Release, Pr::InReview, YOU)] },
            Pr::BehindMain => {
                const {
                    &[
                        link(PrEvent::Rebased, Pr::InReview, APP),
                        link(PrEvent::Conflicts, Pr::ConflictsWithMain, APP),
                        link(PrEvent::YourCall, Pr::YourCall, APP),
                        link(PrEvent::Hold, Pr::Held, YOU),
                    ]
                }
            }
            Pr::ConflictsWithMain => {
                const {
                    &[
                        link(PrEvent::Solved, Pr::InReview, SESSION),
                        link(PrEvent::YourCall, Pr::YourCall, APP_OR_SESSION),
                        link(PrEvent::Hold, Pr::Held, YOU),
                    ]
                }
            }
            Pr::CheckFailing => {
                const {
                    &[
                        link(PrEvent::Fixed, Pr::InReview, APP_OR_SESSION),
                        link(PrEvent::YourCall, Pr::YourCall, APP_OR_SESSION),
                        link(PrEvent::Hold, Pr::Held, YOU),
                    ]
                }
            }
            Pr::Reworking => {
                const {
                    &[
                        link(PrEvent::FixesStaged, Pr::Pushing, SESSION),
                        link(PrEvent::YourCall, Pr::YourCall, APP_OR_SESSION),
                    ]
                }
            }
            Pr::Merging => {
                const {
                    &[
                        link(PrEvent::Squashed, Pr::Merged, APP),
                        link(PrEvent::Refused, Pr::MergeRefused, APP),
                    ]
                }
            }
            Pr::MergeRefused => const { &[link(PrEvent::Retry, Pr::Merging, YOU_OR_APP)] },
            Pr::Merged => &[],
            // a PR closed and opened again by hand leaves Closed: Merged stays final, GitHub cannot reopen a merged PR
            Pr::Closed => {
                const {
                    &[
                        link(PrEvent::Reopened, Pr::InReview, CHECK).quiet(),
                        link(PrEvent::ReopenedDraft, Pr::Draft, CHECK).quiet(),
                    ]
                }
            }
        }
    }

    /// A PR prw sees for the first time gets its first state from its facts, once.
    fn first() -> &'static [Link<Pr>] {
        const {
            &[
                link(PrEvent::SeenDraft, Pr::Draft, CHECK).quiet(),
                link(PrEvent::SeenOpen, Pr::WaitsForGitHub, CHECK).quiet(),
                link(PrEvent::SeenReviewed, Pr::WaitsForGitHub, CHECK).quiet(),
            ]
        }
    }

    /// The holds from every open state, the app's picks from the picture, and the check's merged and closed.
    fn shared() -> Vec<(Pr, Link<Pr>)> {
        let holds = OPEN.map(|from| (from, link(PrEvent::Hold, Pr::Held, YOU)));
        // from a state that runs a job (its done) or waits for GitHub, any state the priority can pick
        let picks = WAITS_OR_RUNS.into_iter().flat_map(|from| {
            PICKS
                .into_iter()
                .filter(move |to| *to != from)
                .map(move |to| {
                    let pick = link(PrEvent::entering(to), to, APP);
                    (
                        from,
                        if DRAWN_PICKS.contains(&(from, to)) {
                            pick
                        } else {
                            pick.quiet()
                        },
                    )
                })
        });
        let ends = Pr::ALL
            .iter()
            .filter(|state| !def(**state).end)
            .flat_map(|&from| {
                [
                    (from, link(PrEvent::Merged, Pr::Merged, CHECK).quiet()),
                    (from, link(PrEvent::Closed, Pr::Closed, CHECK).quiet()),
                ]
            });
        holds.into_iter().chain(picks).chain(ends).collect()
    }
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
    let table = table_of::<Pr>()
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_state_has_links_with_a_sender_and_every_event_has_a_link() {
        assert_eq!(prw_core::state::sound::<Pr>(), Ok(()));
    }
}
