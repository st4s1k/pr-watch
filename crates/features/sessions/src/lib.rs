//! Sessions by job: the state table of a session (starting, working, waiting for an approval, idle, ended), its
//! record in pr-watch.db and its launch.
#![deny(clippy::wildcard_enum_match_arm)]
pub mod did;
mod doing;
pub mod end;
pub mod event;
pub mod images;
pub mod judge;
pub mod keepgoing;
pub mod launch;
pub mod listed;
pub mod messenger;
pub mod mine;
pub mod now;
pub mod options;
pub mod owner;
pub mod page;
pub mod pulled;
pub mod pulse;
pub mod record;
pub mod signs;
pub mod story;
pub mod tail;
pub mod tell;
pub mod usage;
pub mod view;
pub mod watch;
pub mod watchlog;
pub mod worked;
pub mod yours;

use prw_core::states;
use prw_core::table::{build, First, Move, Owner, Registry, StateDef, TableDef, Who};

states!(Session {
    Starting,
    Working,
    WaitsForApproval,
    Idle,
    Ended,
});

fn def(state: Session) -> StateDef {
    let waits = |id, word, owner, limit| StateDef {
        id,
        word,
        owner,
        limit,
        end: false,
    };
    match state {
        Session::Starting => waits("starting", "Starting", Owner::App, Some(10)),
        Session::Working => waits("working", "Working", Owner::Itself, None),
        Session::WaitsForApproval => {
            waits("waits_for_approval", "Waits for approval", Owner::You, None)
        }
        Session::Idle => waits("idle", "Idle", Owner::App, Some(30)),
        Session::Ended => StateDef {
            id: "ended",
            word: "Ended",
            owner: Owner::Nobody,
            limit: None,
            end: true,
        },
    }
}

const SESSION: &[Who] = &[Who::ANY_SESSION];
const ENDERS: &[Who] = &[Who::App, Who::Check, Who::You, Who::ANY_SESSION];
const STARTERS: &[Who] = &[Who::App, Who::You];
const RUNNERS: &[Who] = &[Who::App, Who::Check, Who::ANY_SESSION];
const YOU_OR_SESSION: &[Who] = &[Who::You, Who::ANY_SESSION];
const APP_OR_SESSION: &[Who] = &[Who::App, Who::ANY_SESSION];

const FIRST: [First<Session>; 1] = [("start", Session::Starting, STARTERS)];

const MOVES: [Move<Session>; 11] = [
    (Session::Starting, "started", Session::Working, RUNNERS),
    (Session::Starting, "end", Session::Ended, ENDERS),
    (
        Session::Working,
        "needs_approval",
        Session::WaitsForApproval,
        SESSION,
    ),
    (Session::Working, "step_ended", Session::Idle, SESSION),
    (Session::Working, "end", Session::Ended, ENDERS),
    (
        Session::WaitsForApproval,
        "approved",
        Session::Working,
        YOU_OR_SESSION,
    ),
    (Session::WaitsForApproval, "end", Session::Ended, ENDERS),
    (Session::Idle, "prompt", Session::Working, APP_OR_SESSION),
    (Session::Idle, "end", Session::Ended, ENDERS),
    (Session::Ended, "resume", Session::Starting, STARTERS),
    (Session::Starting, "stalled", Session::Ended, SESSION),
];

/// True when a session in `state` since `since` has lasted past that state's time at `now` (Starting 10 minutes,
/// Idle 30): it is closed. An unknown state is never overdue.
pub fn overdue(state: &str, since: i64, now: i64) -> bool {
    Session::ALL
        .iter()
        .map(|session| def(*session))
        .any(|known| known.id == state && known.overdue(since, now))
}

/// The word a state shows: "Working", "Idle"; an unknown state is its own word.
pub fn state_word(state: &str) -> String {
    Session::ALL
        .iter()
        .map(|session| def(*session))
        .find(|known| known.id == state)
        .map_or_else(|| state.to_string(), |known| known.word.to_string())
}

/// When a session in `state` since `since` is closed for lasting too long; none for a state that waits as long as it
/// takes (or one nobody knows).
pub fn closes_at(state: &str, since: i64) -> Option<i64> {
    Session::ALL
        .iter()
        .map(|session| def(*session))
        .find(|known| known.id == state)
        .and_then(|known| known.limit)
        .map(|minutes| since + i64::from(minutes) * 60)
}

pub fn register(registry: &mut Registry) {
    registry.add(table());
}

fn table() -> TableDef {
    build("session", Session::ALL, def, &FIRST, &MOVES)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_table_is_whole() {
        table().check().unwrap();
    }

    #[test]
    fn a_state_past_its_time_is_overdue_and_one_without_a_time_never_is() {
        let minutes = |count: i64| count * 60;
        assert!(
            !overdue("idle", 0, minutes(30)),
            "the limit itself is not past it"
        );
        assert!(overdue("idle", 0, minutes(30) + 1));
        assert!(!overdue("starting", 0, minutes(10)));
        assert!(overdue("starting", 0, minutes(10) + 1));
        for waits_long in ["working", "waits_for_approval", "ended", "unheard-of"] {
            assert!(!overdue(waits_long, 0, minutes(60 * 24)), "{waits_long}");
        }
    }
}
