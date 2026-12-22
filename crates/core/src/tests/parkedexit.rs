use super::*;
use crate::session::Kind;
use crate::table::{Limit, Mover, Row, StateDef};

const YOU: &[Who] = &[Who::You];
const APP: &[Who] = &[Who::App];

fn waits_on(id: &'static str, owner: Owner) -> StateDef {
    StateDef::waits(id, id, Mover::check(owner, "seen", Limit::Remind))
}

fn table(stoppers: &'static [Who<'static>]) -> TableDef {
    let session = Mover::session(Kind::Build, Limit::reread(60, "late"), "done");
    TableDef {
        name: "step",
        states: vec![
            StateDef::waits("build", "Building", session),
            StateDef::waits("asks", "Asks", Mover::you("answer it", Limit::Remind)),
            waits_on("app", Owner::App),
            waits_on("github", Owner::Github),
            waits_on("teammates", Owner::Teammates),
            waits_on("itself", Owner::Itself),
            StateDef::over("done", "Done"),
        ],
        rows: vec![Row {
            from: Some("build"),
            event: "stop",
            to: "done",
            by: stoppers,
            drawn: true,
        }],
        ..TableDef::default()
    }
}

#[test]
fn a_state_that_takes_stop_from_you_leaves_its_park_by_stop() {
    assert_eq!(ParkedExit::of(&table(YOU), "build"), ParkedExit::Stop);
}

#[test]
fn a_sessions_state_that_takes_no_stop_from_you_is_done_by_hand() {
    assert_eq!(ParkedExit::of(&table(APP), "build"), ParkedExit::ByHand);
}

#[test]
fn a_state_that_waits_for_you_is_yours() {
    assert_eq!(ParkedExit::of(&table(YOU), "asks"), ParkedExit::Yours);
}

#[test]
fn any_other_state_goes_on_at_its_next_move() {
    for state in ["app", "github", "teammates", "itself", "done", "unknown"] {
        assert_eq!(
            ParkedExit::of(&table(YOU), state),
            ParkedExit::NextMove,
            "{state}"
        );
    }
}
