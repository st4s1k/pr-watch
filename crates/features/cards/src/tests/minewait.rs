use prw_types::clock;
use serde_json::{json, Value};

use super::WaitBody;
use crate::holdconditions::{HoldConditionState, HoldConditionStatus, HoldPrState};
use crate::merge_notes::{WaitMarkState, WaitState};
use crate::owncard::OwnCard;

const NOW: &str = "2026-11-02T10:00:00Z";

fn conditions(read_at: &str) -> Value {
    std::env::set_var("PRW_ZONE_OFFSET_MINUTES", "0");
    let fix = HoldPrState {
        key: "app#197".into(),
        state: "review needed".into(),
        read_at: Some(read_at.into()),
        ..HoldPrState::default()
    };
    let mut pr = OwnCard::calm();
    pr.wait = WaitState {
        mark: Some(WaitMarkState {
            who: "you".into(),
            what: "Hold.".into(),
            conditions: vec![
                HoldConditionState {
                    text: "Columns filled".into(),
                    status: HoldConditionStatus::Met,
                    by: "ann".into(),
                    at: "2026-11-02T09:40:00Z".into(),
                    ..HoldConditionState::default()
                },
                HoldConditionState {
                    text: "Fix merged".into(),
                    status: HoldConditionStatus::NotMet,
                    names: vec![fix.clone()],
                    pr: Some(fix),
                    ..HoldConditionState::default()
                },
            ],
            ..WaitMarkState::default()
        }),
        ..WaitState::default()
    };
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
