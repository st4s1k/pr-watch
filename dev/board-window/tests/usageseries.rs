// `prw-dev run usage --series` (src/cmds/usage/): the week every 15 minutes, its builds' and PR Watch's courses, the live
// week's tenths and a stale reading fetched and kept. Ports of runner/ts/tests/usagegate.test.mjs and usagetenths.test.mjs.
// The temp world and the fixed clock are usagecase/mod.rs's.
mod usagecase;

use serde_json::{json, Value};
use std::fs;
use jiff::Timestamp;
use usagecase::{iso, now, tz, Case, DAY, HOUR, MIN};

/// x of a moment `hours` into the week, in % of it, to 2 decimals
fn x(hours: f64) -> f64 {
    (hours / 168.0 * 100.0 * 100.0).round() / 100.0
}

/// The y at this x of a course
fn at(course: &Value, x: f64) -> f64 {
    let point = course.as_array().unwrap().iter().find(|p| (p[0].as_f64().unwrap() - x).abs() < 1e-9);
    point.unwrap_or_else(|| panic!("no point at {x}")).get(1).unwrap().as_f64().unwrap()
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
    c.log("x", "s", &[(now() - 2 * DAY, 100000.0), (now() - 3 * HOUR / 2, 300000.0)]);
    let got = c.series();
    let points = &got["points"];
    near(points[1][0].as_f64().unwrap(), x(0.25));
    for (hours, y) in [(0.0, 0.0), (35.0, 0.0), (36.0, 10.0), (82.0, 10.0), (83.0, 40.0)] {
        near(at(points, x(hours)), y);
    }
    let end = last(points);
    near(end.0, 50.0);
    near(end.1, 40.0); // now: the week's 40 %
    near(got["from"].as_f64().unwrap(), 0.0);
    near(got["opens"].as_f64().unwrap(), x(156.0));
    let start = reset - 7 * DAY;
    let days: Vec<String> = (0..7).map(|d| Timestamp::from_millisecond(start + d * DAY).unwrap().to_zoned(tz()).strftime("%a").to_string()).collect();
    assert_eq!(got["days"], json!(days));
    assert_eq!((days[0].as_str(), days[6].as_str()), ("Sun", "Sat"));
    assert_eq!(got["start"].as_str().unwrap().parse::<Timestamp>().unwrap().as_millisecond(), start, "the Day view's hours count from it");
    c.write("state", "usage-refill.json", json!({"at": iso(now() - DAY), "week_reset": iso(reset)}));
    let got = c.series();
    near(got["from"].as_f64().unwrap(), x(60.0)); // after a refill: from it, the replies since
    let (first, end) = (&got["points"][0], last(&got["points"]));
    near(first[0].as_f64().unwrap(), x(60.0));
    near(first[1].as_f64().unwrap(), 0.0);
    near(end.1, 40.0);
}

#[test]
fn the_builds_own_use_is_the_runners_sessions_by_their_ids() {
    let c = Case::new("builds");
    let reset = now() + 7 * DAY / 2; // the week started 84 h ago: now at 50 %
    let (clone, tools, checkout) = ("-Users-x-pr-watch", "-Users-x-pr-watch-tools-wt-runner", "-Users-x-tickets--pr-watch-checkouts--a-1");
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
    assert_eq!(builds.as_array().unwrap().len(), points.as_array().unwrap().len(), "at the same x");
    assert_eq!(prwatch.as_array().unwrap().len(), points.as_array().unwrap().len());
    near(builds[0][0].as_f64().unwrap(), points[0][0].as_f64().unwrap());
    near(at(builds, x(35.0)), 0.0);
    near(at(builds, x(36.0)), 8.0); // the build, 2 days ago
    near(at(builds, x(60.0)), 16.0); // its subagent, the doctor, the tools build
    assert_eq!((last(builds), last(prwatch), last(points)), ((50.0, 16.0), (50.0, 8.0), (50.0, 40.0)));
    near(at(prwatch, x(35.0)), 0.0);
    near(at(prwatch, x(60.0)), 8.0); // flat after its one reply
}

