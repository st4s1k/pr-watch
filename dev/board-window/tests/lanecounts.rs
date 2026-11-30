mod common;
use common::{by, picture, running, saved, settle, WIDE};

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
    let words: Vec<_> = head
        .facts
        .iter()
        .map(|f| f.what.as_str())
        .filter(|w| *w != "of the week")
        .collect();
    assert_eq!(words, ["waiting", "done", "parked", "later"]);
    let later = by(&head, "later");
    assert_eq!(later.value, "2");
    assert!(later.lit, "the words of the later count are teal too");
    assert_eq!(format!("{:?}", later.tone), "Later");
    let none = LaneHead::of(&all[1], &read);
    let none = by(&none, "later");
    assert_eq!(none.value, "0");
    assert_eq!(
        format!("{:?}", none.tone),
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
    let sum = |what: &str| {
        all.iter()
            .map(|l| {
                by(&LaneHead::of(l, &read), what)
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
            (sum("waiting"), "waiting".to_string()),
            (sum("done"), "done".to_string()),
            (sum("parked"), "parked".to_string()),
            ("7".to_string(), "later".to_string())
        ]
    );
    assert_eq!(
        format!("{:?}", total[2].tone),
        if sum("parked") == "0" {
            "Plain"
        } else {
            "Warn"
        }
    );
    assert!(
        sum("waiting") != "0" || sum("done") != "0" || sum("parked") != "0",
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
