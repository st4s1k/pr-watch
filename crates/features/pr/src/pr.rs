use crate::cutread::CutHold;
use crate::engine::PR;
use crate::event::PrEvent;
use crate::fact::{Answer, Fact};
use crate::jobs::Job;
use crate::outcome::Outcome;
use crate::picture::Picture;
use prw_core::session::Kind;
use prw_core::state::{link, table_of, Link, State};
use prw_core::states;
use prw_core::table::{Expect, Limit, Mover, Owner, StateDef, TableDef, Who};
use prw_store::registry::Registry;

pub const LEGACY_WAITS_FOR_GITHUB: &str = "waits_for_github";

states!(Pr {
    Draft,
    InReview,
    Fixing,
    ChecksRunning,
    WaitsForApproval,
    ReadyToMerge,
    Pushing,
    Staged,
    YourCall,
    Held,
    BehindMain,
    ConflictsWithMain,
    CheckFailing,
    Reworking,
    Stopped,
    Merging,
    MergeRefused,
    Merged,
    Closed,
});

pub const fn def(state: Pr) -> StateDef {
    type M = Mover;
    let waits = StateDef::waits;
    match state {
        Pr::Draft => waits(
            "draft",
            "Draft",
            M::you("mark ready", Limit::Wait("you mark it ready")),
        ),
        Pr::InReview => waits(
            "in_review",
            "In review",
            M::session(Kind::Review, Limit::reread(10, "your_call"), "your_call"),
        ),
        Pr::Fixing => waits(
            "fixing",
            "Fixing",
            M::session(Kind::Fix, Limit::reread(70, "your_call"), "your_call"),
        ),
        Pr::ChecksRunning => waits(
            "checks_running",
            "Checks running",
            M::check(Owner::Github, "checks_settled", Limit::Remind),
        ),
        Pr::WaitsForApproval => waits(
            "waits_for_approval",
            "Waits for approval",
            M::check(Owner::Teammates, "approved", Limit::Remind),
        ),
        Pr::ReadyToMerge => waits(
            "ready_to_merge",
            "Ready to merge",
            M::you("merge or turn on Auto-merge", Limit::Remind),
        ),
        Pr::Pushing => waits(
            "pushing",
            "Pushing",
            M::timer(Limit::reread(55, "push_refused"), "your_call"),
        ),
        Pr::Staged => waits(
            "staged",
            "Staged",
            M::you("push or turn on Auto-push", Limit::Remind),
        ),
        Pr::YourCall => waits(
            "your_call",
            "Your call",
            M::you("fix, rebase, review or check again", Limit::Remind),
        ),
        Pr::Held => waits(
            "held",
            "Not reviewed",
            M::you("release or review now", Limit::Wait("you moved it here")),
        ),
        Pr::BehindMain => waits(
            "behind_main",
            "Behind main",
            M::timer(Limit::reread(25, "your_call"), "your_call"),
        ),
        Pr::ConflictsWithMain => waits(
            "conflicts_with_main",
            "Conflicts with main",
            M::session(Kind::Conflict, Limit::reread(200, "your_call"), "your_call"),
        ),
        Pr::CheckFailing => waits(
            "check_failing",
            "Check failing",
            M::session(Kind::Check, Limit::reread(60, "your_call"), "your_call"),
        ),
        Pr::Reworking => waits(
            "reworking",
            "Reworking",
            M::session(Kind::Build, Limit::reread(60, "your_call"), "your_call"),
        ),
        Pr::Stopped => waits("stopped", "Stopped", M::you("resume", Limit::Remind)),
        Pr::Merging => waits(
            "merging",
            "Merging",
            M::timer(Limit::reread(10, "your_call"), "your_call"),
        ),
        Pr::MergeRefused => waits(
            "merge_refused",
            "Merge refused",
            M::you("retry merge or rebase", Limit::Remind),
        ),
        Pr::Merged => StateDef::over("merged", "Merged"),
        Pr::Closed => StateDef::over("closed", "Closed"),
    }
}

const QUIET_FROM: [Pr; 4] = [
    Pr::InReview,
    Pr::ChecksRunning,
    Pr::WaitsForApproval,
    Pr::ReadyToMerge,
];

pub const STOPPABLE: [Pr; 4] = [
    Pr::Fixing,
    Pr::ConflictsWithMain,
    Pr::CheckFailing,
    Pr::Reworking,
];

