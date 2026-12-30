use super::*;
use crate::fact::{Answer, Fact};
use crate::picture::tests::{approved, mine};
use crate::picture::{
    CheckFlags, MainDiff, MergeFlags, PassFlags, PrFlags, StagedFlags, TalkFlags,
};

#[test]
fn every_state_has_links_with_a_sender_and_every_event_has_a_link() {
    prw_core::state::sound::<Pr>().unwrap();
}

#[test]
fn the_tables_are_whole() {
    let mut registry = Registry::default();
    register(&mut registry);
    assert_eq!(registry.names(), ["pr", "item", "say"]);
    for table in registry.tables() {
        table.check().unwrap();
    }
}

fn pictures() -> Vec<Picture> {
    let with = |change: fn(&mut Picture)| {
        let mut p = mine();
        change(&mut p);
        p
    };
    vec![
        mine(),
        with(|p| p.main_diff.conflicts = true),
        with(|p| {
            p.main_diff.conflicts = true;
            p.last_fact = Some(Fact::Conflicts);
        }),
        with(|p| p.staged.fixes = true),
        with(|p| {
            p.staged.fixes = true;
            p.staged.hold_push = true;
        }),
        with(|p| p.main_diff.behind_main = true),
        with(|p| {
            p.main_diff.behind_main = true;
            p.last_fact = Some(Fact::Behind);
        }),
        with(|p| p.talk.change_asked = true),
        with(|p| p.checks.failing = 1),
        with(|p| p.findings = 1),
        with(|p| p.head = "bbbb002".parse().ok()),
        with(|p| p.checks.pending = 1),
        approved(mine()),
        Picture {
            merge_flags: MergeFlags {
                hold: true,
                ..Default::default()
            },
            ..approved(mine())
        },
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
    for pick in Fact::ALL
        .into_iter()
        .map(Fact::state)
        .filter(|to| !matches!(to, Pr::Merged | Pr::Closed))
    {
        assert!(
            reached.contains(&pick),
            "{pick:?} is never the next of a done"
        );
    }
}

#[test]
fn your_call_by_the_check_session_leaves_once_its_checks_are_green() {
    let green = Picture {
        check_flags: CheckFlags {
            called: true,
            ..Default::default()
        },
        ..mine()
    };
    assert_eq!(Pr::YourCall.moved_by(&green), Some(green.pick()));
    let failing = Picture {
        checks: crate::picture::Checks {
            failing: 1,
            ..Default::default()
        },
        ..green.clone()
    };
    assert_eq!(Pr::YourCall.moved_by(&failing), None);
    let pending = Picture {
        checks: crate::picture::Checks {
            pending: 1,
            ..Default::default()
        },
        ..green
    };
    assert_eq!(Pr::YourCall.moved_by(&pending), None);
    assert_eq!(
        Pr::YourCall.moved_by(&mine()),
        None,
        "another call stays yours"
    );
}

#[test]
fn teammate_pr_stuck_in_your_call_without_call_reason_settles_to_waits_for_approval() {
    let teammate = Picture {
        mine: false,
        ..mine()
    };
    assert_eq!(Fact::first(&teammate), Fact::WaitsForApproval);
    assert_eq!(
        Pr::YourCall.moved_by(&teammate),
        Some(Pr::WaitsForApproval),
        "teammate PR with no call reason and no active pass is not held in YourCall"
    );

    let pending = Picture {
        checks: crate::picture::Checks {
            pending: 1,
            ..Default::default()
        },
        ..teammate.clone()
    };
    assert_eq!(Pr::YourCall.moved_by(&pending), Some(Pr::ChecksRunning));

    let active_pass = Picture {
        pass: PassFlags {
            active: true,
            ..Default::default()
        },
        ..teammate.clone()
    };
    assert_eq!(
        Pr::YourCall.moved_by(&active_pass),
        None,
        "active review pass keeps holding YourCall"
    );

    let (path, mut conn, reg) = pr_world("teammate-your-call-settle", Pr::YourCall);
    let dir = prw_types::statedir::StateDir::new(&path);
    let mut ctx = crate::engine::Ctx::at(&mut conn, &reg, &dir, 2_000);
    let pic = Picture {
        key: "acme-orders#901".into(),
        mine: false,
        ..mine()
    };
    crate::pictures::Pictures::of(&[pic])
        .apply(&mut ctx)
        .unwrap();
    let settled = crate::request::PullRequest::read(&ctx, "acme-orders#901")
        .unwrap()
        .unwrap();
    assert_eq!(settled.state(), Pr::WaitsForApproval);
    drop(conn);
    let _ = std::fs::remove_dir_all(path);
}

#[test]
fn a_refused_merge_is_taken_back_to_merging_once_per_head() {
    let ready = Picture {
        merge_flags: MergeFlags {
            retry: true,
            ..Default::default()
        },
        ..approved(mine())
    };
    assert_eq!(Pr::MergeRefused.moved_by(&ready), Some(Pr::Merging));
    let tried = Picture {
        merge_flags: MergeFlags {
            retry: false,
            ..ready.merge_flags
        },
        ..ready.clone()
    };
    assert_eq!(Pr::MergeRefused.moved_by(&tried), None);
    let behind = Picture {
        main_diff: MainDiff {
            behind_main: true,
            ..ready.main_diff
        },
        last_fact: Some(Fact::Behind),
        ..ready
    };
    assert_eq!(Pr::MergeRefused.moved_by(&behind), Some(Pr::BehindMain));
}

#[test]
fn a_refused_merge_whose_base_moved_leaves_at_any_refusal_count() {
    let tried = Picture {
        merge_flags: MergeFlags {
            retry: false,
            ..Default::default()
        },
        ..approved(mine())
    };
    assert_eq!(Pr::MergeRefused.moved_by(&tried), None);
    let behind = Picture {
        main_diff: MainDiff {
            behind_main: true,
            ..tried.main_diff
        },
        last_fact: Some(Fact::Behind),
        ..tried.clone()
    };
    assert_eq!(Pr::MergeRefused.moved_by(&behind), Some(Pr::BehindMain));
    let clash = Picture {
        main_diff: MainDiff {
            conflicts: true,
            ..tried.main_diff
        },
        last_fact: Some(Fact::Conflicts),
        ..tried
    };
    assert_eq!(
        Pr::MergeRefused.moved_by(&clash),
        Some(Pr::ConflictsWithMain)
    );
}

#[test]
fn a_pr_left_in_merging_is_compared_again_at_the_next_check() {
    let ready = Picture { ..approved(mine()) };
    assert_eq!(Pr::Merging.moved_by(&ready), None, "still ready: it stays");
    let behind = Picture {
        main_diff: MainDiff {
            behind_main: true,
            ..ready.main_diff
        },
        last_fact: Some(Fact::Behind),
        ..ready.clone()
    };
    assert_eq!(Pr::Merging.moved_by(&behind), Some(Pr::BehindMain));
    let off = Picture {
        merge_flags: MergeFlags {
            hold: true,
            ..ready.merge_flags
        },
        ..ready
    };
    assert_eq!(Pr::Merging.moved_by(&off), Some(Pr::ReadyToMerge));
}

#[test]
fn a_pr_in_behind_main_leaves_when_the_picture_is_level_and_stays_while_behind() {
    let level = mine();
    assert_eq!(Pr::BehindMain.moved_by(&level), Some(Pr::WaitsForApproval));
    let behind = Picture {
        main_diff: MainDiff {
            behind_main: true,
            ..Default::default()
        },
        ..mine()
    };
    assert_eq!(
        Pr::BehindMain.moved_by(&behind),
        None,
        "still behind: it stays"
    );
    let new_head = Picture {
        head: "bbbb001".parse().ok(),
        ..mine()
    };
    assert_eq!(
        Pr::BehindMain.moved_by(&new_head),
        Some(Pr::InReview),
        "a head not reviewed yet goes to review (rebased by hand, a hold kept the job off)"
    );
}

#[test]
fn a_pr_in_conflicts_with_main_leaves_when_the_picture_has_no_conflict_and_stays_while_it_has() {
    let level = mine();
    assert_eq!(
        Pr::ConflictsWithMain.moved_by(&level),
        Some(Pr::WaitsForApproval)
    );
    let conflicting = Picture {
        main_diff: MainDiff {
            conflicts: true,
            ..Default::default()
        },
        ..mine()
    };
    assert_eq!(
        Pr::ConflictsWithMain.moved_by(&conflicting),
        None,
        "still conflicting"
    );
    let behind = Picture {
        main_diff: MainDiff {
            behind_main: true,
            ..Default::default()
        },
        last_fact: Some(Fact::Behind),
        ..mine()
    };
    assert_eq!(
        Pr::ConflictsWithMain.moved_by(&behind),
        Some(Pr::BehindMain),
        "solved by hand but behind main on two checks: the next state picks"
    );
    let new_head = Picture {
        head: "bbbb001".parse().ok(),
        ..mine()
    };
    assert_eq!(
        Pr::ConflictsWithMain.moved_by(&new_head),
        Some(Pr::InReview)
    );
}

#[test]
fn unsure_after_conflicting_keeps_conflicts_with_main() {
    let unsure = Picture {
        flags: PrFlags {
            unsure: true,
            ..Default::default()
        },
        ..mine()
    };
    assert_eq!(Pr::ConflictsWithMain.moved_by(&unsure), None);
}

#[test]
fn unsure_after_a_base_change_keeps_every_state() {
    let unsure = Picture {
        flags: PrFlags {
            unsure: true,
            ..Default::default()
        },
        ..approved(mine())
    };
    for state in Pr::ALL {
        assert_eq!(state.moved_by(&unsure), None, "{state:?}");
    }
}

#[test]
fn a_push_still_wins_over_unsure() {
    let staged = Picture {
        flags: PrFlags {
            unsure: true,
            ..Default::default()
        },
        staged: StagedFlags {
            fixes: true,
            ..Default::default()
        },
        ..mine()
    };
    assert_eq!(Pr::WaitsForApproval.moved_by(&staged), Some(Pr::Pushing));
}

#[test]
fn a_done_job_on_an_unsure_picture_waits_for_github_not_for_a_level_pick() {
    let approved = Picture { ..approved(mine()) };
    assert_eq!(
        Pr::InReview.next(Outcome::ReviewNothing, &approved),
        Some(Pr::Merging)
    );
    let unsure = Picture {
        flags: PrFlags {
            unsure: true,
            ..approved.flags
        },
        ..approved
    };
    assert_eq!(
        Pr::InReview.next(Outcome::ReviewNothing, &unsure),
        Some(Pr::WaitsForApproval)
    );
}

#[test]
fn a_done_job_does_not_move_into_conflicts_or_behind_main_on_one_read() {
    let once = Picture {
        main_diff: MainDiff {
            conflicts: true,
            ..Default::default()
        },
        ..mine()
    };
    assert_eq!(
        Pr::Fixing.next(Outcome::FixNothing, &once),
        Some(Pr::WaitsForApproval),
        "one read of a conflict waits for the next check"
    );
    let twice = Picture {
        last_fact: Some(Fact::Conflicts),
        ..once
    };
    assert_eq!(
        Pr::Fixing.next(Outcome::FixNothing, &twice),
        Some(Pr::ConflictsWithMain)
    );
    let behind = Picture {
        main_diff: MainDiff {
            behind_main: true,
            ..Default::default()
        },
        ..mine()
    };
    assert_eq!(
        Pr::Fixing.next(Outcome::FixNothing, &behind),
        Some(Pr::WaitsForApproval)
    );
    let behind_twice = Picture {
        last_fact: Some(Fact::Behind),
        ..behind
    };
    assert_eq!(
        Pr::Fixing.next(Outcome::FixNothing, &behind_twice),
        Some(Pr::BehindMain)
    );
}

#[test]
fn in_review_leaves_only_when_no_pass_is_left_to_end_it() {
    let reviewed = mine();
    assert_eq!(Pr::InReview.moved_by(&reviewed), Some(Pr::WaitsForApproval));
    let running = Picture {
        pass: PassFlags {
            active: true,
            ..reviewed.pass
        },
        ..reviewed.clone()
    };
    assert_eq!(Pr::InReview.moved_by(&running), None, "a pass is left");
    let new_head = Picture {
        head: "bbbb001".parse().ok(),
        ..reviewed.clone()
    };
    assert_eq!(
        Pr::InReview.moved_by(&new_head),
        None,
        "a pass is still due"
    );
    let theirs = Picture {
        mine: false,
        ..new_head
    };
    assert_eq!(Pr::InReview.moved_by(&theirs), Some(Pr::WaitsForApproval));
    let ready = approved(reviewed);
    assert_eq!(Pr::InReview.moved_by(&ready), Some(Pr::Merging));
}

#[test]
fn in_review_with_no_review_coming_follows_the_picture() {
    let behind = Picture {
        head: "bbbb001".parse().ok(),
        pass: PassFlags {
            active: false,
            coming: false,
        },
        main_diff: MainDiff {
            behind_main: true,
            conflicts: false,
        },
        last_fact: Some(Fact::Behind),
        ..mine()
    };
    assert_eq!(Pr::InReview.moved_by(&behind), Some(Pr::BehindMain));
    let conflict = Picture {
        main_diff: MainDiff {
            behind_main: true,
            conflicts: true,
        },
        last_fact: Some(Fact::Conflicts),
        ..behind
    };
    assert_eq!(
        Pr::InReview.moved_by(&conflict),
        Some(Pr::ConflictsWithMain)
    );
    let first_check = Picture {
        last_fact: None,
        ..conflict.clone()
    };
    assert_eq!(Pr::InReview.moved_by(&first_check), None);
    let coming = Picture {
        pass: PassFlags {
            active: false,
            coming: true,
        },
        ..conflict
    };
    assert_eq!(Pr::InReview.moved_by(&coming), None);
}

#[test]
fn a_rebase_that_went_through_ends_the_conflict_read_for_the_old_head() {
    let stale = Picture {
        main_diff: MainDiff {
            behind_main: true,
            conflicts: true,
        },
        ..mine()
    };
    assert_eq!(
        Pr::BehindMain.next(Outcome::Rebased, &stale),
        Some(Pr::WaitsForApproval)
    );
    assert_eq!(
        Pr::BehindMain.next(Outcome::RebaseConflict, &stale),
        Some(Pr::ConflictsWithMain)
    );
}

#[test]
fn held_is_a_wait_set_aside_by_you() {
    let held = def(Pr::Held);
    assert!(matches!(held.limit, Some(Limit::Wait("you moved it here"))));
    assert_eq!(held.word, "Not reviewed");
    assert_eq!(held.id, "held", "the id the rows and the history keep");
    assert!(!held.reminds());
}

#[test]
fn only_in_review_and_waiting_states_take_hold() {
    let table = table_of::<Pr>();
    let takes = |state: Pr| table.row(Some(state.id()), "hold", Who::You).is_some();
    for state in Pr::ALL {
        let expected = *state == Pr::InReview || state.is_waiting();
        assert_eq!(takes(*state), expected, "{state:?}");
    }
    assert!(table.row(Some("held"), "release", Who::You).is_some());
}

#[test]
fn waiting_states_take_rebase_again_from_you_only() {
    let table = table_of::<Pr>();
    for state in [Pr::ChecksRunning, Pr::WaitsForApproval, Pr::ReadyToMerge] {
        let from = Some(state.id());
        let row = table.row(from, "rebase_again", Who::You).expect("a row");
        assert_eq!(row.to, Pr::BehindMain.id());
        assert!(table.row(from, "rebase_again", Who::App).is_none());
        assert!(table
            .row(from, "rebase_again", Who::Session("any"))
            .is_none());
    }
}

#[test]
fn waiting_states_flow_by_owner_between_checks_approval_ready_and_merging() {
    let checking = Picture {
        checks: crate::picture::Checks {
            pending: 1,
            ..Default::default()
        },
        ..mine()
    };
    let unapproved = mine();
    let ready_held = Picture {
        merge_flags: MergeFlags {
            hold: true,
            ..Default::default()
        },
        ..approved(mine())
    };
    let merging = Picture { ..approved(mine()) };
    assert_eq!(Pr::ChecksRunning.moved_by(&checking), None);
    assert_eq!(
        Pr::ChecksRunning.moved_by(&unapproved),
        Some(Pr::WaitsForApproval)
    );
    assert_eq!(Pr::WaitsForApproval.moved_by(&unapproved), None);
    assert_eq!(
        Pr::WaitsForApproval.moved_by(&ready_held),
        Some(Pr::ReadyToMerge)
    );
    assert_eq!(Pr::WaitsForApproval.moved_by(&merging), Some(Pr::Merging));
    assert_eq!(Pr::ReadyToMerge.moved_by(&ready_held), None);
    assert_eq!(Pr::ReadyToMerge.moved_by(&merging), Some(Pr::Merging));
    assert_eq!(
        Pr::ReadyToMerge.moved_by(&checking),
        Some(Pr::ChecksRunning)
    );
}

#[test]
fn pick_is_the_known_facts_state() {
    for p in pictures() {
        assert_eq!(p.pick(), Fact::known(&p).state());
    }
}

#[test]
fn unsure_is_answered_with_wait_in_every_state() {
    for state in Pr::ALL {
        assert_eq!(state.answer(Fact::Unsure), Answer::Wait, "{state:?}");
    }
}

#[test]
fn every_move_has_its_door_row() {
    let table = table();
    for state in Pr::ALL {
        for fact in Fact::ALL {
            if !state.answer(fact).moves() {
                continue;
            }
            let to = state.target(fact);
            assert_ne!(to, *state, "{state:?} moves on {fact:?} into itself");
            assert!(
                PrEvent::between(&table, state.id(), to.id(), Who::App).is_some(),
                "{state:?} moves on {fact:?}: the door has no app row to {to:?}"
            );
        }
    }
}

#[test]
fn a_staged_pr_with_auto_push_on_goes_to_pushing_whatever_its_first_fact() {
    let staged = Picture {
        staged: StagedFlags {
            fixes: true,
            hold_push: false,
            ..Default::default()
        },
        ..mine()
    };
    let with_conflict = Picture {
        main_diff: MainDiff {
            conflicts: true,
            ..staged.main_diff
        },
        ..staged.clone()
    };
    let unread = Picture {
        staged: StagedFlags {
            unread: true,
            ..staged.staged
        },
        ..staged.clone()
    };
    for p in [staged.clone(), with_conflict, unread] {
        assert_eq!(Pr::Staged.moved_by(&p), Some(Pr::Pushing));
    }
    let held = Picture {
        staged: StagedFlags {
            hold_push: true,
            ..staged.staged
        },
        ..staged
    };
    assert_eq!(Pr::Staged.moved_by(&held), None);
}

#[test]
fn every_take_of_a_staged_pr_leads_to_pushing() {
    for fact in Fact::ALL {
        if Pr::Staged.answer(fact).moves() {
            assert_eq!(Pr::Staged.target(fact), Pr::Pushing, "{fact:?}");
        }
    }
}

fn checked_twice(fact: Fact, picture: Picture) -> Picture {
    Picture {
        last_fact: Some(fact),
        ..picture
    }
}

#[test]
fn your_call_noted_conflicts_leaves_after_two_clean_checks() {
    let noted = Picture {
        called_for: Some(Fact::Conflicts),
        ..mine()
    };
    assert_eq!(Pr::YourCall.moved_by(&noted), None, "no clean check before");
    let one_clean = checked_twice(Fact::Conflicts, noted.clone());
    assert_eq!(
        Pr::YourCall.moved_by(&one_clean),
        None,
        "the last check showed the conflict"
    );
    let two_clean = checked_twice(Fact::WaitsForApproval, noted.clone());
    assert_eq!(Pr::YourCall.moved_by(&two_clean), Some(noted.pick()));
    let unsure = checked_twice(Fact::Unsure, noted);
    assert_eq!(
        Pr::YourCall.moved_by(&unsure),
        None,
        "GitHub's silence is no clean check"
    );
}

#[test]
fn your_call_with_no_note_keeps_its_rule() {
    let level = checked_twice(Fact::WaitsForApproval, mine());
    assert_eq!(
        Pr::YourCall.moved_by(&level),
        None,
        "two clean checks do not free a call nobody noted"
    );
    let called = checked_twice(
        Fact::WaitsForApproval,
        Picture {
            check_flags: CheckFlags {
                called: true,
                ..Default::default()
            },
            ..mine()
        },
    );
    assert_eq!(Pr::YourCall.moved_by(&called), Some(called.pick()));
}

#[test]
fn a_move_into_conflicts_or_behind_needs_two_checks() {
    let conflicting = Picture {
        main_diff: MainDiff {
            conflicts: true,
            ..Default::default()
        },
        reviewed_now: Some(true),
        ..mine()
    };
    let behind = Picture {
        main_diff: MainDiff {
            behind_main: true,
            ..Default::default()
        },
        reviewed_now: Some(true),
        ..mine()
    };
    for from in [
        Pr::InReview,
        Pr::ChecksRunning,
        Pr::WaitsForApproval,
        Pr::ReadyToMerge,
        Pr::Merging,
        Pr::MergeRefused,
    ] {
        for (picture, fact, to) in [
            (&conflicting, Fact::Conflicts, Pr::ConflictsWithMain),
            (&behind, Fact::Behind, Pr::BehindMain),
        ] {
            let held = Picture {
                pass: PassFlags {
                    active: false,
                    ..picture.pass
                },
                merge_flags: MergeFlags {
                    retry: false,
                    ..picture.merge_flags
                },
                ..picture.clone()
            };
            assert_eq!(from.moved_by(&held), None, "{from:?} on the first {fact:?}");
            let twice = checked_twice(fact, held);
            assert_eq!(
                from.moved_by(&twice),
                Some(to),
                "{from:?} on the second {fact:?}"
            );
            let other = checked_twice(Fact::WaitsForApproval, twice);
            assert_eq!(
                from.moved_by(&other),
                None,
                "{from:?}: a check between starts over"
            );
        }
    }
}

#[test]
fn a_head_moving_outcome_clears_checks_and_approval_before_merging() {
    let approved_green = Picture {
        checks: crate::picture::Checks {
            passed: 2,
            total: 2,
            ..Default::default()
        },
        ..approved(mine())
    };
    let behind = Picture {
        main_diff: MainDiff {
            behind_main: true,
            ..approved_green.main_diff
        },
        ..approved_green.clone()
    };
    assert_eq!(
        Pr::BehindMain.next(Outcome::Rebased, &behind),
        Some(Pr::WaitsForApproval)
    );
    let carried = Picture {
        staged: StagedFlags {
            fixes: true,
            ..approved_green.staged
        },
        private_head: "aaaa000".parse().ok(),
        ..approved_green.clone()
    };
    assert_eq!(
        Pr::Pushing.next(Outcome::Pushed, &carried),
        Some(Pr::WaitsForApproval)
    );
    let pushed = Picture {
        staged: StagedFlags {
            fixes: true,
            ..approved_green.staged
        },
        private_head: None,
        ..approved_green.clone()
    };
    assert_eq!(
        Pr::Pushing.next(Outcome::Pushed, &pushed),
        Some(Pr::InReview)
    );
    let conflicting = Picture {
        main_diff: MainDiff {
            conflicts: true,
            ..approved_green.main_diff
        },
        ..approved_green.clone()
    };
    assert_eq!(
        Pr::ConflictsWithMain.next(Outcome::Solved, &conflicting),
        Some(Pr::InReview)
    );
    let solved = conflicting.after(Outcome::Solved);
    assert_eq!(solved.approvals, 0);
    assert_eq!(solved.checks, crate::picture::Checks::default());
    assert!(!solved.ready_to_merge());
    let reread = approved(Picture {
        head: "bbbb002".parse().ok(),
        reviews: vec![crate::picture::Review {
            mine: true,
            head: "bbbb002".parse().ok(),
            ..Default::default()
        }],
        ..approved_green.clone()
    });
    assert_eq!(Pr::WaitsForApproval.moved_by(&reread), Some(Pr::Merging));
    assert_eq!(
        Pr::InReview.next(Outcome::ReviewNothing, &approved_green),
        Some(Pr::Merging)
    );
}

#[test]
fn your_call_moves_to_behind_main_when_rebase_lifts_after_two_checks() {
    let once = Picture {
        main_diff: MainDiff {
            behind_main: true,
            ..Default::default()
        },
        merge_flags: MergeFlags {
            rebase_lifts: true,
            ..Default::default()
        },
        ..mine()
    };
    assert_eq!(Pr::YourCall.moved_by(&once), None);
    let twice = checked_twice(Fact::Behind, once);
    assert_eq!(Pr::YourCall.moved_by(&twice), Some(Pr::BehindMain));

    let off = Picture {
        merge_flags: MergeFlags {
            rebase_lifts: false,
            ..twice.merge_flags
        },
        ..twice.clone()
    };
    assert_eq!(Pr::YourCall.moved_by(&off), None);

    let staged = Picture {
        staged: StagedFlags {
            fixes: true,
            ..twice.staged
        },
        ..twice
    };
    assert_eq!(Pr::YourCall.moved_by(&staged), None);
}

#[test]
fn a_rebase_of_your_pr_in_a_repo_with_no_review_goes_to_waits_for_github() {
    let no_review = Picture {
        main_diff: MainDiff {
            behind_main: true,
            ..Default::default()
        },
        head: "bbbb001".parse().ok(),
        reviews: Vec::new(),
        pass: PassFlags {
            active: false,
            coming: false,
        },
        ..mine()
    };
    assert_eq!(
        Pr::BehindMain.next(Outcome::Rebased, &no_review),
        Some(Pr::WaitsForApproval)
    );
}

#[test]
fn a_rebase_of_your_pr_in_a_repo_with_private_review_goes_to_in_review() {
    let with_review = Picture {
        main_diff: MainDiff {
            behind_main: true,
            ..Default::default()
        },
        head: "bbbb001".parse().ok(),
        reviews: Vec::new(),
        pass: PassFlags {
            active: false,
            coming: true,
        },
        ..mine()
    };
    assert_eq!(
        Pr::BehindMain.next(Outcome::Rebased, &with_review),
        Some(Pr::InReview)
    );
}

#[test]
fn a_rebase_with_unchanged_patches_keeps_its_review() {
    let kept = Picture {
        main_diff: MainDiff {
            behind_main: true,
            ..Default::default()
        },
        head: "aaaa000".parse().ok(),
        private_head: "aaaa000".parse().ok(),
        pass: PassFlags {
            coming: true,
            ..Default::default()
        },
        ..mine()
    };
    assert_eq!(
        Pr::BehindMain.next(Outcome::Rebased, &kept),
        Some(Pr::WaitsForApproval)
    );
}

#[test]
fn a_rebase_of_others_pr_stays_unchanged() {
    let no_pass = Picture {
        mine: false,
        main_diff: MainDiff {
            behind_main: true,
            ..Default::default()
        },
        reviews: Vec::new(),
        pass: PassFlags {
            active: false,
            coming: false,
        },
        ..mine()
    };
    assert_eq!(
        Pr::BehindMain.next(Outcome::Rebased, &no_pass),
        Some(Pr::WaitsForApproval)
    );
    let active_pass = Picture {
        pass: PassFlags {
            active: true,
            ..no_pass.pass
        },
        ..no_pass
    };
    assert_eq!(
        Pr::BehindMain.next(Outcome::Rebased, &active_pass),
        Some(Pr::InReview)
    );
}

fn noted_for_findings() -> Picture {
    Picture {
        called_for: Some(Fact::Findings),
        merge_flags: MergeFlags {
            retry: true,
            ..Default::default()
        },
        ..approved(mine())
    }
}

fn left_after_two_checks(first: Picture) -> Option<Pr> {
    let second = Picture {
        last_fact: Some(Fact::first(&first)),
        ..first
    };
    Pr::YourCall.moved_by(&second)
}

#[test]
fn your_call_noted_for_findings_leaves_for_merging_after_two_clean_checks() {
    assert_eq!(Pr::YourCall.moved_by(&noted_for_findings()), None);
    assert_eq!(
        left_after_two_checks(noted_for_findings()),
        Some(Pr::Merging)
    );
}

#[test]
fn your_call_noted_for_findings_stays_while_a_comment_is_open() {
    let open = Picture {
        teammate_comments: 1,
        ..noted_for_findings()
    };
    assert_eq!(left_after_two_checks(open), None);
}

#[test]
fn your_call_noted_for_findings_with_auto_merge_off_leaves_for_waits_for_github() {
    let noted = noted_for_findings();
    let off = Picture {
        merge_flags: MergeFlags {
            hold: true,
            ..noted.merge_flags
        },
        ..noted
    };
    assert_eq!(left_after_two_checks(off), Some(Pr::ReadyToMerge));
}

#[test]
fn your_call_with_a_merge_refused_at_its_head_stays() {
    let noted = noted_for_findings();
    let refused = Picture {
        merge_flags: MergeFlags {
            retry: false,
            ..noted.merge_flags
        },
        ..noted
    };
    assert_eq!(left_after_two_checks(refused), None);
}

const OWNED: [Pr; 3] = [Pr::Fixing, Pr::CheckFailing, Pr::Reworking];

fn gone(owner_gone: bool, picture: Picture) -> Picture {
    Picture {
        talk: TalkFlags {
            owner_gone,
            ..picture.talk
        },
        ..picture
    }
}

#[test]
fn a_gone_owner_follows_the_picture_at_the_second_check() {
    let answered = Picture {
        talk: TalkFlags {
            debate_unread: true,
            ..Default::default()
        },
        ..mine()
    };
    assert_eq!(Fact::first(&mine()), Fact::WaitsForApproval);
    assert_eq!(Fact::first(&answered), Fact::Answered);
    for state in [Pr::Fixing, Pr::CheckFailing] {
        assert_eq!(state.moved_by(&gone(true, mine())), None, "{state:?}");
        let twice = gone(true, checked_twice(Fact::WaitsForApproval, mine()));
        assert_eq!(
            state.moved_by(&twice),
            Some(Pr::WaitsForApproval),
            "{state:?}"
        );
        let twice = gone(true, checked_twice(Fact::Answered, answered.clone()));
        assert_eq!(state.moved_by(&twice), Some(Pr::InReview), "{state:?}");
    }
}

#[test]
fn a_change_you_asked_for_whose_session_is_gone_is_your_call_not_a_merge() {
    let ready = approved(mine());
    assert_eq!(Fact::first(&ready), Fact::ReadyToMerge);
    assert_eq!(Pr::Reworking.moved_by(&gone(true, ready.clone())), None);
    let twice = gone(true, checked_twice(Fact::ReadyToMerge, ready));
    assert_eq!(Pr::Reworking.moved_by(&twice), Some(Pr::YourCall));
    let staged = Picture {
        staged: StagedFlags {
            fixes: true,
            ..Default::default()
        },
        ..mine()
    };
    let twice = gone(true, checked_twice(Fact::StagedPush, staged));
    assert_eq!(Pr::Reworking.moved_by(&twice), Some(Pr::Pushing));
}

#[test]
fn a_live_owner_keeps_its_state_at_every_fact() {
    for state in OWNED {
        for picture in pictures() {
            let fact = Fact::first(&picture);
            let twice = gone(false, checked_twice(fact, picture.clone()));
            assert_eq!(state.moved_by(&gone(false, picture)), None, "{state:?}");
            assert_eq!(state.moved_by(&twice), None, "{state:?} {fact:?}");
        }
    }
}

#[test]
fn a_fact_that_does_not_hold_moves_nothing() {
    let gone_once = gone(true, checked_twice(Fact::Behind, mine()));
    let two_facts = gone(true, checked_twice(Fact::WaitsForApproval, mine()));
    assert_eq!(Fact::first(&gone_once), Fact::WaitsForApproval);
    for state in OWNED {
        assert_eq!(state.moved_by(&gone_once), None, "{state:?}");
        assert_eq!(
            state.moved_by(&Picture {
                last_fact: Some(Fact::Behind),
                ..two_facts.clone()
            }),
            None,
            "{state:?}"
        );
    }
}

#[test]
fn a_gone_owner_whose_picture_says_its_own_state_stays() {
    let findings = Picture {
        findings: 1,
        ..mine()
    };
    assert_eq!(Fact::first(&findings), Fact::Findings);
    let twice = gone(true, checked_twice(Fact::Findings, findings));
    assert_eq!(Pr::Fixing.moved_by(&twice), None);
}

fn pr_world(name: &str, state: Pr) -> (std::path::PathBuf, prw_store::store::Db, Registry) {
    let path = std::env::temp_dir().join(format!("prw-pr-stop-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&path);
    let mut conn = prw_store::store::open(&path.join("pr-watch.db")).unwrap();
    let mut reg = Registry::default();
    crate::register(&mut reg);
    let events: Vec<(&str, &str)> = match state {
        Pr::Draft => vec![("seen_draft", "check")],
        Pr::InReview => vec![("seen_draft", "check"), ("new_head", "app")],
        Pr::Held => vec![
            ("seen_draft", "check"),
            ("new_head", "app"),
            ("hold", "you"),
        ],
        Pr::Staged => vec![
            ("seen_draft", "check"),
            ("new_head", "app"),
            ("findings", "app"),
            ("fixes_staged", "session:fix"),
        ],
        Pr::YourCall => vec![
            ("seen_draft", "check"),
            ("new_head", "app"),
            ("findings", "app"),
            ("your_call", "app"),
        ],
        Pr::MergeRefused => vec![
            ("seen_draft", "check"),
            ("new_head", "app"),
            ("approved_and_green", "app"),
            ("refused", "app"),
        ],
        Pr::Merged => vec![("seen_draft", "check"), ("merged", "check")],
        Pr::Closed => vec![("seen_draft", "check"), ("closed", "check")],
        Pr::Stopped => vec![
            ("seen_draft", "check"),
            ("new_head", "app"),
            ("findings", "app"),
            ("stop", "you"),
        ],
        Pr::WaitingForGate => vec![
            ("seen_draft", "check"),
            ("new_head", "app"),
            ("gate_hold", "app"),
        ],
        other @ (Pr::Fixing
        | Pr::ChecksRunning
        | Pr::WaitsForApproval
        | Pr::ReadyToMerge
        | Pr::Pushing
        | Pr::BehindMain
        | Pr::ConflictsWithMain
        | Pr::CheckFailing
        | Pr::Reworking
        | Pr::Merging) => vec![
            ("seen_draft", "check"),
            ("new_head", "app"),
            (PrEvent::entering(other).as_str(), "app"),
        ],
    };
    for (event, by) in events {
        prw_store::door::Call {
            tbl: crate::engine::PR,
            key: "acme-orders#901",
            event,
            by,
            version: None,
            why: Some(event),
            job_kind: None,
        }
        .send(&mut conn, &reg, 1_000)
        .unwrap();
    }
    if state == Pr::WaitingForGate {
        crate::engine::PrGate::keep(
            &conn,
            "acme-orders#901",
            &crate::engine::PrGate {
                resume_to: Pr::Fixing.id().into(),
                limit: "5 h stop".into(),
                until: 4_600,
            },
        )
        .unwrap();
    }
    (path, conn, reg)
}

#[test]
fn stop_from_each_stoppable_state_leads_to_stopped() {
    for state in STOPPABLE {
        let expected_left = if state == Pr::WaitingForGate {
            Pr::Fixing
        } else {
            state
        };
        let (path, mut conn, reg) = pr_world(&format!("stop-{}", state.id()), state);
        let dir = prw_types::statedir::StateDir::new(&path);
        let mut ctx = crate::engine::Ctx::at(&mut conn, &reg, &dir, 2_000);
        ctx.auto_work.fix = true;
        ctx.auto_work.push = true;
        let card = crate::request::PullRequest::read(&ctx, "acme-orders#901")
            .unwrap()
            .unwrap();
        let next = card.stop(&mut ctx).unwrap();
        assert_eq!(next, Pr::Stopped);
        let stopped = crate::request::PullRequest::read(&ctx, "acme-orders#901")
            .unwrap()
            .unwrap();
        assert!(stopped.is_stopped());
        assert_eq!(stopped.left(&ctx).unwrap(), Some(expected_left));
        drop(conn);
        let _ = std::fs::remove_dir_all(path);
    }
}

#[test]
fn stop_from_any_other_state_is_refused() {
    for state in Pr::ALL {
        if STOPPABLE.contains(state) || *state == Pr::Stopped {
            continue;
        }
        let (path, mut conn, reg) = pr_world(&format!("refuse-{}", state.id()), *state);
        let dir = prw_types::statedir::StateDir::new(&path);
        let mut ctx = crate::engine::Ctx::at(&mut conn, &reg, &dir, 2_000);
        ctx.auto_work.fix = true;
        ctx.auto_work.push = true;
        let card = crate::request::PullRequest::read(&ctx, "acme-orders#901")
            .unwrap()
            .unwrap();
        let why = card.stop(&mut ctx).unwrap_err().line;
        assert!(
            why.contains(
                "only Fixing, Conflicts with main, Check failing, Reworking and Waiting for gate stop"
            ),
            "{state:?}: {why}"
        );
        drop(conn);
        let _ = std::fs::remove_dir_all(path);
    }
}

#[test]
fn resume_leads_back_to_the_state_it_left() {
    for state in STOPPABLE {
        let expected = if state == Pr::WaitingForGate {
            Pr::Fixing
        } else {
            state
        };
        let (path, mut conn, reg) = pr_world(&format!("resume-{}", state.id()), state);
        let dir = prw_types::statedir::StateDir::new(&path);
        let mut ctx = crate::engine::Ctx::at(&mut conn, &reg, &dir, 2_000);
        ctx.auto_work.fix = true;
        ctx.auto_work.push = true;
        let card = crate::request::PullRequest::read(&ctx, "acme-orders#901")
            .unwrap()
            .unwrap();
        card.stop(&mut ctx).unwrap();
        let stopped = crate::request::PullRequest::read(&ctx, "acme-orders#901")
            .unwrap()
            .unwrap();
        let back = stopped.resume(&mut ctx).unwrap();
        assert_eq!(back, expected);
        crate::request::PullRequest::forget_stopped(&mut ctx, "acme-orders#901").unwrap();
        let active = crate::request::PullRequest::read(&ctx, "acme-orders#901")
            .unwrap()
            .unwrap();
        assert_eq!(active.kept().state, expected.id());
        assert_eq!(active.left(&ctx).unwrap(), None);
        drop(conn);
        let _ = std::fs::remove_dir_all(path);
    }
}

#[test]
fn a_check_a_passed_limit_and_waiting_findings_leave_stopped_alone() {
    let findings = Picture {
        findings: 1,
        ..mine()
    };
    let twice = checked_twice(Fact::Findings, findings.clone());
    assert_eq!(Pr::Stopped.moved_by(&findings), None);
    assert_eq!(Pr::Stopped.moved_by(&twice), None);
    assert!(matches!(
        def(Pr::Stopped).limit,
        Some(prw_core::table::Limit::Remind)
    ));
    assert!(!Pr::Stopped.needs_your_call());
}

#[test]
fn the_second_sighting_moves_the_pr() {
    let behind = |last_fact| Picture {
        main_diff: MainDiff {
            behind_main: true,
            ..mine().main_diff
        },
        last_fact,
        ..mine()
    };
    let first = behind(None);
    assert!(Pr::InReview.awaits_second_check(&first));
    assert_eq!(Pr::InReview.moved_by(&first), None);
    let second = behind(Some(Fact::Behind));
    assert!(!Pr::InReview.awaits_second_check(&second));
    assert_eq!(Pr::InReview.moved_by(&second), Some(Pr::BehindMain));
}

#[test]
fn your_call_for_a_pr_never_read_whole_ends_at_the_first_whole_read() {
    let cut = approved(mine());
    assert_eq!(Pr::YourCall.moved_by(&cut), None);
    let whole = Picture {
        cut_hold: CutHold::CallOver,
        ..cut
    };
    assert_eq!(Pr::YourCall.moved_by(&whole), Some(Pr::Merging));
}

#[test]
fn waiting_for_gate_answers_every_fact_and_stays_only_for_its_gated_work() {
    for fact in Fact::ALL {
        let expected = match fact {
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
        };
        assert_eq!(Pr::WaitingForGate.answer(fact), expected, "{fact:?}");
    }

    let still_red = Picture {
        checks: crate::picture::Checks {
            failing: 1,
            ..Default::default()
        },
        gate_resume: Some(Pr::CheckFailing),
        ..mine()
    };
    assert_eq!(Pr::WaitingForGate.moved_by(&still_red), None);

    let green_ready = Picture {
        gate_resume: Some(Pr::CheckFailing),
        ..approved(mine())
    };
    assert_eq!(Pr::WaitingForGate.moved_by(&green_ready), Some(Pr::Merging));

    let still_conflict = Picture {
        main_diff: MainDiff {
            conflicts: true,
            ..Default::default()
        },
        gate_resume: Some(Pr::ConflictsWithMain),
        ..mine()
    };
    assert_eq!(Pr::WaitingForGate.moved_by(&still_conflict), None);
    assert!(!Pr::WaitingForGate.awaits_second_check(&still_conflict));

    let conflict_resolved_behind = Picture {
        main_diff: MainDiff {
            behind_main: true,
            ..Default::default()
        },
        gate_resume: Some(Pr::ConflictsWithMain),
        ..mine()
    };
    assert!(Pr::WaitingForGate.awaits_second_check(&conflict_resolved_behind));
    assert_eq!(Pr::WaitingForGate.moved_by(&conflict_resolved_behind), None);
    assert_eq!(
        Pr::WaitingForGate.moved_by(&checked_twice(Fact::Behind, conflict_resolved_behind)),
        Some(Pr::BehindMain)
    );

    let still_findings = Picture {
        findings: 1,
        gate_resume: Some(Pr::Fixing),
        ..mine()
    };
    assert_eq!(Pr::WaitingForGate.moved_by(&still_findings), None);

    let findings_closed = Picture {
        gate_resume: Some(Pr::Fixing),
        ..mine()
    };
    assert_eq!(
        Pr::WaitingForGate.moved_by(&findings_closed),
        Some(Pr::WaitsForApproval)
    );

    let active_review_pass = Picture {
        gate_resume: Some(Pr::InReview),
        pass: PassFlags {
            active: true,
            coming: true,
        },
        ..mine()
    };
    assert_eq!(Pr::WaitingForGate.moved_by(&active_review_pass), None);

    let review_superseded_by_findings = Picture {
        findings: 1,
        ..active_review_pass
    };
    assert_eq!(
        Pr::WaitingForGate.moved_by(&review_superseded_by_findings),
        Some(Pr::Fixing)
    );
}

#[test]
fn waiting_for_gate_has_one_app_row_per_target() {
    let table = table();
    let app_rows: Vec<_> = table
        .rows
        .iter()
        .filter(|row| row.from == Some(Pr::WaitingForGate.id()) && Who::App.is_among(row.by))
        .collect();
    for (idx, row) in app_rows.iter().enumerate() {
        assert!(
            app_rows[idx + 1..].iter().all(|other| other.to != row.to),
            "waiting_for_gate has duplicate app rows to {}: {}",
            row.to,
            row.event
        );
    }
}
