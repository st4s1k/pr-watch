//! What a PR's picture says first (the priority of 2026-10-29), and how each state answers it. The answer of a state to
//! a fact is one `match` in `Pr::answer`; the door's app rows come from it.
use crate::picture::Picture;
use crate::pr::Pr;

/// The first thing a picture says, highest first. GitHub's facts, then ours, then level.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fact {
    Merged,
    Closed,
    Conflicts,
    /// Staged fixes the private review has not read.
    StagedUnread,
    /// Staged fixes you hold back from the push.
    StagedHeld,
    /// Staged fixes, ready to push.
    StagedPush,
    /// GitHub has not answered on `mergeable`: nothing below it is known.
    Unsure,
    Behind,
    /// A change you asked for is open.
    ChangeAsked,
    ChecksRed,
    /// Your session answered a finding; the review reads the answer first.
    Answered,
    /// Findings, teammates' comments or handed changes are left to fix.
    Findings,
    /// A head not reviewed, or a teammate's pass queued.
    Unreviewed,
    /// Approved and green.
    ReadyToMerge,
    /// Nothing is left to do.
    Level,
}

/// How a state answers a fact the picture shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Answer {
    /// The PR moves to the fact's state.
    Take,
    /// The session or job of the state owns it: a running step is never interrupted.
    Owner,
    /// You own it (Draft, Quiet, Staged held).
    Yours,
    /// The next check reads again.
    Wait,
}

impl Fact {
    /// Every fact, in the priority.
    pub const ALL: [Fact; 15] = [
        Fact::Merged,
        Fact::Closed,
        Fact::Conflicts,
        Fact::StagedUnread,
        Fact::StagedHeld,
        Fact::StagedPush,
        Fact::Unsure,
        Fact::Behind,
        Fact::ChangeAsked,
        Fact::ChecksRed,
        Fact::Answered,
        Fact::Findings,
        Fact::Unreviewed,
        Fact::ReadyToMerge,
        Fact::Level,
    ];

    /// The first fact of a picture: Unsure while GitHub has not answered on `mergeable` (unless a fact above it decides:
    /// merged, closed, another's PR, staged fixes), else the first known one.
    pub fn first(picture: &Picture) -> Fact {
        if picture.sure() {
            Fact::known(picture)
        } else {
            Fact::Unsure
        }
    }

    /// The highest thing to do: merged or closed; a conflict with main; staged fixes, pushed; behind main, rebased; a
    /// change you asked for, reworked; a failing check; findings and teammates' comments, fixed; a head not reviewed,
    /// reviewed; approved and green, merged. Another's PR is In review only while a pass of it is queued, running or
    /// paused; with none it waits.
    pub(crate) fn known(p: &Picture) -> Fact {
        if p.merged {
            return Fact::Merged;
        }
        if p.closed {
            return Fact::Closed;
        }
        if !p.mine {
            return if p.pass_active && !p.reviewed() {
                Fact::Unreviewed
            } else {
                Fact::Level
            };
        }
        if p.conflicts {
            Fact::Conflicts
        } else if p.staged_fixes {
            if p.staged_unread {
                Fact::StagedUnread
            } else if p.hold_push {
                Fact::StagedHeld
            } else {
                Fact::StagedPush
            }
        } else if p.behind_main {
            Fact::Behind
        } else if p.change_asked {
            Fact::ChangeAsked
        } else if p.checks.failing > 0 && !p.rerun_due && !p.main_red {
            Fact::ChecksRed
        } else if p.debate_unread {
            Fact::Answered
        } else if p.findings > 0 || p.teammate_comments > 0 || p.handed > 0 {
            Fact::Findings
        } else if !p.reviewed() {
            Fact::Unreviewed
        } else if p.ready_to_merge() && !p.hold_merge {
            Fact::ReadyToMerge
        } else {
            Fact::Level
        }
    }

    /// The state the fact picks.
    pub fn state(self) -> Pr {
        match self {
            Fact::Merged => Pr::Merged,
            Fact::Closed => Pr::Closed,
            Fact::Conflicts => Pr::ConflictsWithMain,
            Fact::StagedUnread | Fact::Answered | Fact::Unreviewed => Pr::InReview,
            Fact::StagedHeld => Pr::Staged,
            Fact::StagedPush => Pr::Pushing,
            Fact::Behind => Pr::BehindMain,
            Fact::ChangeAsked => Pr::Reworking,
            Fact::ChecksRed => Pr::CheckFailing,
            Fact::Findings => Pr::Fixing,
            Fact::ReadyToMerge => Pr::Merging,
            Fact::Unsure | Fact::Level => Pr::WaitsForGitHub,
        }
    }
}

#[cfg(test)]
#[path = "tests/fact.rs"]
mod tests;
