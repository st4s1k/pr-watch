use super::LaneHead;
use crate::read::Lane;
use crate::reader::flight::{Flight, InFlight};
use crate::reader::items::{Listed, Priority};
use crate::reader::shipping::StageState;
use crate::reader::stages::{Stage, StageName};
use crate::Error;

#[test]
fn stuck_words_picks_stage_marked_stuck_over_earlier_running_stage() {
    let flight = Flight {
        item: "Example".into(),
        commit: String::new(),
        pushed: None,
        size: None,
        kind: None,
        units: None,
        usual: None,
        stages: vec![
            Stage::new(StageName::Check, StageState::Running, "14", "min", "", 5.0),
            Stage::waits(StageName::Push, "1 min", 1.0).stuck(14.0, 1.0, "the watchdog gave up"),
        ],
        since: String::new(),
        by: None,
        release_eta: String::new(),
        priority: Priority::Medium,
        check_logs: vec![],
        parts: None,
        step: None,
        earlier: String::new(),
        source: None,
        estimate: None,
    };
    let lane = Lane {
        key: "bugs",
        title: "App bugs",
        name: "bugs",
        runner: Err(Error::Unread("unused".into())),
        flight: Ok(InFlight::Item(Box::new(flight))),
        queue: Listed::default(),
        parked: Listed::default(),
        later: Listed::default(),
        done: Ok(vec![]),
        stuck: None,
        wait: None,
    };
    assert_eq!(LaneHead::stuck_words(&lane), "Stuck · Push stuck 14 min");
}
