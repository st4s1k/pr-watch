use super::*;
use crate::picture::tests::mine;

#[test]
fn every_state_has_links_with_a_sender_and_every_event_has_a_link() {
    prw_core::state::sound::<Pr>().unwrap();
}

#[test]
fn the_tables_are_whole() {
    let mut registry = Registry::default();
    register(&mut registry);
    assert_eq!(registry.names(), ["pr", "item"]);
    for table in registry.tables() {
        table.check().unwrap();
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
    let table = table();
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
                let row = |who| PrEvent::between(&table, state.id(), to.id(), who);
                assert!(
                    to == *state || row(Who::App).is_some() || row(Who::Check).is_some(),
                    "{state:?} {done:?} leads to {to:?}: the table has no row"
                );
                reached.push(to);
            }
        }
    }
    for pick in Pr::PICKS {
        assert!(
            reached.contains(&pick),
            "{pick:?} is never the next of a done"
        );
    }
}

#[test]
fn your_call_by_the_check_session_leaves_once_its_checks_are_green() {
    let green = Picture {
        check_called: true,
        ..mine()
    };
    assert_eq!(Pr::YourCall.takes(&green), Some(green.pick()));
    let failing = Picture {
        checks: crate::picture::Checks {
            failing: 1,
            ..Default::default()
        },
        ..green.clone()
    };
    assert_eq!(Pr::YourCall.takes(&failing), None);
    let pending = Picture {
        checks: crate::picture::Checks {
            pending: 1,
            ..Default::default()
        },
        ..green
    };
    assert_eq!(Pr::YourCall.takes(&pending), None);
    assert_eq!(
        Pr::YourCall.takes(&mine()),
        None,
        "another call stays yours"
    );
}

#[test]
fn a_refused_merge_is_taken_back_to_merging_once_per_head() {
    let ready = Picture {
        approvals: 1,
        retry_merge: true,
        ..mine()
    };
    assert_eq!(Pr::MergeRefused.takes(&ready), Some(Pr::Merging));
    let tried = Picture {
        retry_merge: false,
        ..ready.clone()
    };
    assert_eq!(Pr::MergeRefused.takes(&tried), None);
    let behind = Picture {
        behind_main: true,
        ..ready
    };
    assert_eq!(Pr::MergeRefused.takes(&behind), Some(Pr::BehindMain));
}

#[test]
fn a_refused_merge_whose_base_moved_leaves_at_any_refusal_count() {
    let tried = Picture {
        approvals: 1,
        retry_merge: false,
        ..mine()
    };
    assert_eq!(Pr::MergeRefused.takes(&tried), None);
    let behind = Picture {
        behind_main: true,
        ..tried.clone()
    };
    assert_eq!(Pr::MergeRefused.takes(&behind), Some(Pr::BehindMain));
    let clash = Picture {
        conflicts: true,
        ..tried
    };
    assert_eq!(Pr::MergeRefused.takes(&clash), Some(Pr::ConflictsWithMain));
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
fn unsure_after_conflicting_keeps_conflicts_with_main() {
    let unsure = Picture {
        unsure: true,
        ..mine()
    };
    assert_eq!(Pr::ConflictsWithMain.takes(&unsure), None);
}

#[test]
fn unsure_after_a_base_change_keeps_every_state() {
    let unsure = Picture {
        unsure: true,
        approvals: 1,
        ..mine()
    };
    for state in Pr::ALL {
        assert_eq!(state.takes(&unsure), None, "{state:?}");
    }
}

#[test]
fn a_push_still_wins_over_unsure() {
    let staged = Picture {
        unsure: true,
        staged_fixes: true,
        ..mine()
    };
    assert_eq!(Pr::WaitsForGitHub.takes(&staged), Some(Pr::Pushing));
}

#[test]
fn a_done_job_on_an_unsure_picture_waits_for_github_not_for_a_level_pick() {
    let approved = Picture {
        approvals: 1,
        ..mine()
    };
    assert_eq!(
        Pr::InReview.next(Outcome::ReviewNothing, &approved),
        Some(Pr::Merging)
    );
    let unsure = Picture {
        unsure: true,
        ..approved
    };
    assert_eq!(
        Pr::InReview.next(Outcome::ReviewNothing, &unsure),
        Some(Pr::WaitsForGitHub)
    );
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

#[test]
fn held_is_a_wait_set_aside_by_you() {
    let held = def(Pr::Held);
    assert!(matches!(held.limit, Some(Limit::Wait("you set it aside"))));
    assert_eq!(held.word, "Quiet");
    assert_eq!(held.id, "held", "the id the rows and the history keep");
    assert!(!held.reminds());
}

#[test]
fn only_in_review_and_waits_for_github_take_hold() {
    let table = table_of::<Pr>();
    let takes = |state: Pr| table.row(Some(state.id()), "hold", Who::You).is_some();
    for state in Pr::ALL {
        let expected = matches!(state, Pr::InReview | Pr::WaitsForGitHub);
        assert_eq!(takes(*state), expected, "{state:?}");
    }
    assert!(table.row(Some("held"), "release", Who::You).is_some());
}
