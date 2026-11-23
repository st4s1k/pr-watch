use super::{Apply, READ_STARTS_WITH};
use prw_core::statedir::StateDir;
use serde_json::{json, Value};
use std::fs;

/// A state folder of its own holding this config.json.
fn world(name: &str, config: &Value) -> StateDir {
    let folder = std::env::temp_dir().join(format!("prw-usageset-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&folder);
    fs::create_dir_all(&folder).unwrap();
    let state_dir = StateDir::new(folder);
    fs::write(state_dir.config(), config.to_string()).unwrap();
    state_dir
}

fn saved(state_dir: &StateDir) -> Value {
    serde_json::from_str(&fs::read_to_string(state_dir.config()).unwrap()).expect("config.json")
}

fn set(state_dir: &StateDir, key: &str, value: &str) -> Value {
    Apply::of(state_dir).set(key, &json!(value), "test: usage")
}

#[test]
fn a_limit_picked_from_the_list_is_saved_as_a_number() {
    let state_dir = world("share", &json!({"me": "me", "usage": {"read": true}}));
    for (key, value) in [
        ("usage.week", "20"),
        ("usage.window", "5"),
        ("usage.stop_week", "90"),
        ("usage.stop_window", "70"),
    ] {
        let done = set(&state_dir, key, value);
        assert_eq!(done["ok"], json!(true), "{key}: {done}");
    }
    let usage = saved(&state_dir)["usage"].clone();
    assert_eq!(
        usage,
        json!({"read": true, "week": 20, "window": 5, "stop_week": 90, "stop_window": 70})
    );
}

#[test]
fn a_limit_off_the_list_is_refused_with_the_choices_and_nothing_is_saved() {
    let state_dir = world("off-list", &json!({"me": "me", "usage": {"week": 20}}));
    let done = set(&state_dir, "usage.week", "25");
    assert_eq!(done["ok"], json!(false));
    assert_eq!(
        done["errors"]["usage.week"],
        json!("5, 10, 20, 30 or 50 %, or empty for no limit")
    );
    let done = set(&state_dir, "usage.stop_week", "50");
    assert_eq!(
        done["errors"]["usage.stop_week"],
        json!("70, 80 or 90 %, or empty for off")
    );
    assert_eq!(saved(&state_dir)["usage"], json!({"week": 20}));
}

#[test]
fn an_empty_value_clears_the_limit_to_none() {
    let state_dir = world(
        "clear",
        &json!({"me": "me", "usage": {"week": 20, "stop_week": 90}}),
    );
    assert_eq!(set(&state_dir, "usage.week", "")["ok"], json!(true));
    assert_eq!(saved(&state_dir)["usage"], json!({"stop_week": 90}));
}

#[test]
fn a_switch_is_saved_as_on_or_off_and_nothing_else_is() {
    let state_dir = world("switch", &json!({"me": "me", "usage": {}}));
    assert_eq!(set(&state_dir, "usage.resume", "true")["ok"], json!(true));
    assert_eq!(saved(&state_dir)["usage"]["resume"], json!(true));
    assert_eq!(set(&state_dir, "usage.resume", "false")["ok"], json!(true));
    assert_eq!(saved(&state_dir)["usage"]["resume"], json!(false));
    let done = set(&state_dir, "usage.resume", "maybe");
    assert_eq!(done["errors"]["usage.resume"], json!("on or off"));
    assert_eq!(saved(&state_dir)["usage"]["resume"], json!(false));
}

#[test]
fn the_gap_is_a_number_above_zero_and_at_most_the_week() {
    let state_dir = world("gap", &json!({"me": "me", "usage": {}}));
    assert_eq!(set(&state_dir, "usage.gap", "2.5")["ok"], json!(true));
    assert_eq!(saved(&state_dir)["usage"]["gap"], json!(2.5));
    assert_eq!(set(&state_dir, "usage.gap", "3")["ok"], json!(true));
    assert_eq!(saved(&state_dir)["usage"]["gap"], json!(3));
    for bad in ["0", "-1", "101", "a bit"] {
        let done = set(&state_dir, "usage.gap", bad);
        assert_eq!(
            done["errors"]["usage.gap"],
            json!("a number above 0, up to 100, in % of your week, or empty for the default"),
            "{bad}"
        );
    }
    assert_eq!(saved(&state_dir)["usage"]["gap"], json!(3));
}

#[test]
fn turning_the_read_on_with_no_limit_set_starts_with_the_page_s_limits() {
    let state_dir = world("starts", &json!({"me": "me", "usage": {"read": false}}));
    assert_eq!(set(&state_dir, "usage.read", "true")["ok"], json!(true));
    let usage = saved(&state_dir)["usage"].clone();
    assert_eq!(usage["read"], json!(true));
    for (key, value) in READ_STARTS_WITH {
        assert_eq!(usage[key], json!(value), "{key}");
    }
}

#[test]
fn turning_the_read_on_keeps_a_limit_that_was_set() {
    let state_dir = world(
        "keeps",
        &json!({"me": "me", "usage": {"read": false, "window": 10}}),
    );
    set(&state_dir, "usage.read", "true");
    assert_eq!(
        saved(&state_dir)["usage"],
        json!({"read": true, "window": 10})
    );
}

#[test]
fn a_key_the_usage_block_does_not_have_is_not_a_setting() {
    let state_dir = world("unknown", &json!({"me": "me"}));
    let done = set(&state_dir, "usage.colour", "red");
    assert_eq!(done["errors"]["usage.colour"], json!("not a setting"));
}
