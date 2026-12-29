use prw_pr::pr::table as pr_table;
use prw_pr::pr::Pr;
use prw_store::decision::{Change, Move};

use crate::rules::act::{
    ActRule, FreeFixingBlockers, FreeFixingSnap, MoveOffGate, MoveOffSnap, RebaseSwitches,
    RebaseTurnSnap, TurnStep,
};

#[test]
fn switch_on_defaults_true_unless_per_pr_false() {
    assert!(ActRule::switch_on(true, None));
    assert!(ActRule::switch_on(true, Some(true)));
    assert!(!ActRule::switch_on(true, Some(false)));
    assert!(!ActRule::switch_on(false, Some(true)));
}

#[test]
fn free_from_fixing_moves_only_when_behind_without_blockers() {
    let table = pr_table();
    let ready = FreeFixingSnap {
        key: "orders#1".into(),
        state: Pr::Fixing,
        version: 4,
        mine: true,
        behind_main: true,
        blockers: FreeFixingBlockers {
            conflicts: false,
            staged_fixes: false,
            held: false,
        },
    };
    let decision = ActRule::decide_free_from_fixing(&ready, &table);
    assert_eq!(decision.changes.len(), 1);
    let Change::Move(Move {
        key, event, read, ..
    }) = &decision.changes[0]
    else {
        panic!("expected move");
    };
    assert_eq!(key, "orders#1");
    assert_eq!(*event, "main_moved");
    assert_eq!(*read, 4);

    let with_conflicts = FreeFixingSnap {
        blockers: FreeFixingBlockers {
            conflicts: true,
            staged_fixes: false,
            held: false,
        },
        ..ready
    };
    assert_eq!(
        ActRule::decide_free_from_fixing(&with_conflicts, &table).changes,
        Vec::new()
    );
}

#[test]
fn move_off_merged_respects_hand_over_and_preconditions() {
    let table = pr_table();
    assert!(ActRule::can_move_off_merged(
        &MoveOffGate {
            mine: true,
            held: false,
            last_due: true,
        },
        false
    ));
    assert!(!ActRule::can_move_off_merged(
        &MoveOffGate {
            mine: true,
            held: false,
            last_due: true,
        },
        true
    ));
    assert!(!ActRule::can_move_off_merged(
        &MoveOffGate {
            mine: false,
            held: false,
            last_due: true,
        },
        false
    ));

    let handed = MoveOffSnap {
        key: "orders#2".into(),
        state: Pr::YourCall,
        version: 7,
        under_number: 1,
        under_default: "main".into(),
        handed_over: true,
    };
    let skip = ActRule::decide_move_off_merged(&handed, &table);
    assert_eq!(skip.changes, Vec::new());
    assert_eq!(skip.actions, vec![false]);

    let direct = MoveOffSnap {
        handed_over: false,
        ..handed
    };
    let move_it = ActRule::decide_move_off_merged(&direct, &table);
    assert_eq!(move_it.changes.len(), 1);
    assert_eq!(move_it.actions, vec![true]);
}

#[test]
fn turn_prioritises_held_then_conflict_rebase_then_behind_then_conflict_then_clear() {
    let base = RebaseTurnSnap {
        behind: false,
        conflict: false,
        held_by_owner: false,
        switches: RebaseSwitches {
            working: true,
            auto_rebase: true,
            solve_conflicts: true,
        },
    };
    assert_eq!(
        ActRule::decide_turn(&RebaseTurnSnap {
            behind: true,
            held_by_owner: true,
            switches: RebaseSwitches { ..base.switches },
            ..base
        }),
        TurnStep::SkipHeld
    );
    assert_eq!(
        ActRule::decide_turn(&RebaseTurnSnap {
            conflict: true,
            switches: RebaseSwitches { ..base.switches },
            ..base
        }),
        TurnStep::TryMoveOffThenRebaseOrConflict
    );
    assert_eq!(
        ActRule::decide_turn(&RebaseTurnSnap {
            behind: true,
            switches: RebaseSwitches { ..base.switches },
            ..base
        }),
        TurnStep::RunRebase
    );
    assert_eq!(
        ActRule::decide_turn(&RebaseTurnSnap {
            conflict: true,
            switches: RebaseSwitches {
                auto_rebase: false,
                ..base.switches
            },
            ..base
        }),
        TurnStep::StartConflict
    );
    assert_eq!(ActRule::decide_turn(&base), TurnStep::ClearRefused);
    assert!(ActRule::should_start_conflict_after_run(true, true));
    assert!(!ActRule::should_start_conflict_after_run(true, false));
}

