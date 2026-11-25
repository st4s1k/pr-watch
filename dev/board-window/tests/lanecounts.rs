// The counts in a lane's header and in the Lanes title (src/lanehead.rs): "N waiting  N done  N parked  N later", each lane's
// own, and the Lanes title's the five lanes added up (the maintainer, 2026-11-14: the title shows the totals in the same look;
// the item devboard-queue-tables-three-changes: "N later" in grey after parked in every lane's header).
mod common;
use common::{picture, running, saved, settle, WIDE};

use prw_dev::lanehead::LaneHead;
use prw_dev::read::lanes;
use serde_json::json;

fn later_items(n: usize) -> serde_json::Value {
    let rows: Vec<_> = (0..n).map(|i| json!({"title": format!("Later {i}"), "day": "10-22 23:24", "valuable": "kept", "id": format!("later-{i}")})).collect();
    json!({ "rows": rows })
}

#[test]
fn a_lane_header_counts_its_later_items_after_parked_in_teal_while_any() {
    let mut read = saved();
    read["later"] = json!({"queue": later_items(2), "bugs": later_items(0)});
    let all = lanes(&read);
    let head = LaneHead::of(&all[0], &read);
    let words: Vec<_> = head.facts.iter().map(|f| f.what.as_str()).collect();
    assert_eq!(words, ["waiting", "done", "parked", "later"]);
    let later = &head.facts[3];
    assert_eq!(later.value, "2");
    assert!(later.lit, "the words of the later count are teal too");
    assert_eq!(format!("{:?}", later.tone), "Later");
    let none = LaneHead::of(&all[1], &read);
    assert_eq!(
        (none.facts[3].value.as_str(), none.facts[3].what.as_str()),
        ("0", "later")
    );
    assert_eq!(
        format!("{:?}", none.facts[3].tone),
        "Plain",
        "a lane with no later item is plain (and so dim)"
    );
}

#[test]
fn the_lanes_title_adds_up_the_five_lanes_counts() {
    let mut read = saved();
    read["later"] =
        json!({"queue": later_items(2), "bugs": later_items(1), "tools": later_items(4)});
    let all = lanes(&read);
    assert_eq!(all.len(), 5);
    let sum = |at: usize| {
        all.iter()
            .map(|l| {
                LaneHead::of(l, &read).facts[at]
                    .value
                    .parse::<usize>()
                    .unwrap()
            })
            .sum::<usize>()
            .to_string()
    };
    let total = LaneHead::totals(&all);
    let said: Vec<(String, String)> = total
        .iter()
        .map(|f| (f.value.clone(), f.what.clone()))
        .collect();
    assert_eq!(
        said,
        [
            (sum(0), "waiting".to_string()),
            (sum(1), "done".to_string()),
            (sum(2), "parked".to_string()),
            ("7".to_string(), "later".to_string())
        ]
    );
    // parked is amber while any is parked, plain at 0, as in a lane's header
    assert_eq!(
        format!("{:?}", total[2].tone),
        if sum(2) == "0" { "Plain" } else { "Warn" }
    );
    assert!(
        sum(0) != "0" || sum(1) != "0" || sum(2) != "0",
        "the saved read has some counts to add"
    );
}

#[test]
fn a_lane_whose_done_could_not_be_read_makes_the_title_s_done_a_red_question_mark() {
    let mut read = saved();
    read["done"]["bugs"] = json!({"Err": "not read"});
    let total = LaneHead::totals(&lanes(&read));
    assert_eq!(
        (total[1].value.as_str(), format!("{:?}", total[1].tone)),
        ("?", "Bad".to_string())
    );
}

#[test]
fn the_title_shows_its_counts_on_the_board() {
    let mut read = saved();
    read["later"] = json!({"queue": later_items(2), "bugs": later_items(1)});
    let mut h = running(read, &prw_dev::Recorder::new(), WIDE);
    settle(&mut h);
    let title = common::card(&h, "QUEUES");
    assert!(title.frame.height() > 0.0);
    picture(&mut h, "lanes-title-counts", Some(title.frame));
}
