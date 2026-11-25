// `prw-dev run usage --series` (src/cmds/usage/): the week every 15 minutes, its builds' and PR Watch's courses, the live
// week's tenths and a stale reading fetched and kept. Ports of runner/ts/tests/usagegate.test.mjs and usagetenths.test.mjs.
// The temp world and the fixed clock are usagecase/mod.rs's.
mod usagecase;

use jiff::Timestamp;
use serde_json::{json, Value};
use std::fs;
use usagecase::{iso, now, tz, Case, DAY, HOUR, MIN};

/// x of a moment `hours` into the week, in % of it, to 2 decimals
fn x(hours: f64) -> f64 {
    (hours / 168.0 * 100.0 * 100.0).round() / 100.0
}

/// The y at this x of a course
fn at(course: &Value, x: f64) -> f64 {
    let point = course
        .as_array()
        .unwrap()
        .iter()
        .find(|p| (p[0].as_f64().unwrap() - x).abs() < 1e-9);
    point
        .unwrap_or_else(|| panic!("no point at {x}"))
        .get(1)
        .unwrap()
        .as_f64()
        .unwrap()
}

fn last(course: &Value) -> (f64, f64) {
    let p = course.as_array().unwrap().last().unwrap();
    (p[0].as_f64().unwrap(), p[1].as_f64().unwrap())
}

fn near(a: f64, b: f64) {
    assert!((a - b).abs() < 1e-9, "{a} is not {b}");
}

#[test]
fn the_series_every_15_minutes_ends_at_the_week() {
    let c = Case::new("series");
    let reset = now() + 7 * DAY / 2; // the week started 84 h ago
    assert_eq!(c.series(), json!({}), "no numbers: nothing to draw");
    c.reading(40.0, reset, Value::Null);
    c.log(
        "x",
        "s",
        &[
            (now() - 2 * DAY, 100000.0),
            (now() - 3 * HOUR / 2, 300000.0),
        ],
    );
    let got = c.series();
    let points = &got["points"];
    near(points[1][0].as_f64().unwrap(), x(0.25));
    for (hours, y) in [
        (0.0, 0.0),
        (35.0, 0.0),
        (36.0, 10.0),
        (82.0, 10.0),
        (83.0, 40.0),
    ] {
        near(at(points, x(hours)), y);
    }
    let end = last(points);
    near(end.0, 50.0);
    near(end.1, 40.0); // now: the week's 40 %
    near(got["opens"].as_f64().unwrap(), x(156.0));
    let start = reset - 7 * DAY;
    let days: Vec<String> = (0..7)
        .map(|d| {
            Timestamp::from_millisecond(start + d * DAY)
                .unwrap()
                .to_zoned(tz())
                .strftime("%a")
                .to_string()
        })
        .collect();
    assert_eq!(got["days"], json!(days));
    assert_eq!((days[0].as_str(), days[6].as_str()), ("Sun", "Sat"));
    assert_eq!(
        got["start"]
            .as_str()
            .unwrap()
            .parse::<Timestamp>()
            .unwrap()
            .as_millisecond(),
        start,
        "the Day view's hours count from it"
    );
}

#[test]
fn a_fall_inside_the_week_keeps_the_monday_start_and_shows_the_fall() {
    let c = Case::new("fall");
    let reset = now() + 7 * DAY / 2; // the week started 84 h ago
    c.runner("b1", now() - 3 * DAY, "build");
    c.log(
        "x",
        "s",
        &[(now() - 2 * DAY, 80000.0), (now() - 3 * HOUR / 2, 300000.0)],
    );
    c.log(
        "-Users-x-pr-watch",
        "b1",
        &[(now() - 2 * DAY, 20000.0), (now() - HOUR, 50000.0)],
    );
    c.reading(40.0, reset, Value::Null);
    c.write("state", "usage-refill.json", json!({"week_reset": iso(reset), "falls": [{"at": iso(now() - DAY), "before": 25.0, "after": 5.0}]}));
    let got = c.series();
    let ys = |course: &Value, x: f64| -> Vec<f64> {
        course
            .as_array()
            .unwrap()
            .iter()
            .filter(|p| (p[0].as_f64().unwrap() - x).abs() < 1e-9)
            .map(|p| p[1].as_f64().unwrap())
            .collect()
    };
    let points = &got["points"];
    assert_eq!(
        points[0],
        json!([0.0, 0.0]),
        "the line starts at the week's start"
    );
    near(at(points, x(36.0)), 25.0); // the real climb before the fall
    assert_eq!(
        ys(points, x(60.0)),
        vec![25.0, 5.0],
        "the fall: straight down"
    );
    assert_eq!(last(points), (50.0, 40.0)); // now: the week's 40 %
    assert!(got.get("from").is_none(), "no other start of the line");
    assert_eq!(
        got["falls"],
        json!([{"x": x(60.0), "before": 25.0, "after": 5.0, "estimate": false}])
    );
    // the builds: a fifth of the 25 before, the same share of the 5 left, then a seventh of the 35 after
    assert_eq!(ys(&got["builds"], x(60.0)), vec![5.0, 1.0]);
    assert_eq!(last(&got["builds"]), (50.0, 6.0));
}

