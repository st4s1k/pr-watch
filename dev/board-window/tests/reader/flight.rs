use prw_dev::reader::flight::mark_stage;
use prw_dev::reader::shipping::StageState;
use prw_dev::reader::stages::{Stage, StageName};

#[test]
fn mark_does_not_turn_waits_stage_running_while_earlier_stage_runs() {
    let mut stages = vec![
        Stage::new(StageName::Build, StageState::Done, "5", "min", "ready", 5.0),
        Stage::new(StageName::Check, StageState::Running, "14", "min", "", 5.0),
        Stage::waits(StageName::Push, "1 min", 1.0),
    ];
    mark_stage(
        &mut stages,
        Some((StageName::Push, 14.0, 1.0)),
        "the watchdog gave up",
    );
    let running = stages
        .iter()
        .filter(|s| s.state == StageState::Running)
        .count();
    assert_eq!(running, 1);
    assert_eq!(stages[2].state, StageState::Waits);
    assert!(!stages[2].stuck);
}

#[test]
fn mark_sets_stuck_when_no_earlier_stage_is_running() {
    let mut stages = vec![
        Stage::new(StageName::Build, StageState::Done, "5", "min", "ready", 5.0),
        Stage::new(StageName::Check, StageState::Done, "4", "min", "", 4.0),
        Stage::waits(StageName::Push, "1 min", 1.0),
    ];
    mark_stage(
        &mut stages,
        Some((StageName::Push, 14.0, 1.0)),
        "the watchdog gave up",
    );
    let running = stages
        .iter()
        .filter(|s| s.state == StageState::Running)
        .count();
    assert_eq!(running, 1);
    assert_eq!(stages[2].state, StageState::Running);
    assert!(stages[2].stuck);
}
