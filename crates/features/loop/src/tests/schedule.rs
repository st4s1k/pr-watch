use super::*;
use serde_json::json;

const NINE: u32 = 9 * 60;
const TEN_PM: u32 = 22 * 60;

fn timing(interval: u64, after_hours: u64, hours: &serde_json::Value) -> Timing {
    Timing {
        interval,
        after_hours,
        hours: settings::hours_of(hours),
    }
}

#[test]
fn the_hours_hold_in_local_time() {
    let day = timing(
        60,
        3600,
        &json!({"on": true, "from": "08:00", "to": "19:00"}),
    );
    assert!(day.working(NINE) && !day.working(TEN_PM));
    assert!(!day.working(7 * 60 + 59) && day.working(8 * 60) && !day.working(19 * 60));
    let night = timing(
        60,
        3600,
        &json!({"on": true, "from": "22:00", "to": "06:00"}),
    );
    assert!(night.working(23 * 60) && night.working(5 * 60) && !night.working(NINE));
    let all_day = timing(
        60,
        3600,
        &json!({"on": true, "from": "08:00", "to": "08:00"}),
    );
    assert!(all_day.working(3 * 60));
    let off = timing(
        60,
        3600,
        &json!({"on": false, "from": "08:00", "to": "19:00"}),
    );
    assert!(off.working(TEN_PM), "off: always working");
    let old = timing(60, 3600, &json!({"from": "08:00", "to": "19:00"}));
    assert!(!old.working(TEN_PM), "hours with no on have them on");
}

#[test]
fn the_interval_follows_the_hours() {
    let t = timing(
        60,
        3600,
        &json!({"on": true, "from": "08:00", "to": "19:00"}),
    );
    assert_eq!(t.mode(NINE), Mode::Every(60));
    assert_eq!(t.mode(TEN_PM), Mode::Every(3600));
    let manual = timing(0, 0, &json!({"on": true, "from": "08:00", "to": "19:00"}));
    assert_eq!(
        (manual.mode(NINE), manual.mode(TEN_PM)),
        (Mode::Manual, Mode::Manual)
    );
}

#[test]
fn power_on_checks_at_once_but_not_in_manual() {
    assert!(starts_on_power_on(Mode::Every(3600)));
    assert!(!starts_on_power_on(Mode::Manual));
}

#[test]
fn a_check_is_due_after_the_interval_from_the_last_end() {
    let every = Mode::Every(60);
    assert!(due(every, None, false, false), "none yet: at once");
    assert!(!due(every, Some(59.0), false, false));
    assert!(due(every, Some(60.0), false, false));
    assert!(
        !due(Mode::Manual, None, false, false),
        "Manual: not by itself"
    );
    assert!(
        due(Mode::Manual, Some(1.0), true, false),
        "Check now, also in Manual"
    );
    assert!(
        due(every, Some(30.0), false, true),
        "a pause looks again sooner"
    );
}

#[test]
fn in_manual_only_a_pause_makes_a_look_due() {
    let manual = Mode::Manual;
    assert!(!due(manual, Some(29.0), false, true));
    assert!(due(manual, Some(30.0), false, true));
    assert!(!due(manual, None, false, false));
    assert!(!due(manual, Some(86_400.0), false, false));
}
