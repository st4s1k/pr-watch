use prw_dev::lanehead::LaneHead;
use prw_dev::reader::flight::{Flight, InFlight};
use prw_dev::reader::gateheld::GatePause;
use prw_dev::reader::items::{Listed, Priority};
use prw_dev::reader::queue::QueueRow;
use prw_dev::reader::runner::{Runner, State};
use prw_dev::reader::shipping::StageState;
use prw_dev::reader::stages::{Stage, StageName};
use prw_dev::snapshot::Lane;
use prw_dev::Error;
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

fn lane_with_rows(rows: Vec<QueueRow>) -> Lane {
    Lane {
        key: "tools",
        title: "Dev tools",
        name: "tools",
        runner: Err(Error::Unread("unused".into())),
        flight: Err(Error::Unread("unused".into())),
        queue: Listed {
            rows,
            ..Listed::default()
        },
        parked: Listed::default(),
        later: Listed::default(),
        done: Ok(vec![]),
        stuck: None,
        wait: None,
    }
}

#[test]
fn blocked_fact_is_zero_plain_without_tooltip_when_no_items_wait() {
    let lane = lane_with_rows(vec![QueueRow {
        id: "a".into(),
        title: "Ready item".into(),
        ..QueueRow::default()
    }]);
    let head = LaneHead::of(&lane, &prw_dev::snapshot::Snapshot::empty());
    let blocked = head
        .facts
        .iter()
        .find(|f| f.what == "blocked")
        .expect("blocked fact");
    assert_eq!(blocked.value, "0");
    assert_eq!(blocked.tone, Tone::Plain);
    assert!(!blocked.lit);
    assert_eq!(blocked.tip, None);
}

#[test]
fn blocked_fact_counts_blocked_items_and_lists_their_titles_and_reasons_in_tooltip() {
    let lane = lane_with_rows(vec![
        QueueRow {
            id: "a".into(),
            title: "First blocked".into(),
            waits: "picture drawn, waits for your Yes".into(),
            ..QueueRow::default()
        },
        QueueRow {
            id: "b".into(),
            title: "Ready item".into(),
            ..QueueRow::default()
        },
    ]);
    let head = LaneHead::of(&lane, &prw_dev::snapshot::Snapshot::empty());
    let blocked = head
        .facts
        .iter()
        .find(|f| f.what == "blocked")
        .expect("blocked fact");
    assert_eq!(blocked.value, "1");
    assert_eq!(blocked.tone, Tone::Amber);
    assert!(blocked.lit);
    assert_eq!(
        blocked.tip.as_deref(),
        Some("First blocked · picture drawn, waits for your Yes")
    );
}

#[test]
fn blocked_tooltip_joins_multiple_blocked_items_with_newlines_and_skips_building() {
    let lane = lane_with_rows(vec![
        QueueRow {
            id: "a".into(),
            title: "First".into(),
            waits: "picture drawn, waits for your Yes".into(),
            ..QueueRow::default()
        },
        QueueRow {
            id: "b".into(),
            title: "Second".into(),
            waits: "needs topics-use-two-deterministic-buckets-nee".into(),
            ..QueueRow::default()
        },
        QueueRow {
            id: "c".into(),
            title: "Building".into(),
            building: true,
            waits: "should not appear".into(),
            ..QueueRow::default()
        },
    ]);
    let head = LaneHead::of(&lane, &prw_dev::snapshot::Snapshot::empty());
    let blocked = head
        .facts
        .iter()
        .find(|f| f.what == "blocked")
        .expect("blocked fact");
    assert_eq!(blocked.value, "2");
    assert_eq!(
        blocked.tip.as_deref(),
        Some(
            "First · picture drawn, waits for your Yes\nSecond · needs topics-use-two-deterministic-buckets-nee"
        )
    );
}
