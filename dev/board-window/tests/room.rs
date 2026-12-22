use jiff::Timestamp;
use prw_dev::loops::gate::GateAsk;
use prw_dev::reader::gateheld::GatePause;
use prw_dev::reader::queue::QueueRow;
use prw_dev::reader::runner::{Runner, State};
use prw_dev::reader::settings::{Settings, Source};
use prw_dev::room::*;
use prw_dev::session::masters::Masters;
use serde_json::{json, Value};

fn runner() -> Runner {
    Runner {
        running: true,
        state: State::Waiting,
        paused: None::<GatePause>,
        stopped: None,
        bugs_wait: 0,
        building: None,
        ship: None,
        mac_held: String::new(),
        wait_for: String::new(),
        release_suite: false,
    }
}

fn world(features_on_agy: bool, switch: bool) -> Value {
    let item = |t: &str, building: bool| QueueRow {
        title: t.into(),
        building,
        cost: Some(30.0),
        spent: Some(10.0),
        ..QueueRow::default()
    };
    let mut set = Settings {
        on: Masters::two(false, switch),
        ..Settings::default()
    };
    set.orders.plan = set.orders.build.clone();
    set.lanes.get_mut("").unwrap().source = Ok(if features_on_agy {
        Source::Antigravity
    } else {
        Source::Subscription
    });
    set.lanes.get_mut("bugs").unwrap().source = Ok(Source::Subscription);
    json!({
        "runners": {"queue": Ok::<_, String>(runner()), "bugs": Ok::<_, String>(runner())},
        "queues": {"queue": {"rows": [item("a", true), item("b", false)]}, "bugs": {"rows": [item("x", true)]}},
        "settings": set,
    })
}

#[test]
fn a_lane_on_antigravity_spends_none_and_takes_no_turn() {
    let flying = |read: &Value, asks: Option<&str>| {
        Room::running(read, asks, &Value::Null, Timestamp::now())
    };
    let on = world(true, true);
    assert_eq!(
        flying(&on, None),
        20.0,
        "only the bug runner's x: 30 less 10"
    );
    assert!(
        Room::next_build(&on).is_none(),
        "the bug runner has no waiting item, the features runner takes no turn"
    );
    let off = world(true, false);
    assert_eq!(
        flying(&off, None),
        40.0,
        "the switch off: the subscription, a counts"
    );
    assert_eq!(
        flying(&off, Some("bugs")),
        20.0,
        "the runner that asks: its own build x is left out"
    );
    assert_eq!(Room::next_build(&off).unwrap().title, "b");
    assert_eq!(
        flying(&world(false, true), None),
        40.0,
        "picked another source: a counts"
    );
}

fn waiting_world(here: &str, paused: bool) -> Value {
    let mut read = world(false, true);
    read["queues"]["queue"]["rows"] = json!([
        {"id": "q1", "title": "b", "building": false, "cost": 30.0}
    ]);
    read["holds"] = json!({"pause": null, "lanes": {}, "here": {}, "stops": {}, "stop": null});
    if !here.is_empty() {
        read["holds"]["here"] = json!({"queue": here});
    }
    if paused {
        read["holds"]["lanes"] = json!({"queue": {"Ok": "2026-10-13T01:00:00Z"}});
    }
    read
}

#[test]
fn a_held_lanes_claim_makes_no_room_wait() {
    let now: Timestamp = "2026-10-13T02:00:00Z".parse().unwrap();
    let claims = json!({"queue": {"title": "b", "cost": 30.0, "at": "2026-10-13T01:55:00Z"}});
    let flying = |read: &Value| Room::running(read, Some("bugs"), &claims, now);
    assert_eq!(flying(&waiting_world("", false)), 30.0, "it starts next");
    assert_eq!(
        flying(&waiting_world("q1", false)),
        0.0,
        "at its Pause here"
    );
    assert_eq!(
        flying(&waiting_world("", true)),
        0.0,
        "paused after it claimed"
    );
    let mut stopped = waiting_world("", false);
    stopped["runners"]["queue"]["Ok"]["running"] = json!(false);
    assert_eq!(flying(&stopped), 0.0, "stopped");
}

#[test]
fn a_claim_for_a_part_counts_until_that_part_builds() {
    let now: Timestamp = "2026-10-13T02:00:00Z".parse().unwrap();
    let claim = |part: u32| json!({"queue": {"title": "b", "part": part, "cost": 30.0, "at": "2026-10-13T01:55:00Z"}});
    let mut read = waiting_world("", false);
    read["queues"]["queue"]["rows"][0]["building"] = json!(true);
    read["queues"]["queue"]["rows"][0]["spent"] = json!(0.0);
    read["queues"]["queue"]["rows"][0]["parts"] =
        json!({"part": 13, "total": 15, "pushes": 0, "last_push": null, "queued": false});
    let flying = |claims: &Value| Room::running(&read, Some("bugs"), claims, now);
    assert_eq!(
        flying(&claim(14)),
        60.0,
        "part 13 builds, part 14 is claimed"
    );
    assert_eq!(
        flying(&claim(13)),
        30.0,
        "part 13 builds: its claim is spent"
    );
}

#[test]
fn a_building_rows_claim_costs_its_parts_left_over_the_total() {
    let now: Timestamp = "2026-10-13T02:00:00Z".parse().unwrap();
    for left in 1..=3u32 {
        let mut read = waiting_world("", false);
        read["usage"] = json!({"week_unit": 10.0});
        read["queues"]["queue"]["rows"][0]["building"] = json!(true);
        read["queues"]["queue"]["rows"][0]["spent"] = json!(0.0);
        read["queues"]["queue"]["rows"][0]["parts"] = json!({"part": 10 - left, "total": 10, "pushes": 0, "last_push": null, "queued": false});
        let without = Room::running(&read, Some("bugs"), &json!({}), now);
        let (_, claim) = GateAsk::room(&read, "queue", &json!({}), now);
        let claims = json!({"queue": claim.unwrap()});
        let with = Room::running(&read, Some("bugs"), &claims, now);
        assert!(
            (with - without - f64::from(left) * 3.0).abs() < 1e-9,
            "{left} parts left"
        );
    }
}
