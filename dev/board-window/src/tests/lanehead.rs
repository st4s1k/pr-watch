use super::LaneHead;
use crate::read::Lane;
use crate::reader::flight::{Flight, InFlight};
use crate::reader::gateheld::GatePause;
use crate::reader::items::{Listed, Priority};
use crate::reader::runner::{Runner, State};
use crate::reader::shipping::StageState;
use crate::reader::stages::{Stage, StageName};
use crate::Error;
use prw_ui::theme::Tone;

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

#[test]
fn state_shows_pause_reason_when_runner_is_paused() {
    let runner = Runner {
        running: true,
        state: State::Paused,
        paused: Some(GatePause {
            until: "GitHub not answering since 10:03".into(),
            next_look: String::new(),
        }),
        stopped: None,
        bugs_wait: 0,
        building: None,
        ship: None,
        mac_held: String::new(),
        wait_for: String::new(),
        release_suite: false,
    };
    let lane = Lane {
        key: "tools",
        title: "Dev tools",
        name: "tools",
        runner: Ok(runner),
        flight: Err(Error::Unread("unused".into())),
        queue: Listed::default(),
        parked: Listed::default(),
        later: Listed::default(),
        done: Ok(vec![]),
        stuck: None,
        wait: None,
    };
    assert_eq!(
        LaneHead::state(&lane),
        (
            "Waits for room until GitHub not answering since 10:03".into(),
            Tone::Muted,
            false
        )
    );
}

#[test]
fn state_shows_waits_for_room_when_paused_without_details() {
    let runner = Runner {
        running: true,
        state: State::Paused,
        paused: None,
        stopped: None,
        bugs_wait: 0,
        building: None,
        ship: None,
        mac_held: String::new(),
        wait_for: String::new(),
        release_suite: false,
    };
    let lane = Lane {
        key: "tools",
        title: "Dev tools",
        name: "tools",
        runner: Ok(runner),
        flight: Err(Error::Unread("unused".into())),
        queue: Listed::default(),
        parked: Listed::default(),
        later: Listed::default(),
        done: Ok(vec![]),
        stuck: None,
        wait: None,
    };
    assert_eq!(
        LaneHead::state(&lane),
        ("Waits for room".into(), Tone::Muted, false)
    );
}