#[test]
fn the_live_week_gets_its_tenths() {
    let c = Case::new("tenths");
    let reset = now() + (7.0 * DAY as f64 * (1.0 - 0.372)) as i64; // the calendar at 37.2 %
    let rose = json!({"at": iso(now() - HOUR), "to": 37});
    c.calibrate(1000.0);
    c.log("x", "s", &[(now() - 3 * HOUR, 5000.0), (now() - 30 * MIN, 400.0)]);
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
    c.log("x", "s", &[(now() - 50 * MIN, 400.0), (now() - 5 * MIN, 100.0)]);
    c.write("usage", "usage-anchor.json", json!({"at": iso(now() - 10 * MIN), "window": 5.0, "window_reset": iso(now()), "week": 37.0,
        "week_reset": iso(now() + 3 * DAY), "rose": {"at": iso(now() - HOUR), "to": 37}}));
    near(last(&c.series()["points"]).1, 37.5);
}

#[test]
fn a_stale_reading_is_fetched_kept_and_a_refill_noted() {
    let c = Case::new("fetched");
    let reset = now() + 3 * DAY;
    let says = move |week: f64| move || Ok(json!({"five_hour": {"utilization": 1.0, "resets_at": iso(now())}, "seven_day": {"utilization": week, "resets_at": iso(reset)}}));
    let anchor = |week: f64, ago: i64| json!({"at": iso(now() - ago), "window": 5.0, "window_reset": iso(now()), "week": week, "week_reset": iso(reset)});
    c.write("usage", "usage-anchor.json", anchor(36.0, 4 * MIN));
    near(last(&c.series_with(says(37.0))["points"]).1, 37.0); // no live file: Anthropic is asked
    let rose = json!({"at": iso(now() - 2 * MIN), "to": 37}); // up since the reading 4 min before: halfway
    assert_eq!(c.read("usage", "usage-live.json")["rose"], rose);
    assert_eq!(c.read("usage", "usage-anchor.json")["rose"], rose);
    assert_eq!(c.read("usage", "usage-live.json")["at"], json!(iso(now())));
    assert!(!c.at("state", "usage-refill.json").exists(), "37 after 36 is no refill");
    fs::remove_file(c.at("usage", "usage-live.json")).unwrap();
    c.write("usage", "usage-anchor.json", anchor(80.0, 10 * MIN));
    near(last(&c.series_with(says(30.0))["points"]).1, 30.0); // under half of 80: a refill
    let refill = c.read("state", "usage-refill.json");
    assert_eq!((&refill["at"], &refill["week_reset"]), (&json!(iso(now())), &json!(iso(reset))));
    assert_eq!(c.read("usage", "usage-anchor.json")["week"], json!(30.0));
}

#[test]
fn the_reviews_count_to_pr_watch() {
    let c = Case::new("reviews");
    let reset = now() + 7 * DAY / 2;
    c.runner("b1", now() - 2 * DAY, "build");
    c.log("-Users-x-pr-watch", "b1", &[(now() - 2 * DAY, 20000.0)]);
    c.log("-Users-x--pr-watch-jobs-review-repo-1", "r1", &[(now() - DAY, 10000.0)]); // a review job
    c.log("-Users-x-other", "o1", &[(now() - DAY, 10000.0)]); // none of PR Watch's
    c.reading(40.0, reset, Value::Null);
    let got = c.series();
    let (builds, prwatch) = (last(&got["builds"]), last(&got["prwatch"]));
    assert_eq!((builds.1, prwatch.1), (20.0, 10.0), "the review is PR Watch's, the other folder nobody's");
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
    assert!(!got["prwatch"].to_string().contains("-0"), "{}", got["prwatch"]);
}

#[test]
fn a_week_past_100_draws_the_extra_line() {
    let c = Case::new("past100");
    let reset = now() + 7 * DAY / 2;
    let full = now() - 6 * HOUR;
    c.log("x", "s", &[(now() - 2 * DAY, 100000.0), (full - HOUR, 100000.0), (now() - 2 * HOUR, 24000.0)]); // 200000 before, 24000 (12 %) after
    c.reading(100.0, reset, json!({"at": iso(full), "to": 100}));
    let got = c.series();
    near(last(&got["points"]).1, 100.0);
    let (end, top) = (last(&got["extra"]), last(&got["extra"]).1 * 1.10);
    assert!((end.1 - 112.0).abs() < 0.01, "extra ends at {}", end.1);
    assert!((top - 123.2).abs() < 0.02);
    near(end.0, 50.0);
    near(got["extra"][0][1].as_f64().unwrap(), 100.0);
    c.reading(100.0, reset, Value::Null); // no moment of 100 % known: no extra line
    assert!(c.series().get("extra").is_none());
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
