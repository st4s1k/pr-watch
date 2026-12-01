use crate::common;
use common::{by, picture, running, saved, settle, WIDE};

use prw_dev::lanehead::LaneHead;
use prw_dev::read::lanes;
use prw_dev::reader::items::Priority;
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
    let total = LaneHead::totals(&all, &json!({}));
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
    let total = LaneHead::totals(&lanes(&read), &json!({}));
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

fn costed(read: &serde_json::Value, costs: &[f64]) -> Vec<prw_dev::read::Lane> {
    let mut all = lanes(read);
    for (l, cost) in all.iter_mut().zip(costs) {
        l.queue.rows = vec![prw_dev::reader::queue::QueueRow {
            cost: Some(*cost),
            ..Default::default()
        }];
    }
    for l in all.iter_mut().skip(costs.len()) {
        l.queue.rows.clear();
    }
    all
}

fn words(total: &[prw_dev::parts::Fact]) -> Vec<&str> {
    total.iter().map(|f| f.what.as_str()).collect()
}

#[test]
fn the_lanes_title_adds_the_lanes_sums_before_it_rounds() {
    let read = json!({"usage": {"week_unit": 10.0}});
    let all = costed(&read, &[3.4, 3.4]);
    let one = |l: &prw_dev::read::Lane| by(&LaneHead::of(l, &read), "of the week").value.clone();
    assert_eq!(one(&all[0]), "≈ 0.3\u{a0}%");
    assert_eq!(one(&all[1]), "≈ 0.3\u{a0}%");
    let total = LaneHead::totals(&all, &read);
    assert_eq!(
        words(&total),
        ["waiting", "of the week", "done", "parked", "later"]
    );
    assert_eq!(total[1].value, "≈ 0.7\u{a0}%");
}

#[test]
fn the_lanes_title_has_no_sum_without_a_week_unit() {
    for read in [json!({}), json!({"usage": {"week_unit": 0}})] {
        let total = LaneHead::totals(&costed(&read, &[3.4]), &read);
        assert_eq!(words(&total), ["waiting", "done", "parked", "later"]);
    }
}

#[test]
fn the_lanes_title_says_under_a_tenth_for_a_small_sum() {
    let read = json!({"usage": {"week_unit": 10.0}});
    let total = LaneHead::totals(&costed(&read, &[0.2, 0.3]), &read);
    assert_eq!(total[1].value, "under 0.1\u{a0}%");
}

fn with_priorities(read: &serde_json::Value, rows: &[&[Priority]]) -> Vec<prw_dev::read::Lane> {
    let mut all = lanes(read);
    for (l, priorities) in all.iter_mut().zip(rows) {
        l.queue.rows = priorities
            .iter()
            .map(|p| prw_dev::reader::queue::QueueRow {
                priority: *p,
                ..Default::default()
            })
            .collect();
    }
    for l in all.iter_mut().skip(rows.len()) {
        l.queue.rows.clear();
    }
    all
}

#[test]
fn a_lane_header_and_the_lanes_title_count_urgent_waiting_items_after_waiting() {
    let all = with_priorities(
        &json!({}),
        &[&[Priority::Urgent, Priority::High], &[Priority::Medium]],
    );
    let head = LaneHead::of(&all[0], &json!({}));
    assert_eq!(
        words(&head.facts),
        ["waiting", "urgent", "done", "parked", "later"]
    );
    let urgent = by(&head, "urgent");
    assert_eq!(urgent.value, "1");
    assert!(urgent.lit);
    assert_eq!(format!("{:?}", urgent.tone), "Bad");
    let total = LaneHead::totals(&all, &json!({}));
    assert_eq!(
        words(&total),
        ["waiting", "urgent", "done", "parked", "later"]
    );
    assert_eq!(total[1].value, "1");
    assert_eq!(format!("{:?}", total[1].tone), "Bad");
    assert_eq!(
        words(&LaneHead::of(&all[1], &json!({})).facts),
        ["waiting", "done", "parked", "later"]
    );
}

#[test]
fn the_urgent_count_sits_after_the_week_and_skips_a_building_item() {
    let read = json!({"usage": {"week_unit": 10.0}});
    let mut all = with_priorities(&read, &[&[Priority::Urgent, Priority::Urgent]]);
    all[0].queue.rows[1].building = true;
    all[0].queue.rows[0].cost = Some(3.0);
    let head = LaneHead::of(&all[0], &read);
    assert_eq!(
        words(&head.facts),
        [
            "waiting",
            "of the week",
            "urgent",
            "done",
            "parked",
            "later"
        ]
    );
    assert_eq!(by(&head, "urgent").value, "1");
}
