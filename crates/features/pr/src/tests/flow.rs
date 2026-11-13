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
                let to = state.next(*done, &picture);
                assert_eq!(
                    to.is_some(),
                    Job::of(*state).is_some_and(|job| job.outcomes().contains(done)),
                    "{state:?} {done:?}"
                );
                let Some(to) = to else { continue };
                let row = |who| event(&table, state.id(), to.id(), who);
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
    order.push(
        Picture {
            merged: true,
            ..p.clone()
        }
        .pick(),
    );
    order.push(
        Picture {
            closed: true,
            ..p.clone()
        }
        .pick(),
    );
    for clear in 0..7 {
        order.push(p.pick());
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
    order.push(p.pick());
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
        p.pick(),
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
        unread.pick(),
        Pr::InReview,
        "the review reads the answer first"
    );
    let read = Picture {
        debate_unread: false,
        findings: 0,
        ..unread.clone()
    };
    assert_eq!(
        read.pick(),
        Pr::WaitsForGitHub,
        "a finding under debate is not ready to merge"
    );
    let settled = Picture {
        debating: 0,
        ..read
    };
    assert_eq!(settled.pick(), Pr::Merging);
    let fix_too = Picture {
        findings: 1,
        debating: 0,
        debate_unread: false,
        ..unread
    };
    assert_eq!(
        fix_too.pick(),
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
    assert_eq!(ready.pick(), Pr::Merging);
    for (base, main) in [("release/1.0", "main"), ("main", "")] {
        let held = Picture {
            base: base.into(),
            main: main.into(),
            ..ready.clone()
        };
        assert_eq!(held.pick(), Pr::WaitsForGitHub, "{base} into {main:?}");
    }
}

#[test]
fn a_pr_left_in_merging_is_compared_again_at_the_next_check() {
    let ready = Picture {
        approvals: 1,
        ..mine()
    };
    assert_eq!(Pr::Merging.takes(&ready), None, "still ready: it stays");
    let behind = Picture {
        behind_main: true,
        ..ready.clone()
    };
    assert_eq!(Pr::Merging.takes(&behind), Some(Pr::BehindMain));
    let off = Picture {
        hold_merge: true,
        ..ready
    };
    assert_eq!(Pr::Merging.takes(&off), Some(Pr::WaitsForGitHub));
}

#[test]
fn a_pr_in_behind_main_leaves_when_the_picture_is_level_and_stays_while_behind() {
    let level = mine();
    assert_eq!(Pr::BehindMain.takes(&level), Some(Pr::WaitsForGitHub));
    let behind = Picture {
        behind_main: true,
        ..mine()
    };
    assert_eq!(
        Pr::BehindMain.takes(&behind),
        None,
        "still behind: it stays"
    );
    let new_head = Picture {
        head: "new".into(),
        ..mine()
    };
    assert_eq!(
        Pr::BehindMain.takes(&new_head),
        Some(Pr::InReview),
        "a head not reviewed yet goes to review (rebased by hand, a hold kept the job off)"
    );
}

#[test]
fn a_pr_in_conflicts_with_main_leaves_when_the_picture_has_no_conflict_and_stays_while_it_has() {
    let level = mine();
    assert_eq!(
        Pr::ConflictsWithMain.takes(&level),
        Some(Pr::WaitsForGitHub)
    );
    let conflicting = Picture {
        conflicts: true,
        ..mine()
    };
    assert_eq!(
        Pr::ConflictsWithMain.takes(&conflicting),
        None,
        "still conflicting"
    );
    let behind = Picture {
        behind_main: true,
        ..mine()
    };
    assert_eq!(
        Pr::ConflictsWithMain.takes(&behind),
        Some(Pr::BehindMain),
        "solved by hand but behind main again: the next state picks"
    );
    let new_head = Picture {
        head: "new".into(),
        ..mine()
    };
    assert_eq!(Pr::ConflictsWithMain.takes(&new_head), Some(Pr::InReview));
}

#[test]
fn only_a_state_that_waits_acts_on_the_picture() {
    let picture = Picture {
        findings: 1,
        ..mine()
    };
    for state in Pr::ALL {
        let acts = state.takes(&picture);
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
    assert_eq!(Pr::InReview.takes(&reviewed), Some(Pr::WaitsForGitHub));
    let running = Picture {
        pass_active: true,
        ..reviewed.clone()
    };
    assert_eq!(Pr::InReview.takes(&running), None, "a pass is left");
    let new_head = Picture {
        head: "new".into(),
        ..reviewed.clone()
    };
    assert_eq!(Pr::InReview.takes(&new_head), None, "a pass is still due");
    let theirs = Picture {
        mine: false,
        ..new_head
    };
    assert_eq!(Pr::InReview.takes(&theirs), Some(Pr::WaitsForGitHub));
    let ready = Picture {
        approvals: 1,
        ..reviewed
    };
    assert_eq!(Pr::InReview.takes(&ready), Some(Pr::Merging));
}

#[test]
fn a_rebase_that_went_through_ends_the_conflict_read_for_the_old_head() {
    let stale = Picture {
        behind_main: true,
        conflicts: true,
        ..mine()
    };
    assert_eq!(
        Pr::BehindMain.next(Outcome::Rebased, &stale),
        Some(Pr::WaitsForGitHub)
    );
    assert_eq!(
        Pr::BehindMain.next(Outcome::RebaseConflict, &stale),
        Some(Pr::ConflictsWithMain)
    );
}