#[test]
fn the_builds_own_use_is_the_runners_sessions_by_their_ids() {
    let c = Case::new("builds");
    let reset = now() + 7 * DAY / 2; // the week started 84 h ago: now at 50 %
    let (clone, tools, checkout) = (
        "-Users-x-pr-watch",
        "-Users-x-pr-watch-tools-wt-runner",
        "-Users-x-tickets--pr-watch-checkouts--a-1",
    );
    c.runner("b1", now() - 2 * DAY, "build");
    c.runner("d1", now() - 2 * DAY, "doctor");
    c.runner("t1", now() - DAY, "build");
    c.runner("old", reset - 7 * DAY - 13 * HOUR, "build"); // named before the week (12 h before it counts)
    c.log(clone, "b1", &[(now() - 2 * DAY, 20000.0)]);
    c.log(clone, "b1/subagents/agent-a", &[(now() - DAY, 10000.0)]);
    c.log(clone, "d1", &[(now() - DAY, 5000.0)]);
    c.log(tools, "t1", &[(now() - DAY, 5000.0)]);
    c.log(clone, "me", &[(now() - 3 * DAY / 2, 30000.0)]); // the maintainer's own, in the clone too
    c.log(clone, "old", &[(now() - 3 * DAY / 2, 10000.0)]);
    c.log(checkout, "p1", &[(now() - DAY, 20000.0)]);
    c.reading(40.0, reset, Value::Null);
    let got = c.series();
    let (points, builds, prwatch) = (&got["points"], &got["builds"], &got["prwatch"]);
    assert_eq!(
        builds.as_array().unwrap().len(),
        points.as_array().unwrap().len(),
        "at the same x"
    );
    assert_eq!(
        prwatch.as_array().unwrap().len(),
        points.as_array().unwrap().len()
    );
    near(
        builds[0][0].as_f64().unwrap(),
        points[0][0].as_f64().unwrap(),
    );
    near(at(builds, x(35.0)), 0.0);
    near(at(builds, x(36.0)), 8.0); // the build, 2 days ago
    near(at(builds, x(60.0)), 16.0); // its subagent, the doctor, the tools build
    assert_eq!(
        (last(builds), last(prwatch), last(points)),
        ((50.0, 16.0), (50.0, 8.0), (50.0, 40.0))
    );
    near(at(prwatch, x(35.0)), 0.0);
    near(at(prwatch, x(60.0)), 8.0); // flat after its one reply
}

