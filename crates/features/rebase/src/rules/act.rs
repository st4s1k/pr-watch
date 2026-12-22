use prw_core::table::{TableDef, Who};
use prw_pr::engine::PR;
use prw_pr::event::PrEvent;
use prw_pr::jobs::Job;
use prw_pr::pr::Pr;
use prw_store::decision::{Change, Decision, Move};

pub struct FreeFixingBlockers {
    pub conflicts: bool,
    pub staged_fixes: bool,
    pub held: bool,
}

pub struct FreeFixingSnap {
    pub key: String,
    pub state: Pr,
    pub version: i64,
    pub mine: bool,
    pub behind_main: bool,
    pub blockers: FreeFixingBlockers,
}

pub struct MoveOffGate {
    pub mine: bool,
    pub held: bool,
    pub last_due: bool,
}

pub struct MoveOffSnap {
    pub key: String,
    pub state: Pr,
    pub version: i64,
    pub under_number: u64,
    pub under_default: String,
    pub handed_over: bool,
}

pub struct RebaseSwitches {
    pub working: bool,
    pub auto_rebase: bool,
    pub solve_conflicts: bool,
}

pub struct RebaseTurnSnap {
    pub behind: bool,
    pub conflict: bool,
    pub held_by_owner: bool,
    pub switches: RebaseSwitches,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TurnStep {
    Nothing,
    SkipHeld,
    TryMoveOffThenRebaseOrConflict,
    RunRebase,
    StartConflict,
    ClearRefused,
}

pub struct ActRule;

impl ActRule {
    pub fn switch_on(global: bool, per_pr: Option<bool>) -> bool {
        global && per_pr.unwrap_or(true)
    }

    pub fn decide_free_from_fixing(snap: &FreeFixingSnap, table: &TableDef) -> Decision<()> {
        if snap.state != Pr::Fixing
            || !snap.mine
            || !snap.behind_main
            || snap.blockers.conflicts
            || snap.blockers.staged_fixes
            || snap.blockers.held
        {
            return Decision::default();
        }
        let to = Pr::BehindMain;
        let event = PrEvent::between(table, snap.state.id(), to.id(), Who::App)
            .unwrap_or(PrEvent::MainMoved);
        Decision {
            changes: vec![Change::Move(Move {
                tbl: PR,
                key: snap.key.clone(),
                event: event.as_str(),
                by: Who::App,
                why: "behind main, no fix session".into(),
                job_kind: Job::kind_in(to),
                read: snap.version,
            })],
            actions: Vec::new(),
        }
    }

    pub fn can_move_off_merged(gate: &MoveOffGate, rebasing: bool) -> bool {
        gate.mine && !gate.held && gate.last_due && !rebasing
    }

    pub fn decide_move_off_merged(snap: &MoveOffSnap, table: &TableDef) -> Decision<bool> {
        if snap.handed_over {
            return Decision {
                changes: Vec::new(),
                actions: vec![false],
            };
        }
        let to = Pr::BehindMain;
        let event = PrEvent::between(table, snap.state.id(), to.id(), Who::App)
            .unwrap_or(PrEvent::MainMoved);
        let why = format!(
            "#{} merged: its own commits move onto {}",
            snap.under_number, snap.under_default
        );
        Decision {
            changes: vec![Change::Move(Move {
                tbl: PR,
                key: snap.key.clone(),
                event: event.as_str(),
                by: Who::App,
                why,
                job_kind: Job::kind_in(to),
                read: snap.version,
            })],
            actions: vec![true],
        }
    }

    pub fn decide_turn(snap: &RebaseTurnSnap) -> TurnStep {
        if (snap.behind || snap.conflict) && snap.held_by_owner {
            return TurnStep::SkipHeld;
        }
        if snap.conflict && snap.switches.working && snap.switches.auto_rebase {
            return TurnStep::TryMoveOffThenRebaseOrConflict;
        }
        if snap.behind && snap.switches.working && snap.switches.auto_rebase {
            return TurnStep::RunRebase;
        }
        if snap.conflict && snap.switches.solve_conflicts {
            return TurnStep::StartConflict;
        }
        if !snap.behind && !snap.conflict {
            TurnStep::ClearRefused
        } else {
            TurnStep::Nothing
        }
    }

    pub fn may_fall_behind(state: Pr, table: &TableDef) -> bool {
        let behind = Pr::BehindMain;
        state == behind || PrEvent::between(table, state.id(), behind.id(), Who::App).is_some()
    }

    pub fn may_move_by_an_earlier_press(state: Pr, staged_fixes: bool, table: &TableDef) -> bool {
        Self::may_fall_behind(state, table)
            && !staged_fixes
            && !matches!(state, Pr::YourCall | Pr::Pushing | Pr::Merging)
    }

    pub fn should_start_conflict_after_run(ran_is_conflict: bool, solve_conflicts: bool) -> bool {
        ran_is_conflict && solve_conflicts
    }
}

#[cfg(test)]
#[path = "tests/act.rs"]
mod tests;
