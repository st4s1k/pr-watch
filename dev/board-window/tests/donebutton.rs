// The header's "Done N" (donebutton.rs): N is the sum of the lanes' done, a lane not read makes it "?", and the popup's
// rows give each lane's mark in words. No window opens.
use prw_dev::donebutton::{rows, since};
use prw_dev::lanehead::LaneHead;
use prw_dev::read::lanes;
use prw_dev::reader::done::{DoneRow, LaneDone};
use serde_json::{json, Value};

fn row() -> DoneRow {
    DoneRow {
        day: "11-19 10:00".into(),
        title: "T".into(),
        sha: String::new(),
        sonar: String::new(),
        md: String::new(),
        size: String::new(),
        vip: false,
    }
}

fn done(n: usize) -> Value {
    json!(LaneDone::Ok(vec![row(); n]))
}

fn world() -> Value {
    json!({
        "done": {"queue": done(2), "bugs": done(0), "testfix": done(1), "tools": done(3), "refactor": done(0)},
        "doneMarks": {"queue": "2026-11-19 09:30", "bugs": "2026-11-18 17:05", "tools": null}
    })
}

#[test]
fn n_is_the_sum_of_the_lanes() {
    assert_eq!(LaneHead::done_total(&lanes(&world())), Some(6));
}

#[test]
fn one_lane_not_read_makes_it_unknown() {
    let mut r = world();
    r["done"]["bugs"] = Value::Null;
    assert_eq!(LaneHead::done_total(&lanes(&r)), None);
}

#[test]
fn rows_are_in_lane_order_with_marks_in_words() {
    let got = rows(&world(), &lanes(&world()), "2026-11-19");
    let said: Vec<_> = got
        .iter()
        .map(|r| (r.lane, r.done, r.since.as_str()))
        .collect();
    assert_eq!(
        said,
        [
            ("Features", Some(2), "since 09:30"),
            ("Bugs", Some(0), "since 11-18 17:05"),
            ("Tests", Some(1), "never marked"),
            ("Tools", Some(3), "never marked"),
            ("Refactor", Some(0), "never marked"),
        ]
    );
}

#[test]
fn a_mark_from_today_shows_only_its_time() {
    assert_eq!(since(Some("2026-11-19 14:05"), "2026-11-19"), "since 14:05");
    assert_eq!(since(None, "2026-11-19"), "never marked");
}