#[test]
fn the_live_week_gets_its_tenths() {
    let c = Case::new("tenths");
    let reset = now() + (7.0 * DAY as f64 * (1.0 - 0.372)) as i64; // the calendar at 37.2 %
    let rose = json!({"at": iso(now() - HOUR), "to": 37});
    c.calibrate(1000.0);
    c.log(
        "x",
        "s",
        &[(now() - 3 * HOUR, 5000.0), (now() - 30 * MIN, 400.0)],
    );
    c.reading(37.0, reset, Value::Null); // no rise seen yet: 37.0
    near(last(&c.series()["points"]).1, 37.0);
    c.reading(37.0, reset, rose.clone()); // 400 units since 36 → 37: 0.4 %
    near(last(&c.series()["points"]).1, 37.4);
    c.reading(37.0, reset, json!({"at": iso(now() - HOUR), "to": 36})); // it went up to 36, not to this 37
    near(last(&c.series()["points"]).1, 37.0);
    c.log("x", "s", &[(now() - 30 * MIN, 2000.0)]); // 2 % since it went up to 37: stops at x.9
    c.reading(37.0, now() + 3 * DAY, rose);
    near(last(&c.series()["points"]).1, 37.9);
    // the live numbers cannot be read: the last reading's tenths stay (37.4 then, 0.1 since)
    fs::remove_file(c.at("usage", "usage-live.json")).unwrap();
    c.log(
        "x",
        "s",
        &[(now() - 50 * MIN, 400.0), (now() - 5 * MIN, 100.0)],
    );
    c.write(
        "usage",
        "usage-anchor.json",
        json!({"at": iso(now() - 10 * MIN), "window": 5.0, "window_reset": iso(now()), "week": 37.0,
        "week_reset": iso(now() + 3 * DAY), "rose": {"at": iso(now() - HOUR), "to": 37}}),
    );
    near(last(&c.series()["points"]).1, 37.5);
}

#[test]
fn a_stale_reading_is_fetched_kept_and_a_fall_noted() {
    let c = Case::new("fetched");
    let reset = now() + 3 * DAY;
    let says = move |week: f64| {
        move || {
            Ok(
                json!({"five_hour": {"utilization": 1.0, "resets_at": iso(now())}, "seven_day": {"utilization": week, "resets_at": iso(reset)}}),
            )
        }
    };
    let anchor = |week: f64, ago: i64| json!({"at": iso(now() - ago), "window": 5.0, "window_reset": iso(now()), "week": week, "week_reset": iso(reset)});
    c.write("usage", "usage-anchor.json", anchor(36.0, 4 * MIN));
    near(last(&c.series_with(says(37.0))["points"]).1, 37.0); // no live file: Anthropic is asked
    let rose = json!({"at": iso(now() - 2 * MIN), "to": 37}); // up since the reading 4 min before: halfway
    assert_eq!(c.read("usage", "usage-live.json")["rose"], rose);
    assert_eq!(c.read("usage", "usage-anchor.json")["rose"], rose);
    assert_eq!(c.read("usage", "usage-live.json")["at"], json!(iso(now())));
    assert!(
        !c.at("state", "usage-refill.json").exists(),
        "37 after 36 is no fall"
    );
    fs::remove_file(c.at("usage", "usage-live.json")).unwrap();
    c.write("usage", "usage-anchor.json", anchor(80.0, 10 * MIN));
    near(last(&c.series_with(says(30.0))["points"]).1, 30.0); // down from 80, the same reset: a fall
    let kept = c.read("state", "usage-refill.json");
    assert_eq!(
        kept,
        json!({"week_reset": iso(reset), "falls": [{"at": iso(now()), "before": 80.0, "after": 30.0}]})
    );
    assert_eq!(c.read("usage", "usage-anchor.json")["week"], json!(30.0));
    let again = |was: f64, week: f64| {
        fs::remove_file(c.at("usage", "usage-live.json")).unwrap();
        c.write("usage", "usage-anchor.json", anchor(was, 10 * MIN));
        c.series_with(says(week));
        c.read("state", "usage-refill.json")["falls"].clone()
    };
    let two = again(60.0, 50.0);
    assert_eq!(
        two.as_array().unwrap().len(),
        2,
        "a second fall in the week is added"
    );
    assert_eq!(
        (&two[0]["before"], &two[1]["before"], &two[1]["after"]),
        (&json!(80.0), &json!(60.0), &json!(50.0))
    );
    assert_eq!(
        again(60.0, 50.0).as_array().unwrap().len(),
        2,
        "the same fall seen by another run at once is kept once"
    );
    assert_eq!(
        again(37.0, 36.0).as_array().unwrap().len(),
        2,
        "one point down is no fall"
    );
}

#[test]
fn the_reviews_count_to_pr_watch() {
    let c = Case::new("reviews");
    let reset = now() + 7 * DAY / 2;
    c.runner("b1", now() - 2 * DAY, "build");
    c.log("-Users-x-pr-watch", "b1", &[(now() - 2 * DAY, 20000.0)]);
    c.log(
        "-Users-x--pr-watch-jobs-review-repo-1",
        "r1",
        &[(now() - DAY, 10000.0)],
    ); // a review job
    c.log("-Users-x-other", "o1", &[(now() - DAY, 10000.0)]); // none of PR Watch's
    c.reading(40.0, reset, Value::Null);
    let got = c.series();
    let (builds, prwatch) = (last(&got["builds"]), last(&got["prwatch"]));
    assert_eq!(
        (builds.1, prwatch.1),
        (20.0, 10.0),
        "the review is PR Watch's, the other folder nobody's"
    );
}

