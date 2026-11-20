//! A PR is in one state at a time, and that state owns it (dev/specs/state-machine.md). A check sends only Merged and
//! Closed as moves, Closed's way out once GitHub shows the PR open again, and Draft's way out once GitHub says ready; every other fact it reads is for the owner.
use crate::engine::PR;
use crate::event::PrEvent;
use crate::jobs::Job;
use crate::outcome::Outcome;
use crate::picture::Picture;
use prw_core::session::Kind;
use prw_core::state::{link, table_of, Link, State};
use prw_core::states;
use prw_core::table::{Expect, Limit, Owner, Registry, StateDef, TableDef, Who};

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

const fn waits(id: &'static str, word: &'static str, owner: Owner, limit: Limit) -> StateDef {
    StateDef {
        id,
        word,
        owner,
        limit: Some(limit),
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
        Pr::Draft => waits(
            "draft",
            "Draft",
            Owner::You,
            Limit::Wait("you mark it ready"),
        ),
        Pr::InReview => waits(
            "in_review",
            "In review",
            Owner::Session(Kind::Review),
            Limit::reread(10),
        ),
        Pr::Fixing => waits(
            "fixing",
            "Fixing",
            Owner::Session(Kind::Fix),
            Limit::reread(70),
        ),
        Pr::WaitsForGitHub => waits(
            "waits_for_github",
            "Waits for GitHub",
            Owner::Github,
            Limit::Remind,
        ),
        Pr::Pushing => waits("pushing", "Pushing", Owner::App, Limit::reread(55)),
        Pr::Staged => waits("staged", "Staged", Owner::You, Limit::Remind),
        Pr::YourCall => waits("your_call", "Your call", Owner::You, Limit::Remind),
        // the id stays `held`: kept rows, the `moves` history and `prw tables --json` keep their key
        Pr::Held => waits("held", "Quiet", Owner::You, Limit::Wait("you set it aside")),
        Pr::BehindMain => waits("behind_main", "Behind main", Owner::App, Limit::reread(25)),
        Pr::ConflictsWithMain => waits(
            "conflicts_with_main",
            "Conflicts with main",
            Owner::Session(Kind::Conflict),
            Limit::reread(200),
        ),
        Pr::CheckFailing => waits(
            "check_failing",
            "Check failing",
            Owner::Session(Kind::Check),
            Limit::reread(60),
        ),
        Pr::Reworking => waits(
            "reworking",
            "Reworking",
            Owner::Session(Kind::Build),
            Limit::reread(60),
        ),
        Pr::Merging => waits("merging", "Merging", Owner::App, Limit::reread(10)),
        // Yours after a second refusal at one head; the first is tried again at the next check (the card says so)
        Pr::MergeRefused => waits("merge_refused", "Merge refused", Owner::You, Limit::Remind),
        Pr::Merged => over("merged", "Merged"),
        Pr::Closed => over("closed", "Closed"),
    }
}

/// The states a teammate's PR is in that you can move to Quiet (your own PR's Hold is refused).
const QUIET_FROM: [Pr; 2] = [Pr::InReview, Pr::WaitsForGitHub];

