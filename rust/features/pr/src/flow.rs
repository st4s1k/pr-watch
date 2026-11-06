//! The PR's flow, as matches the compiler checks: which job a state runs, which facts it acts on now (`takes`), and
//! where a job's done leads (`next`). The priority picks one when the picture holds several things to do; a step that
//! runs is never interrupted, so `takes` is empty for every state that runs a job, except the two that a level picture
//! frees (Behind main, Conflicts with main) and In review.
use prw_core::table::{TableDef, Who};

use crate::outcome::Outcome;
use crate::picture::Picture;
use crate::pr::Pr;

/// The kind of job a state runs (its id starts the job's id); None: the state runs none.
pub fn job_kind(state: Pr) -> Option<&'static str> {
    match state {
        Pr::InReview => Some("review"),
        Pr::Fixing => Some("fix"),
        Pr::Pushing => Some("push"),
        Pr::BehindMain => Some("rebase"),
        Pr::ConflictsWithMain => Some("conflict"),
        Pr::CheckFailing => Some("check"),
        Pr::Reworking => Some("build"),
        Pr::Merging => Some("merge"),
        Pr::Draft
        | Pr::WaitsForGitHub
        | Pr::Staged
        | Pr::YourCall
        | Pr::Held
        | Pr::MergeRefused
        | Pr::Merged
        | Pr::Closed => None,
    }
}

/// The event that leads into `to` when the app picks it from the picture.
pub fn entering(to: Pr) -> &'static str {
    match to {
        Pr::ConflictsWithMain => "conflicts",
        Pr::Pushing => "push",
        Pr::BehindMain => "main_moved",
        Pr::Reworking => "change_asked",
        Pr::CheckFailing => "check_failed",
        Pr::Fixing => "findings",
        Pr::InReview => "new_head",
        Pr::Merging => "approved_and_green",
        Pr::WaitsForGitHub => "nothing_open",
        Pr::Draft => "marked_ready",
        Pr::Staged => "push_held",
        Pr::YourCall => "your_call",
        Pr::Held => "hold",
        Pr::MergeRefused => "refused",
        Pr::Merged => "merged",
        Pr::Closed => "closed",
    }
}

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

/// The highest thing to do: merged or closed; a conflict with main; staged fixes, pushed; behind main, rebased; a
/// change you asked for, reworked; a failing check; findings and teammates' comments, fixed; a head not reviewed,
/// reviewed; approved and green, merged. Another's PR is In review only while a pass of it is queued, running or
/// paused; with none it waits.
pub fn pick(picture: &Picture) -> Pr {
    if picture.merged {
        return Pr::Merged;
    }
    if picture.closed {
        return Pr::Closed;
    }
    if !picture.mine {
        return if picture.pass_active && !picture.reviewed() {
            Pr::InReview
        } else {
            Pr::WaitsForGitHub
        };
    }
    if picture.conflicts {
        Pr::ConflictsWithMain
    } else if picture.staged_fixes {
        if picture.staged_unread {
            Pr::InReview
        } else if picture.hold_push {
            Pr::Staged
        } else {
            Pr::Pushing
        }
    } else if picture.behind_main {
        Pr::BehindMain
    } else if picture.change_asked {
        Pr::Reworking
    } else if picture.checks.failing > 0 && !picture.rerun_due && !picture.main_red {
        Pr::CheckFailing
    } else if picture.debate_unread {
        // your session answered a finding: the review reads the answer before the fix session hears more
        Pr::InReview
    } else if picture.findings > 0 || picture.teammate_comments > 0 || picture.handed > 0 {
        Pr::Fixing
    } else if !picture.reviewed() {
        Pr::InReview
    } else if picture.ready_to_merge() && !picture.hold_merge {
        Pr::Merging
    } else {
        Pr::WaitsForGitHub
    }
}