#[test]
fn pr_watch_with_no_replies_is_0_never_minus_0() {
    let c = Case::new("nozero");
    let reset = now() + 7 * DAY / 2;
    c.runner("b1", now() - 2 * DAY, "build");
    c.log("-Users-x-pr-watch", "b1", &[(now() - 2 * DAY, 20000.0)]);
    c.reading(40.0, reset, Value::Null);
    let got = c.series();
    let p = last(&got["prwatch"]).1;
    assert_eq!((p, p.is_sign_negative()), (0.0, false));
    assert!(
        !got["prwatch"].to_string().contains("-0"),
        "{}",
        got["prwatch"]
    );
}

#[test]
fn a_week_past_100_draws_the_extra_line() {
    let c = Case::new("past100");
    let reset = now() + 7 * DAY / 2;
    let full = now() - 6 * HOUR;
    c.log(
        "x",
        "s",
        &[
            (now() - 2 * DAY, 100000.0),
            (full - HOUR, 100000.0),
            (now() - 2 * HOUR, 24000.0),
        ],
    ); // 200000 before, 24000 (12 %) after
    c.reading(100.0, reset, json!({"at": iso(full), "to": 100}));
    let got = c.series();
    near(last(&got["points"]).1, 100.0);
    let (end, top) = (last(&got["extra"]), last(&got["extra"]).1 * 1.10);
    assert!((end.1 - 112.0).abs() < 0.01, "extra ends at {}", end.1);
    assert!((top - 123.2).abs() < 0.02);
    near(end.0, 50.0);
    near(got["extra"][0][1].as_f64().unwrap(), 100.0);
    assert!(
        got.get("extra_cap").is_none(),
        "no readings of the account: the log's guess"
    );
    // after a fall the units before 100 % stand for more points: the 100 and the 20 given back
    c.write("state", "usage-refill.json", json!({"week_reset": iso(reset), "falls": [{"at": iso(now() - 3 * DAY), "before": 30.0, "after": 10.0}]}));
    let end = last(&c.series()["extra"]);
    assert!((end.1 - 114.4).abs() < 0.01, "extra ends at {}", end.1);
    fs::remove_file(c.at("state", "usage-refill.json")).unwrap();
    c.reading(100.0, reset, Value::Null); // no moment of 100 % known: no extra line
    assert!(c.series().get("extra").is_none());
}

#[test]
fn the_extra_line_follows_the_month_s_readings() {
    let c = Case::new("extra-month");
    let reset = now() + 7 * DAY / 2;
    let full = now() - 6 * HOUR;
    c.log("x", "s", &[(now() - 2 * DAY, 100000.0)]);
    c.reading(100.0, reset, json!({"at": iso(full), "to": 100}));
    let list: Vec<Value> = [(5, 10.0), (3, 20.0), (1, 2.0)]
        .iter()
        .map(|(h, used)| json!({"at": iso(now() - h * HOUR), "used": used, "limit": 50.0}))
        .collect();
    c.write("usage", "usage-extra.json", Value::Array(list)); // the month turned at the last
    let got = c.series();
    near(got["extra"][0][1].as_f64().unwrap(), 100.0);
    let top = got["extra"]
        .as_array()
        .unwrap()
        .iter()
        .map(|p| p[1].as_f64().unwrap())
        .fold(0.0, f64::max);
    near(top, 140.0);
    near(last(&got["extra"]).1, 104.0);
    near(got["extra_cap"].as_f64().unwrap(), 50.0);
}

#[test]
fn a_week_at_100_with_nothing_after_draws_no_extra_line() {
    let c = Case::new("flat100");
    let reset = now() + 7 * DAY / 2;
    let full = now() - 6 * HOUR;
    c.log("x", "s", &[(now() - 2 * DAY, 100000.0)]);
    c.reading(100.0, reset, json!({"at": iso(full), "to": 100}));
    assert!(c.series().get("extra").is_none());
}