/// The states the app leaves by what the picture says: those that run a job, and the one that waits for GitHub.
const WAITS_OR_RUNS: [Pr; 12] = [
    Pr::YourCall,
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
    Pr::MergeRefused,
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
const SESSION: &[Who] = &[Who::ANY_SESSION];
const APP_OR_SESSION: &[Who] = &[Who::App, Who::ANY_SESSION];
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
                        link(PrEvent::FixAgain, Pr::Fixing, YOU_OR_APP),
                        link(PrEvent::ReviewAgain, Pr::InReview, YOU),
                        link(PrEvent::RebaseAgain, Pr::BehindMain, YOU),
                        link(PrEvent::CheckAgain, Pr::CheckFailing, YOU),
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
                    ]
                }
            }
            Pr::ConflictsWithMain => {
                const {
                    &[
                        link(PrEvent::Solved, Pr::InReview, SESSION),
                        link(PrEvent::RebaseAgain, Pr::BehindMain, YOU),
                        link(PrEvent::YourCall, Pr::YourCall, APP_OR_SESSION),
                    ]
                }
            }
            Pr::CheckFailing => {
                const {
                    &[
                        link(PrEvent::Fixed, Pr::InReview, APP_OR_SESSION),
                        link(PrEvent::YourCall, Pr::YourCall, APP_OR_SESSION),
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
            Pr::MergeRefused => {
                const {
                    &[
                        link(PrEvent::Retry, Pr::Merging, YOU_OR_APP),
                        link(PrEvent::RebaseAgain, Pr::BehindMain, YOU).quiet(),
                    ]
                }
            }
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

    /// The holds from the states a teammate's PR is in, the app's picks from the picture, and the check's merged and closed.
    fn shared() -> Vec<(Pr, Link<Pr>)> {
        let holds = QUIET_FROM.map(|from| (from, link(PrEvent::Hold, Pr::Held, YOU)));
        // from a state that runs a job (its done) or waits for GitHub, any state the priority can pick
        let picks = WAITS_OR_RUNS.into_iter().flat_map(|from| {
            Self::PICKS
                .into_iter()
                // Merge refused to Merging is the Retry row above: the lookup finds that one first
                .filter(move |to| *to != from && (from, *to) != (Pr::MergeRefused, Pr::Merging))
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
    /// The states the priority can pick, highest first after merged and closed.
    pub const PICKS: [Pr; 10] = [
        Pr::ConflictsWithMain,
        Pr::Pushing,
        Pr::Staged,
        Pr::BehindMain,
        Pr::Reworking,
        Pr::CheckFailing,
        Pr::Fixing,
        Pr::InReview,
        Pr::Merging,
        Pr::WaitsForGitHub,
    ];

    /// The word the db keeps for a state.
    pub const fn id(self) -> &'static str {
        def(self).id
    }

    /// Merged or Closed: nothing more happens to the PR.
    pub fn has_ended(self) -> bool {
        def(self).end
    }

    /// The PR waits for you to answer: your call (a merge refused twice is the card's: `Card::needs_your_call`).
    pub fn needs_your_call(self) -> bool {
        match self {
            Pr::YourCall => true,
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
            | Pr::MergeRefused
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

    /// What the state acts on now. Draft (the check moves it out) and Held are yours, and Your call is yours but for one made by its check session, which leaves once its check is green; a state that runs a
    /// job waits for its done (In review also leaves when no pass is left to end it; Behind main and Conflicts with
    /// main also leave once the picture is level, for a PR rebased by hand or held by your session, whose job never
    /// ends). A PR left in Merging (one merge per repo at a check, the others wait) is compared again at the next
    /// check: it moves on when the picture no longer says merge. Merge refused goes back to Merging once per head, when
    /// the picture says ready. While GitHub has not answered on conflicts, no state moves: the next check reads again.
    pub fn takes(self, picture: &Picture) -> Option<Pr> {
        if !picture.sure() {
            return None;
        }
        match self {
            Pr::WaitsForGitHub | Pr::Merging => Some(picture.pick()).filter(|to| *to != self),
            Pr::Staged => (!picture.hold_push).then_some(Pr::Pushing),
            // The rebase's done is not the only way out: a PR rebased by hand, or one your session holds (the job
            // never runs), is level on the next picture and leaves, as the old app worked the state out again at each
            // check.
            Pr::BehindMain => (!picture.behind_main && !picture.conflicts)
                .then(|| picture.pick())
                .filter(|to| *to != self),
            Pr::ConflictsWithMain => (!picture.conflicts)
                .then(|| picture.pick())
                .filter(|to| *to != self),
            // With no pass queued, running or paused, nothing will end this state: another's PR waits; yours leaves
            // once its head is reviewed (a pass that ended on it, or a rebase that kept it), where the picture sends
            // it.
            Pr::InReview => (!picture.pass_active && (!picture.mine || picture.reviewed()))
                .then(|| picture.pick())
                .filter(|to| *to != self),
            // Your call by its check session's call alone leaves once that check is green at the head.
            Pr::YourCall => {
                (picture.check_called && picture.checks.failing == 0 && picture.checks.pending == 0)
                    .then(|| picture.pick())
                    .filter(|to| *to != self)
            }
            Pr::Draft
            | Pr::Fixing
            | Pr::Pushing
            | Pr::Held
            | Pr::CheckFailing
            | Pr::Reworking
            | Pr::Merged
            | Pr::Closed => None,
            // A refused merge is tried again once per head: it leaves where the picture sends it (ready: Merging).
            // When main moved under your PR, whatever the refusals at the head, it leaves to Behind main or
            // Conflicts with main, where its rebase or conflict session acts.
            Pr::MergeRefused => (picture.retry_merge
                || picture.mine && (picture.behind_main || picture.conflicts))
                .then(|| picture.pick())
                .filter(|to| *to != self),
        }
    }

    /// Where the done of the job that runs in this state leads; None when the outcome is not one of that job's.
    pub fn next(self, done: Outcome, picture: &Picture) -> Option<Pr> {
        if !Job::of(self).is_some_and(|job| job.outcomes().contains(&done)) {
            return None;
        }
        let p = picture.after(done);
        if p.merged || p.closed {
            return Some(p.pick());
        }
        Some(match done {
            Outcome::FixYourCall
            | Outcome::PushRefused
            | Outcome::RebaseYourCall
            | Outcome::ConflictYourCall
            | Outcome::CheckTold
            | Outcome::BuildYourCall => Pr::YourCall,
            Outcome::RebaseConflict => Pr::ConflictsWithMain,
            // Someone pushed meanwhile: the head moved, the review reads it again.
            Outcome::LeaseLost | Outcome::RebaseLeaseLost | Outcome::ConflictLeaseLost => {
                Pr::InReview
            }
            Outcome::Merged => Pr::Merged,
            Outcome::MergeRefused => Pr::MergeRefused,
            Outcome::ReviewFindings
            | Outcome::ReviewNothing
            | Outcome::FixStaged
            | Outcome::FixNothing
            | Outcome::Pushed
            | Outcome::Rebased
            | Outcome::Solved
            | Outcome::CheckFixStaged
            | Outcome::BuildStaged => match p.pick() {
                // GitHub has not answered on conflicts, or the same job again would find the same: wait for GitHub,
                // the next check reads the picture.
                again if again == self || !p.sure() => Pr::WaitsForGitHub,
                to => to,
            },
        })
    }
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

pub fn register(registry: &mut Registry) {
    registry.add(table());
    registry.add(crate::item::table());
}

#[cfg(test)]
#[path = "tests/pr.rs"]
mod tests;
