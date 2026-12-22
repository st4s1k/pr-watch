use crate::picture::{BranchState, FailedCheck, MainDiff, Picture, StagedFlags};
use crate::pr::Pr;

use super::{rebase_now, rerun, solve, RebaseRefusal, RerunRefusal, SolveRefusal};

const RUN_URL: &str = "https://github.com/acme/orders/actions/runs/555/job/9";

fn mine() -> Picture {
    Picture {
        mine: true,
        main_diff: MainDiff {
            behind_main: true,
            conflicts: false,
        },
        ..Picture::default()
    }
}

#[test]
fn solve_checks_owner_fork_and_conflict_state() {
    let pic = mine();
    assert_eq!(solve(Pr::ConflictsWithMain, &pic), Ok(()));
    assert_eq!(solve(Pr::BehindMain, &pic), Err(SolveRefusal::WrongState));

    let mut not_mine = pic.clone();
    not_mine.mine = false;
    assert_eq!(
        solve(Pr::ConflictsWithMain, &not_mine),
        Err(SolveRefusal::NotYours)
    );

    let mut merged = pic.clone();
    merged.merged = true;
    assert_eq!(
        solve(Pr::ConflictsWithMain, &merged),
        Err(SolveRefusal::NotYours)
    );

    let mut fork = pic;
    fork.branch_state = BranchState {
        fork: true,
        branch_there: true,
        ..BranchState::default()
    };
    assert_eq!(solve(Pr::ConflictsWithMain, &fork), Err(SolveRefusal::Fork));
}

#[test]
fn rebase_now_checks_owner_fork_staged_state_and_behind() {
    let pic = mine();
    assert_eq!(rebase_now(Pr::BehindMain, &pic), Ok(()));
    for state in [
        Pr::YourCall,
        Pr::MergeRefused,
        Pr::ChecksRunning,
        Pr::WaitsForApproval,
        Pr::ReadyToMerge,
    ] {
        assert_eq!(rebase_now(state, &pic), Ok(()), "{state:?}");
    }
    assert_eq!(rebase_now(Pr::Fixing, &pic), Err(RebaseRefusal::Busy));
    assert_eq!(
        rebase_now(Pr::ConflictsWithMain, &pic),
        Err(RebaseRefusal::Busy)
    );
    assert_eq!(rebase_now(Pr::Staged, &pic), Err(RebaseRefusal::Staged));
    assert_eq!(rebase_now(Pr::Pushing, &pic), Err(RebaseRefusal::Staged));

    let mut level = pic.clone();
    level.main_diff.behind_main = false;
    assert_eq!(
        rebase_now(Pr::WaitsForApproval, &level),
        Err(RebaseRefusal::NotBehind)
    );
    assert_eq!(rebase_now(Pr::BehindMain, &level), Ok(()));

    let mut staged = pic.clone();
    staged.staged = StagedFlags {
        fixes: true,
        ..StagedFlags::default()
    };
    assert_eq!(
        rebase_now(Pr::WaitsForApproval, &staged),
        Err(RebaseRefusal::Staged)
    );
    assert_eq!(
        rebase_now(Pr::BehindMain, &staged),
        Err(RebaseRefusal::Staged)
    );

    let mut fork = pic.clone();
    fork.branch_state.fork = true;
    assert_eq!(rebase_now(Pr::BehindMain, &fork), Err(RebaseRefusal::Fork));

    let mut closed = pic;
    closed.closed = true;
    assert_eq!(
        rebase_now(Pr::BehindMain, &closed),
        Err(RebaseRefusal::NotYours)
    );
}

#[test]
fn rerun_checks_owner_open_and_actions_run_id() {
    let pic = mine();
    let with_run = FailedCheck {
        name: "test".into(),
        url: RUN_URL.into(),
        ..FailedCheck::default()
    };
    let no_run = FailedCheck {
        name: "external".into(),
        url: "https://ci.example/job/9".into(),
        ..FailedCheck::default()
    };
    assert_eq!(rerun(&pic, &with_run), Ok("555"));
    assert_eq!(rerun(&pic, &no_run), Err(RerunRefusal::NoRun));

    let mut draft = pic.clone();
    draft.flags.draft = true;
    assert_eq!(rerun(&draft, &with_run), Ok("555"));

    let mut teammate = pic.clone();
    teammate.mine = false;
    assert_eq!(rerun(&teammate, &with_run), Err(RerunRefusal::NotYours));

    let mut merged = pic;
    merged.merged = true;
    assert_eq!(rerun(&merged, &with_run), Err(RerunRefusal::NotYours));
}