/// What the state acts on now. Draft (the check moves it out), Held and Your call are yours; a state that runs a job
/// waits for its done (In review also leaves when no pass is left to end it; Behind main and Conflicts with main
/// also leave once the picture is level, for a PR rebased by hand or held by your session, whose job never ends). A
/// PR left in Merging (one merge per repo at a check, the others wait) is compared again at the next check: it moves
/// on when the picture no longer says merge.
pub fn takes(state: Pr, picture: &Picture) -> Option<Pr> {
    match state {
        Pr::WaitsForGitHub | Pr::Merging => Some(pick(picture)).filter(|to| *to != state),
        Pr::Staged => (!picture.hold_push).then_some(Pr::Pushing),
        // The rebase's done is not the only way out: a PR rebased by hand, or one your session holds (the job never
        // runs), is level on the next picture and leaves, as the old app worked the state out again at each check.
        Pr::BehindMain => (!picture.behind_main && !picture.conflicts)
            .then(|| pick(picture))
            .filter(|to| *to != state),
        Pr::ConflictsWithMain => (!picture.conflicts)
            .then(|| pick(picture))
            .filter(|to| *to != state),
        // With no pass queued, running or paused, nothing will end this state: another's PR waits; yours leaves once
        // its head is reviewed (a pass that ended on it, or a rebase that kept it), where the picture sends it.
        Pr::InReview => (!picture.pass_active && (!picture.mine || picture.reviewed()))
            .then(|| pick(picture))
            .filter(|to| *to != state),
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

/// The picture as the job that just ended leaves it: a rebase leaves the PR level with main, a push leaves a new head.
fn after(done: Outcome, picture: &Picture) -> Picture {
    let mut p = picture.clone();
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
        // the facts say whether the new head is reviewed: it is when a rebase that changed no patch moved the private
        // review to it, or when the head did not move and was reviewed already
        Outcome::Rebased => {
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

/// Where the done of the job that runs in `state` leads; None when the outcome is not one of that job's.
pub fn next(state: Pr, done: Outcome, picture: &Picture) -> Option<Pr> {
    if job_kind(state) != Some(done.kind()) {
        return None;
    }
    let p = after(done, picture);
    if p.merged || p.closed {
        return Some(pick(&p));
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
        Outcome::LeaseLost | Outcome::RebaseLeaseLost | Outcome::ConflictLeaseLost => Pr::InReview,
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
        | Outcome::BuildStaged => match pick(&p) {
            // The same job again would find the same: wait for GitHub, the next check reads the picture.
            again if again == state => Pr::WaitsForGitHub,
            to => to,
        },
    })
}

/// The event that moves a key from `from` to `to` for `who`, if the table has such a row.
pub fn event(table: &TableDef, from: &str, to: &str, who: Who) -> Option<&'static str> {
    table
        .rows
        .iter()
        .find(|row| row.from == Some(from) && row.to == to && row.by.contains(&who))
        .map(|row| row.event)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::picture::{Checks, Review};

    fn mine() -> Picture {
        Picture {
            mine: true,
            head: "h".into(),
            base: "main".into(),
            main: "main".into(),
            reviews: vec![Review {
                mine: true,
                head: "h".into(),
                ..Review::default()
            }],
            ..Picture::default()
        }
    }

    /// One picture for each thing the priority can pick, and a quiet one.
    fn pictures() -> Vec<Picture> {
        let with = |change: fn(&mut Picture)| {
            let mut p = mine();
            change(&mut p);
            p
        };
        vec![
            mine(),
            with(|p| p.conflicts = true),
            with(|p| p.staged_fixes = true),
            with(|p| {
                p.staged_fixes = true;
                p.hold_push = true;
            }),
            with(|p| p.behind_main = true),
            with(|p| p.change_asked = true),
            with(|p| p.checks.failing = 1),
            with(|p| p.findings = 1),
            with(|p| p.head = "new".into()),
            with(|p| p.approvals = 1),
            with(|p| p.merged = true),
            with(|p| p.closed = true),
        ]
    }

    #[test]
    fn every_pair_of_state_and_outcome_has_its_next() {
        let table = crate::pr::table();
        let mut reached = Vec::new();
        for state in Pr::ALL {
            for done in Outcome::ALL {
                for picture in pictures() {
                    let to = next(*state, *done, &picture);
                    assert_eq!(
                        to.is_some(),
                        job_kind(*state) == Some(done.kind()),
                        "{state:?} {done:?}"
                    );
                    let Some(to) = to else { continue };
                    let row = |who| event(&table, crate::pr::id(*state), crate::pr::id(to), who);
                    assert!(
                        to == *state || row(Who::App).is_some() || row(Who::Check).is_some(),
                        "{state:?} {done:?} leads to {to:?}: the table has no row"
                    );
                    reached.push(to);
                }
            }
        }
        for pick in PICKS {
            assert!(
                reached.contains(&pick),
                "{pick:?} is never the next of a done"
            );
        }
    }

    #[test]
    fn the_priority_picks_the_highest() {
        let busy = Picture {
            conflicts: true,
            staged_fixes: true,
            behind_main: true,
            change_asked: true,
            checks: Checks {
                failing: 1,
                pending: 0,
                ..Checks::default()
            },
            findings: 1,
            approvals: 1,
            head: "new".into(),
            ..mine()
        };
        let mut p = busy.clone();
        let mut order = Vec::new();
        order.push(pick(&Picture {
            merged: true,
            ..p.clone()
        }));
        order.push(pick(&Picture {
            closed: true,
            ..p.clone()
        }));
        for clear in 0..7 {
            order.push(pick(&p));
            match clear {
                0 => p.conflicts = false,
                1 => p.staged_fixes = false,
                2 => p.behind_main = false,
                3 => p.change_asked = false,
                4 => p.checks.failing = 0,
                5 => p.findings = 0,
                _ => p.head = "h".into(),
            }
        }
        order.push(pick(&p));
        assert_eq!(
            order,
            [
                Pr::Merged,
                Pr::Closed,
                Pr::ConflictsWithMain,
                Pr::Pushing,
                Pr::BehindMain,
                Pr::Reworking,
                Pr::CheckFailing,
                Pr::Fixing,
                Pr::InReview,
                Pr::Merging
            ]
        );
        p.change_asked = true;
        assert_eq!(
            pick(&p),
            Pr::Reworking,
            "the merge holds while a change is open"
        );
    }

    #[test]
    fn an_answer_the_review_has_not_read_is_picked_before_fixing_and_a_debate_holds_the_merge() {
        let unread = Picture {
            findings: 1,
            debating: 1,
            debate_unread: true,
            approvals: 1,
            ..mine()
        };
        assert_eq!(
            pick(&unread),
            Pr::InReview,
            "the review reads the answer first"
        );
        let read = Picture {
            debate_unread: false,
            findings: 0,
            ..unread.clone()
        };
        assert_eq!(
            pick(&read),
            Pr::WaitsForGitHub,
            "a finding under debate is not ready to merge"
        );
        let settled = Picture {
            debating: 0,
            ..read
        };
        assert_eq!(pick(&settled), Pr::Merging);
        let fix_too = Picture {
            findings: 1,
            debating: 0,
            debate_unread: false,
            ..unread
        };
        assert_eq!(
            pick(&fix_too),
            Pr::Fixing,
            "an open finding is still the fix session's"
        );
    }

    #[test]
    fn a_pr_into_another_branch_or_before_the_default_branch_is_read_is_never_picked_to_merge() {
        let ready = Picture {
            approvals: 1,
            ..mine()
        };
        assert_eq!(pick(&ready), Pr::Merging);
        for (base, main) in [("release/1.0", "main"), ("main", "")] {
            let held = Picture {
                base: base.into(),
                main: main.into(),
                ..ready.clone()
            };
            assert_eq!(pick(&held), Pr::WaitsForGitHub, "{base} into {main:?}");
        }
    }

    #[test]
    fn a_pr_left_in_merging_is_compared_again_at_the_next_check() {
        let ready = Picture {
            approvals: 1,
            ..mine()
        };
        assert_eq!(takes(Pr::Merging, &ready), None, "still ready: it stays");
        let behind = Picture {
            behind_main: true,
            ..ready.clone()
        };
        assert_eq!(takes(Pr::Merging, &behind), Some(Pr::BehindMain));
        let off = Picture {
            hold_merge: true,
            ..ready
        };
        assert_eq!(takes(Pr::Merging, &off), Some(Pr::WaitsForGitHub));
    }

    #[test]
    fn a_pr_in_behind_main_leaves_when_the_picture_is_level_and_stays_while_behind() {
        let level = mine();
        assert_eq!(takes(Pr::BehindMain, &level), Some(Pr::WaitsForGitHub));
        let behind = Picture {
            behind_main: true,
            ..mine()
        };
        assert_eq!(
            takes(Pr::BehindMain, &behind),
            None,
            "still behind: it stays"
        );
        let new_head = Picture {
            head: "new".into(),
            ..mine()
        };
        assert_eq!(
            takes(Pr::BehindMain, &new_head),
            Some(Pr::InReview),
            "a head not reviewed yet goes to review (rebased by hand, a hold kept the job off)"
        );
    }

    #[test]
    fn a_pr_in_conflicts_with_main_leaves_when_the_picture_has_no_conflict_and_stays_while_it_has()
    {
        let level = mine();
        assert_eq!(
            takes(Pr::ConflictsWithMain, &level),
            Some(Pr::WaitsForGitHub)
        );
        let conflicting = Picture {
            conflicts: true,
            ..mine()
        };
        assert_eq!(
            takes(Pr::ConflictsWithMain, &conflicting),
            None,
            "still conflicting"
        );
        let behind = Picture {
            behind_main: true,
            ..mine()
        };
        assert_eq!(
            takes(Pr::ConflictsWithMain, &behind),
            Some(Pr::BehindMain),
            "solved by hand but behind main again: the next state picks"
        );
        let new_head = Picture {
            head: "new".into(),
            ..mine()
        };
        assert_eq!(takes(Pr::ConflictsWithMain, &new_head), Some(Pr::InReview));
    }

    #[test]
    fn only_a_state_that_waits_acts_on_the_picture() {
        let picture = Picture {
            findings: 1,
            ..mine()
        };
        for state in Pr::ALL {
            let acts = takes(*state, &picture);
            // In review leaves too: the head is reviewed and no pass is left to end the state; so do Behind main and
            // Conflicts with main, whose picture is level
            let want = if matches!(
                state,
                Pr::WaitsForGitHub
                    | Pr::Merging
                    | Pr::InReview
                    | Pr::BehindMain
                    | Pr::ConflictsWithMain
            ) {
                Some(Pr::Fixing)
            } else if *state == Pr::Staged {
                Some(Pr::Pushing)
            } else {
                None
            };
            assert_eq!(acts, want, "{state:?}");
        }
    }

    #[test]
    fn in_review_leaves_only_when_no_pass_is_left_to_end_it() {
        let reviewed = mine();
        assert_eq!(takes(Pr::InReview, &reviewed), Some(Pr::WaitsForGitHub));
        let running = Picture {
            pass_active: true,
            ..reviewed.clone()
        };
        assert_eq!(takes(Pr::InReview, &running), None, "a pass is left");
        let new_head = Picture {
            head: "new".into(),
            ..reviewed.clone()
        };
        assert_eq!(takes(Pr::InReview, &new_head), None, "a pass is still due");
        let theirs = Picture {
            mine: false,
            ..new_head
        };
        assert_eq!(takes(Pr::InReview, &theirs), Some(Pr::WaitsForGitHub));
        let ready = Picture {
            approvals: 1,
            ..reviewed
        };
        assert_eq!(takes(Pr::InReview, &ready), Some(Pr::Merging));
    }
}