const DRAWN_PICKS: [(Pr, Pr); 8] = [
    (Pr::ChecksRunning, Pr::WaitsForApproval),
    (Pr::WaitsForApproval, Pr::ReadyToMerge),
    (Pr::WaitsForApproval, Pr::Merging),
    (Pr::WaitsForApproval, Pr::Fixing),
    (Pr::WaitsForApproval, Pr::InReview),
    (Pr::ReadyToMerge, Pr::Merging),
    (Pr::Pushing, Pr::ChecksRunning),
    (Pr::Pushing, Pr::Fixing),
];

const CHECK: &[Who] = &[Who::Check];
const CHECK_OR_YOU: &[Who] = &[Who::Check, Who::You];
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

    fn parse(id: &str) -> Option<Self> {
        if id == LEGACY_WAITS_FOR_GITHUB {
            return Some(Pr::WaitsForApproval);
        }
        Self::ALL.iter().copied().find(|state| state.def().id == id)
    }

    fn links(self) -> &'static [Link<Pr>] {
        match self {
            Pr::Draft => {
                const {
                    &[
                        link(PrEvent::MarkedReady, Pr::InReview, CHECK_OR_YOU),
                        link(
                            PrEvent::MarkedReadyReviewed,
                            Pr::WaitsForApproval,
                            CHECK_OR_YOU,
                        ),
                        link(PrEvent::ChecksRunning, Pr::ChecksRunning, CHECK_OR_YOU).quiet(),
                        link(PrEvent::ReadyToMerge, Pr::ReadyToMerge, CHECK_OR_YOU).quiet(),
                        link(PrEvent::NewHead, Pr::InReview, APP).quiet(),
                    ]
                }
            }
            Pr::InReview => {
                const {
                    &[
                        link(PrEvent::Findings, Pr::Fixing, APP_OR_SESSION),
                        link(PrEvent::FixesStaged, Pr::Pushing, SESSION),
                        link(PrEvent::NothingOpen, Pr::WaitsForApproval, APP_OR_SESSION),
                        link(PrEvent::YourCall, Pr::YourCall, APP).quiet(),
                    ]
                }
            }
            Pr::Fixing => {
                const {
                    &[
                        link(PrEvent::FixesStaged, Pr::Staged, SESSION),
                        link(PrEvent::FixesStagedPush, Pr::Pushing, SESSION),
                        link(PrEvent::NothingOpen, Pr::WaitsForApproval, APP_OR_SESSION),
                        link(PrEvent::YourCall, Pr::YourCall, APP_OR_SESSION),
                    ]
                }
            }
            Pr::ChecksRunning | Pr::WaitsForApproval | Pr::ReadyToMerge => {
                const { &[link(PrEvent::RebaseAgain, Pr::BehindMain, YOU).quiet()] }
            }
            Pr::Merged => &[],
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
                        link(PrEvent::RebaseAgain, Pr::BehindMain, YOU_OR_APP),
                        link(PrEvent::CheckAgain, Pr::CheckFailing, YOU),
                    ]
                }
            }
            Pr::Held => const { &[link(PrEvent::Release, Pr::InReview, CHECK_OR_YOU)] },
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
            Pr::Stopped => {
                const {
                    &[
                        link(PrEvent::ResumeFixing, Pr::Fixing, YOU).quiet(),
                        link(PrEvent::ResumeConflicts, Pr::ConflictsWithMain, YOU).quiet(),
                        link(PrEvent::ResumeCheck, Pr::CheckFailing, YOU).quiet(),
                        link(PrEvent::ResumeRework, Pr::Reworking, YOU).quiet(),
                    ]
                }
            }
            Pr::Merging => {
                const {
                    &[
                        link(PrEvent::Squashed, Pr::Merged, APP),
                        link(PrEvent::Refused, Pr::MergeRefused, APP),
                        link(PrEvent::YourCall, Pr::YourCall, APP).quiet(),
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

    fn first() -> &'static [Link<Pr>] {
        const {
            &[
                link(PrEvent::SeenDraft, Pr::Draft, CHECK).quiet(),
                link(PrEvent::SeenOpen, Pr::WaitsForApproval, CHECK).quiet(),
                link(PrEvent::SeenReviewed, Pr::WaitsForApproval, CHECK).quiet(),
                link(PrEvent::ChecksRunning, Pr::ChecksRunning, CHECK).quiet(),
                link(PrEvent::ReadyToMerge, Pr::ReadyToMerge, CHECK).quiet(),
            ]
        }
    }

    fn shared() -> Vec<(Pr, Link<Pr>)> {
        let holds = QUIET_FROM.map(|from| {
            let hold = link(PrEvent::Hold, Pr::Held, YOU);
            (
                from,
                if matches!(from, Pr::InReview | Pr::WaitsForApproval) {
                    hold
                } else {
                    hold.quiet()
                },
            )
        });
        let stops = STOPPABLE.map(|from| (from, link(PrEvent::Stop, Pr::Stopped, YOU).quiet()));
        let picks = Pr::ALL.iter().copied().flat_map(|from| {
            let mut tos: Vec<Pr> = Vec::new();
            for fact in Fact::ALL {
                let to = from.target(fact);
                let wanted = from.answer(fact).moves() || Job::of(from).is_some();
                let allowed = to != from
                    && !def(to).end
                    && !matches!(
                        (from, to),
                        (Pr::MergeRefused, Pr::Merging) | (Pr::YourCall, Pr::BehindMain)
                    );
                if wanted && allowed && !tos.contains(&to) {
                    tos.push(to);
                }
            }
            tos.into_iter().map(move |to| {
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
        let drafts = Pr::ALL
            .iter()
            .filter(|&&state| !def(state).end && state != Pr::Draft)
            .map(|&from| (from, link(PrEvent::MadeDraft, Pr::Draft, CHECK).quiet()));
        holds
            .into_iter()
            .chain(stops)
            .chain(picks)
            .chain(ends)
            .chain(drafts)
            .collect()
    }
}

impl Pr {
    pub const fn id(self) -> &'static str {
        def(self).id
    }

    pub fn has_ended(self) -> bool {
        def(self).end
    }

    pub fn is_waiting(self) -> bool {
        matches!(
            self,
            Pr::ChecksRunning | Pr::WaitsForApproval | Pr::ReadyToMerge
        )
    }

    pub fn needs_your_call(self) -> bool {
        match self {
            Pr::YourCall => true,
            Pr::Draft
            | Pr::InReview
            | Pr::Fixing
            | Pr::ChecksRunning
            | Pr::WaitsForApproval
            | Pr::ReadyToMerge
            | Pr::Pushing
            | Pr::Staged
            | Pr::Held
            | Pr::BehindMain
            | Pr::ConflictsWithMain
            | Pr::CheckFailing
            | Pr::Reworking
            | Pr::Stopped
            | Pr::Merging
            | Pr::MergeRefused
            | Pr::Merged
            | Pr::Closed => false,
        }
    }

    pub fn holds_the_branch(self) -> bool {
        match self {
            Pr::BehindMain | Pr::ConflictsWithMain | Pr::Pushing | Pr::Staged | Pr::Stopped => true,
            Pr::Draft
            | Pr::InReview
            | Pr::Fixing
            | Pr::ChecksRunning
            | Pr::WaitsForApproval
            | Pr::ReadyToMerge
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

    pub fn answer(self, fact: Fact) -> Answer {
        match self {
            Pr::Fixing | Pr::Pushing | Pr::CheckFailing | Pr::Reworking => {
                Self::answer_unless_unsure(fact, Answer::Owner)
            }
            Pr::Draft | Pr::Held | Pr::Stopped => Self::answer_unless_unsure(fact, Answer::Yours),
            Pr::Merged | Pr::Closed => Self::answer_unless_unsure(fact, Answer::Wait),
            Pr::ChecksRunning | Pr::WaitsForApproval | Pr::ReadyToMerge => {
                self.answer_waiting(fact)
            }
            Pr::Merging => Self::answer_merging(fact),
            Pr::InReview => Self::answer_in_review(fact),
            Pr::BehindMain => Self::answer_behind_main(fact),
            Pr::ConflictsWithMain => Self::answer_conflicts_with_main(fact),
            Pr::Staged => Self::answer_staged(fact),
            Pr::YourCall | Pr::MergeRefused => Self::answer_your_call(fact),
        }
    }

    fn answer_unless_unsure(fact: Fact, other: Answer) -> Answer {
        match fact {
            Fact::Unsure => Answer::Wait,
            Fact::Merged
            | Fact::Closed
            | Fact::Conflicts
            | Fact::StagedUnread
            | Fact::StagedHeld
            | Fact::StagedPush
            | Fact::Behind
            | Fact::ChangeAsked
            | Fact::ChecksRed
            | Fact::Answered
            | Fact::Findings
            | Fact::Unreviewed
            | Fact::ChecksRunning
            | Fact::ReadyToMerge
            | Fact::ReadyToMergeHeld
            | Fact::WaitsForApproval => other,
        }
    }

    fn answer_waiting(self, fact: Fact) -> Answer {
        match fact {
            Fact::Merged | Fact::Closed | Fact::Unsure => Answer::Wait,
            _ if fact.state() == self => Answer::Wait,
            Fact::Conflicts | Fact::Behind => Answer::Twice,
            Fact::StagedUnread
            | Fact::StagedHeld
            | Fact::StagedPush
            | Fact::ChangeAsked
            | Fact::ChecksRed
            | Fact::Answered
            | Fact::Findings
            | Fact::Unreviewed
            | Fact::ChecksRunning
            | Fact::ReadyToMerge
            | Fact::ReadyToMergeHeld
            | Fact::WaitsForApproval => Answer::Take,
        }
    }

    fn answer_merging(fact: Fact) -> Answer {
        match fact {
            Fact::Merged | Fact::Closed | Fact::Unsure => Answer::Wait,
            Fact::ReadyToMerge => Answer::Owner,
            Fact::Conflicts | Fact::Behind => Answer::Twice,
            Fact::StagedUnread
            | Fact::StagedHeld
            | Fact::StagedPush
            | Fact::ChangeAsked
            | Fact::ChecksRed
            | Fact::Answered
            | Fact::Findings
            | Fact::Unreviewed
            | Fact::ChecksRunning
            | Fact::ReadyToMergeHeld
            | Fact::WaitsForApproval => Answer::Take,
        }
    }

    fn answer_in_review(fact: Fact) -> Answer {
        match fact {
            Fact::Merged | Fact::Closed | Fact::Unsure => Answer::Wait,
            Fact::Unreviewed | Fact::StagedUnread | Fact::Answered => Answer::Owner,
            Fact::Conflicts | Fact::Behind => Answer::Twice,
            Fact::StagedHeld
            | Fact::StagedPush
            | Fact::ChangeAsked
            | Fact::ChecksRed
            | Fact::Findings
            | Fact::ChecksRunning
            | Fact::ReadyToMerge
            | Fact::ReadyToMergeHeld
            | Fact::WaitsForApproval => Answer::Take,
        }
    }

    fn answer_behind_main(fact: Fact) -> Answer {
        match fact {
            Fact::Merged | Fact::Closed | Fact::Unsure => Answer::Wait,
            Fact::Conflicts | Fact::Behind => Answer::Owner,
            Fact::StagedUnread
            | Fact::StagedHeld
            | Fact::StagedPush
            | Fact::ChangeAsked
            | Fact::ChecksRed
            | Fact::Answered
            | Fact::Findings
            | Fact::Unreviewed
            | Fact::ChecksRunning
            | Fact::ReadyToMerge
            | Fact::ReadyToMergeHeld
            | Fact::WaitsForApproval => Answer::Take,
        }
    }

    fn answer_conflicts_with_main(fact: Fact) -> Answer {
        match fact {
            Fact::Merged | Fact::Closed | Fact::Unsure => Answer::Wait,
            Fact::Conflicts => Answer::Owner,
            Fact::Behind => Answer::Twice,
            Fact::StagedUnread
            | Fact::StagedHeld
            | Fact::StagedPush
            | Fact::ChangeAsked
            | Fact::ChecksRed
            | Fact::Answered
            | Fact::Findings
            | Fact::Unreviewed
            | Fact::ChecksRunning
            | Fact::ReadyToMerge
            | Fact::ReadyToMergeHeld
            | Fact::WaitsForApproval => Answer::Take,
        }
    }

    fn answer_staged(fact: Fact) -> Answer {
        match fact {
            Fact::Merged | Fact::Closed | Fact::Unsure => Answer::Wait,
            Fact::StagedHeld => Answer::Yours,
            Fact::Conflicts
            | Fact::StagedUnread
            | Fact::StagedPush
            | Fact::Behind
            | Fact::ChangeAsked
            | Fact::ChecksRed
            | Fact::Answered
            | Fact::Findings
            | Fact::Unreviewed
            | Fact::ChecksRunning
            | Fact::ReadyToMerge
            | Fact::ReadyToMergeHeld
            | Fact::WaitsForApproval => Answer::Take,
        }
    }

    fn answer_your_call(fact: Fact) -> Answer {
        match fact {
            Fact::Merged | Fact::Closed | Fact::Unsure => Answer::Wait,
            Fact::Conflicts | Fact::Behind => Answer::Twice,
            Fact::StagedUnread
            | Fact::StagedHeld
            | Fact::StagedPush
            | Fact::ChangeAsked
            | Fact::ChecksRed
            | Fact::Answered
            | Fact::Findings
            | Fact::Unreviewed
            | Fact::ChecksRunning
            | Fact::ReadyToMerge
            | Fact::ReadyToMergeHeld
            | Fact::WaitsForApproval => Answer::Take,
        }
    }

    fn holds(self, p: &Picture) -> bool {
        match self {
            Pr::InReview => p.pass.active || (p.mine && p.pass.coming && !p.reviewed()),
            Pr::YourCall => {
                if p.cut_hold == CutHold::CallOver {
                    return false;
                }
                if p.merge_flags.rebase_lifts && Fact::first(p) == Fact::Behind {
                    return false;
                }
                if Fact::first(p) == Fact::ReadyToMerge && !p.merge_flags.retry {
                    return true;
                }
                match p.called_for {
                    Some(noted) => {
                        !(Fact::first(p).is_gone(noted)
                            && p.last_fact.is_some_and(|last| last.is_gone(noted)))
                    }
                    None => {
                        !(p.check_flags.called && p.checks.failing == 0 && p.checks.pending == 0)
                    }
                }
            }
            Pr::MergeRefused => {
                !(p.merge_flags.retry
                    || p.mine && (p.main_diff.behind_main || p.main_diff.conflicts))
            }
            Pr::Staged => p.staged.hold_push,
            Pr::BehindMain => p.main_diff.behind_main || p.main_diff.conflicts,
            Pr::ConflictsWithMain => p.main_diff.conflicts,
            Pr::ChecksRunning
            | Pr::WaitsForApproval
            | Pr::ReadyToMerge
            | Pr::Draft
            | Pr::Fixing
            | Pr::Pushing
            | Pr::Held
            | Pr::CheckFailing
            | Pr::Reworking
            | Pr::Stopped
            | Pr::Merging
            | Pr::Merged
            | Pr::Closed => false,
        }
    }

    pub fn ends_with_its_owner(self) -> bool {
        matches!(self, Pr::Fixing | Pr::CheckFailing | Pr::Reworking)
    }

    fn answer_to(self, picture: &Picture, fact: Fact) -> Answer {
        let answer = self.answer(fact);
        if answer == Answer::Owner
            && picture.talk.owner_gone
            && self.ends_with_its_owner()
            && fact.state() != self
        {
            Answer::Twice
        } else {
            answer
        }
    }

    pub fn awaits_second_check(self, picture: &Picture) -> bool {
        let fact = Fact::first(picture);
        self.answer_to(picture, fact) == Answer::Twice && fact.awaits_second_check(picture)
    }

    pub fn moved_by(self, picture: &Picture) -> Option<Pr> {
        let fact = Fact::first(picture);
        let moves = match self.answer_to(picture, fact) {
            Answer::Take => true,
            Answer::Twice => picture.last_fact == Some(fact),
            Answer::Owner | Answer::Yours | Answer::Wait => false,
        };
        if !moves || self.holds(picture) {
            return None;
        }
        Some(if self.lost_its_change(picture) {
            Pr::YourCall
        } else {
            self.target(fact)
        })
    }

    pub(crate) fn lost_its_change(self, picture: &Picture) -> bool {
        self == Pr::Reworking && !picture.staged.fixes
    }

    #[must_use]
    pub fn target(self, fact: Fact) -> Pr {
        if self == Pr::Staged {
            Pr::Pushing
        } else {
            fact.state()
        }
    }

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
            | Outcome::BuildStaged => match Fact::known(&p) {
                fact if fact.state() == self || !p.sure() || fact.awaits_second_check(&p) => {
                    if p.checks_pending() {
                        Pr::ChecksRunning
                    } else {
                        Pr::WaitsForApproval
                    }
                }
                fact => fact.state(),
            },
        })
    }
}

const OPEN_FACTS: &[&str] = &["open", "conflicts", "failing"];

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
    registry.add(prw_store::keep::say_table());
}

#[cfg(test)]
#[path = "tests/pr.rs"]
mod tests;
