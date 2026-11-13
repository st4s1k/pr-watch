//! The PR's flow, as matches the compiler checks: which job a state runs, which facts it acts on now (`takes`), and
//! where a job's done leads (`next`). The priority picks one when the picture holds several things to do; a step that
//! runs is never interrupted, so `takes` is empty for every state that runs a job, except the two that a level picture
//! frees (Behind main, Conflicts with main) and In review.
use prw_core::table::{TableDef, Who};

use crate::event::PrEvent;
use crate::jobs::Job;
use crate::outcome::Outcome;
use crate::picture::Picture;
use crate::pr::Pr;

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

impl Picture {
    /// Whether the priority picks Fixing: findings, teammates' comments or a handed change are left to fix.
    pub fn needs_fix(&self) -> bool {
        self.pick() == Pr::Fixing
    }

    /// The highest thing to do: merged or closed; a conflict with main; staged fixes, pushed; behind main, rebased; a
    /// change you asked for, reworked; a failing check; findings and teammates' comments, fixed; a head not reviewed,
    /// reviewed; approved and green, merged. Another's PR is In review only while a pass of it is queued, running or
    /// paused; with none it waits.
    pub fn pick(&self) -> Pr {
        if self.merged {
            return Pr::Merged;
        }
        if self.closed {
            return Pr::Closed;
        }
        if !self.mine {
            return if self.pass_active && !self.reviewed() {
                Pr::InReview
            } else {
                Pr::WaitsForGitHub
            };
        }
        if self.conflicts {
            Pr::ConflictsWithMain
        } else if self.staged_fixes {
            if self.staged_unread {
                Pr::InReview
            } else if self.hold_push {
                Pr::Staged
            } else {
                Pr::Pushing
            }
        } else if self.behind_main {
            Pr::BehindMain
        } else if self.change_asked {
            Pr::Reworking
        } else if self.checks.failing > 0 && !self.rerun_due && !self.main_red {
            Pr::CheckFailing
        } else if self.debate_unread {
            // your session answered a finding: the review reads the answer before the fix session hears more
            Pr::InReview
        } else if self.findings > 0 || self.teammate_comments > 0 || self.handed > 0 {
            Pr::Fixing
        } else if !self.reviewed() {
            Pr::InReview
        } else if self.ready_to_merge() && !self.hold_merge {
            Pr::Merging
        } else {
            Pr::WaitsForGitHub
        }
    }

    /// The picture as the job that just ended leaves it: a rebase leaves the PR level with main, a push leaves a new
    /// head.
    fn after(&self, done: Outcome) -> Picture {
        let mut p = self.clone();
        match done {
            Outcome::ReviewFindings => {
                p.findings = p.findings.max(1);
                p.reviewed_now = Some(true);
            }
            Outcome::ReviewNothing => p.reviewed_now = Some(true),
            Outcome::FixStaged | Outcome::CheckFixStaged | Outcome::BuildStaged => {
                p.staged_fixes = true;
            }
            Outcome::Pushed => {
                // The push carried the fixes: the review reads the new head and what is still open.
                p.staged_fixes = false;
                p.findings = 0;
                p.teammate_comments = 0;
                p.handed = 0;
                p.reviewed_now = Some(false);
            }
            Outcome::LeaseLost => {
                p.staged_fixes = false;
                p.reviewed_now = Some(false);
            }
            Outcome::RebaseLeaseLost | Outcome::ConflictLeaseLost => p.reviewed_now = Some(false),
            // the facts say whether the new head is reviewed: it is when a rebase that changed no patch moved the
            // private review to it, or when the head did not move and was reviewed already
            Outcome::Rebased => {
                p.conflicts = false;
                p.behind_main = false;
                p.reviewed_now = None;
            }
            Outcome::Solved => {
                p.conflicts = false;
                p.behind_main = false;
                p.reviewed_now = Some(false);
            }
            Outcome::PushRefused
            | Outcome::FixNothing
            | Outcome::FixYourCall
            | Outcome::RebaseConflict
            | Outcome::RebaseYourCall
            | Outcome::ConflictYourCall
            | Outcome::CheckTold
            | Outcome::Merged
            | Outcome::MergeRefused
            | Outcome::BuildYourCall => {}
        }
        p
    }
}

impl Pr {
    /// What the state acts on now. Draft (the check moves it out), Held and Your call are yours; a state that runs a
    /// job waits for its done (In review also leaves when no pass is left to end it; Behind main and Conflicts with
    /// main also leave once the picture is level, for a PR rebased by hand or held by your session, whose job never
    /// ends). A PR left in Merging (one merge per repo at a check, the others wait) is compared again at the next
    /// check: it moves on when the picture no longer says merge.
    pub fn takes(self, picture: &Picture) -> Option<Pr> {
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
            Pr::Draft
            | Pr::Fixing
            | Pr::Pushing
            | Pr::YourCall
            | Pr::Held
            | Pr::CheckFailing
            | Pr::Reworking
            | Pr::MergeRefused
            | Pr::Merged
            | Pr::Closed => None,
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
                // The same job again would find the same: wait for GitHub, the next check reads the picture.
                again if again == self => Pr::WaitsForGitHub,
                to => to,
            },
        })
    }
}

/// The event that moves a key from `from` to `to` for `who`, if the table has such a row.
pub fn event(table: &TableDef, from: &str, to: &str, who: Who) -> Option<PrEvent> {
    table
        .rows
        .iter()
        .find(|row| row.from == Some(from) && row.to == to && who.is_among(row.by))
        .and_then(|row| PrEvent::parse(row.event))
}

#[cfg(test)]
#[path = "tests/flow.rs"]
mod tests;
