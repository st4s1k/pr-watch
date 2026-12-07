use prw_types::clock;
use serde_json::{json, Value};

use super::Timeline;

fn repo(start: Option<i64>, end: i64, slow: bool) -> Value {
    json!({"name": "api", "start": start.map(clock::stamp_ms), "end": start.map(|_| clock::stamp_ms(end)),
        "slow": slow})
}

#[test]
fn each_repo_is_a_bar_on_one_time_axis_from_the_first_start_to_the_last_end() {
    let repos = json!([
        repo(Some(1_000), 3_000, false),
        repo(Some(2_000), 5_000, true)
    ]);
    let bars = Timeline(&repos).bars();
    assert_eq!(
        bars,
        [
            json!({"from": 0.0, "to": 0.5, "slow": false}),
            json!({"from": 0.25, "to": 1.0, "slow": true}),
        ]
    );
}

#[test]
fn a_skipped_repo_has_no_bar_and_keeps_its_place() {
    let repos = json!([repo(None, 0, false), repo(Some(1_000), 2_000, false)]);
    let bars = Timeline(&repos).bars();
    assert_eq!(bars[0], Value::Null);
    assert_eq!(bars[1], json!({"from": 0.0, "to": 1.0, "slow": false}));
}

#[test]
fn a_step_with_no_repos_has_no_bars() {
    assert_eq!(Timeline(&Value::Null).bars(), Vec::<Value>::new());
}
