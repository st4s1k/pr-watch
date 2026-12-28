use crate::picture::{FailedCheck, Picture};
use crate::pr::Pr;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SolveRefusal {
    NotYours,
    Fork,
    WrongState,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RebaseRefusal {
    NotYours,
    Fork,
    Staged,
    Busy,
    NotBehind,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RerunRefusal {
    NotYours,
    NoRun,
}

fn open_mine(pic: &Picture) -> bool {
    pic.mine && !pic.merged && !pic.closed
}

pub fn solve(state: Pr, pic: &Picture) -> Result<(), SolveRefusal> {
    if !open_mine(pic) {
        return Err(SolveRefusal::NotYours);
    }
    if pic.branch_state.fork {
        return Err(SolveRefusal::Fork);
    }
    match state {
        Pr::ConflictsWithMain => Ok(()),
        Pr::WaitingForGate if pic.main_diff.conflicts => Ok(()),
        Pr::Draft
        | Pr::InReview
        | Pr::Fixing
        | Pr::ChecksRunning
        | Pr::WaitsForApproval
        | Pr::ReadyToMerge
        | Pr::Pushing
        | Pr::Staged
        | Pr::YourCall
        | Pr::Held
        | Pr::BehindMain
        | Pr::CheckFailing
        | Pr::Reworking
        | Pr::Stopped
        | Pr::WaitingForGate
        | Pr::Merging
        | Pr::MergeRefused
        | Pr::Merged
        | Pr::Closed => Err(SolveRefusal::WrongState),
    }
}

pub fn rebase_now(state: Pr, pic: &Picture) -> Result<(), RebaseRefusal> {
    if !open_mine(pic) {
        return Err(RebaseRefusal::NotYours);
    }
    if pic.branch_state.fork {
        return Err(RebaseRefusal::Fork);
    }
    if pic.staged.fixes {
        return Err(RebaseRefusal::Staged);
    }
    match state {
        Pr::BehindMain => Ok(()),
        Pr::Staged | Pr::Pushing => Err(RebaseRefusal::Staged),
        Pr::YourCall
        | Pr::MergeRefused
        | Pr::ChecksRunning
        | Pr::WaitsForApproval
        | Pr::ReadyToMerge => {
            if pic.main_diff.behind_main {
                Ok(())
            } else {
                Err(RebaseRefusal::NotBehind)
            }
        }
        Pr::Draft
        | Pr::InReview
        | Pr::Fixing
        | Pr::Held
        | Pr::ConflictsWithMain
        | Pr::CheckFailing
        | Pr::Reworking
        | Pr::Stopped
        | Pr::WaitingForGate
        | Pr::Merging
        | Pr::Merged
        | Pr::Closed => {
            if pic.main_diff.behind_main {
                Err(RebaseRefusal::Busy)
            } else {
                Err(RebaseRefusal::NotBehind)
            }
        }
    }
}

pub fn rerun<'a>(pic: &Picture, row: &'a FailedCheck) -> Result<&'a str, RerunRefusal> {
    if !open_mine(pic) {
        return Err(RerunRefusal::NotYours);
    }
    row.run().ok_or(RerunRefusal::NoRun)
}

#[cfg(test)]
#[path = "tests/presses.rs"]
mod tests;
