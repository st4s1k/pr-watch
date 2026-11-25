use super::*;
use crate::reader::gateheld::GatePause;
use crate::reader::runner::{Runner, State};
use crate::reader::settings::{Settings, Source};

fn runner() -> Result<Runner, String> {
    Ok(Runner {
        running: true,
        state: State::Waiting,
        paused: None::<GatePause>,
        stopped: None,
        bugs_wait: 0,
        building: None,
        ship: None,
    })
}

/// The features runner (key "queue", settings key "") builds `a` and waits with `b`; the bug runner builds `x`
fn world(features_on_agy: bool, switch: bool) -> Value {
    let item = |t: &str, building: bool| QueueRow {
        title: t.into(),
        building,
        cost: Some(30.0),
        spent: Some(10.0),
        ..QueueRow::default()
    };
    let mut set = Settings {
        antigravity_on: switch,
        ..Settings::default()
    };
    set.orders.plan = set.orders.build.clone();
    set.lanes.get_mut("").unwrap().source = Ok(if features_on_agy {
        Source::Antigravity
    } else {
        Source::Subscription
    });
    set.lanes.get_mut("bugs").unwrap().source = Ok(Source::Subscription); // the other lane spends the week
    json!({
        "runners": {"queue": runner(), "bugs": runner()},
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
