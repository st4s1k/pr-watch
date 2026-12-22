use prw_types::clock;
use serde_json::{json, Value};

use super::WaitBody;

const NOW: &str = "2026-11-02T10:00:00Z";

fn conditions(read_at: &str) -> Value {
    std::env::set_var("PRW_ZONE_OFFSET_MINUTES", "0");
    let fix = json!({"key": "app#197", "state": "review needed", "readAt": read_at});
    let pr = json!({"wait": {"mark": {"who": "you", "what": "Hold.", "conditions": [
        {"text": "Columns filled", "status": "met", "by": "ann", "at": "2026-11-02T09:40:00Z",
            "names": [], "pr": null},
        {"text": "Fix merged", "status": "not met", "names": [fix], "pr": fix},
    ]}}});
    serde_json::to_value(WaitBody::build(
        &pr,
        "orders#12",
        clock::parse(NOW).unwrap(),
    ))
    .unwrap()["mark"]["conditions"]
        .clone()
}

#[test]
fn a_hand_mark_says_who_marked_it_and_when() {
    assert_eq!(
        conditions("2026-11-02T09:59:00Z")[0]["marked"],
        "marked by ann, 09:40"
    );
}

#[test]
fn a_pr_read_over_ten_minutes_ago_says_how_long_ago() {
    let stale = conditions("2026-11-02T09:48:00Z");
    assert_eq!(
        (&stale[1]["pr"]["seen"], &stale[1]["names"][0]["seen"]),
        (&json!("seen 12 min ago"), &json!("seen 12 min ago"))
    );
    let fresh = conditions("2026-11-02T09:55:00Z");
    assert_eq!(fresh[1]["pr"]["seen"], Value::Null);
}