#[test]
fn blocked_or_disabled_behind_or_conflict_never_clears_refused() {
    let base = RebaseTurnSnap {
        behind: false,
        conflict: false,
        held_by_owner: false,
        switches: RebaseSwitches {
            working: true,
            auto_rebase: true,
            solve_conflicts: true,
        },
    };
    for blocked in [
        RebaseTurnSnap {
            behind: true,
            switches: RebaseSwitches {
                auto_rebase: false,
                ..base.switches
            },
            ..base
        },
        RebaseTurnSnap {
            behind: true,
            switches: RebaseSwitches {
                working: false,
                ..base.switches
            },
            ..base
        },
        RebaseTurnSnap {
            conflict: true,
            switches: RebaseSwitches {
                auto_rebase: false,
                solve_conflicts: false,
                ..base.switches
            },
            ..base
        },
    ] {
        assert_eq!(ActRule::decide_turn(&blocked), TurnStep::Nothing);
    }
}

#[test]
fn free_from_fixing_stays_put_for_each_reason_alone() {
    let table = pr_table();
    let ready = || FreeFixingSnap {
        key: "orders#1".into(),
        state: Pr::Fixing,
        version: 4,
        mine: true,
        behind_main: true,
        blockers: FreeFixingBlockers {
            conflicts: false,
            staged_fixes: false,
            held: false,
        },
    };
    let mut not_fixing = ready();
    not_fixing.state = Pr::BehindMain;
    let mut not_mine = ready();
    not_mine.mine = false;
    let mut level = ready();
    level.behind_main = false;
    let mut staged = ready();
    staged.blockers.staged_fixes = true;
    let mut held = ready();
    held.blockers.held = true;
    for snap in [not_fixing, not_mine, level, staged, held] {
        assert_eq!(
            ActRule::decide_free_from_fixing(&snap, &table).changes,
            Vec::new()
        );
    }
}

const HAS_NO_STEP_TO_BEHIND: [Pr; 6] = [
    Pr::Draft,
    Pr::Staged,
    Pr::Held,
    Pr::Stopped,
    Pr::Merged,
    Pr::Closed,
];

#[test]
fn a_pr_falls_behind_only_from_a_state_with_a_step_to_it() {
    let table = pr_table();
    for state in Pr::ALL.iter().copied() {
        assert_eq!(
            ActRule::may_fall_behind(state, &table),
            !HAS_NO_STEP_TO_BEHIND.contains(&state),
            "{state:?}"
        );
    }
}

#[test]
fn an_earlier_press_moves_no_pr_with_fixes_to_push_or_one_that_is_yours_to_answer() {
    let table = pr_table();
    let stays = [Pr::YourCall, Pr::Pushing, Pr::Merging];
    for state in Pr::ALL.iter().copied() {
        assert_eq!(
            ActRule::may_move_by_an_earlier_press(state, false, &table),
            !HAS_NO_STEP_TO_BEHIND.contains(&state) && !stays.contains(&state),
            "{state:?}"
        );
        assert!(
            !ActRule::may_move_by_an_earlier_press(state, true, &table),
            "{state:?}"
        );
    }
}

#[test]
fn a_gated_pr_may_fall_behind_and_move_by_an_earlier_press() {
    let table = pr_table();
    assert!(ActRule::may_fall_behind(Pr::WaitingForGate, &table));
    assert!(ActRule::may_move_by_an_earlier_press(
        Pr::WaitingForGate,
        false,
        &table
    ));
    assert!(!ActRule::may_move_by_an_earlier_press(
        Pr::WaitingForGate,
        true,
        &table
    ));
}
