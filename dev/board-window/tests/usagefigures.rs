// `prw-dev run usage --figures` (src/cmds/usage/figures.rs, look.rs): the Usage card's numbers, made from the week's
// reading and the gate's look, and the files the gate leaves (state/gate-held.json, state/gate-pieces.json,
// usage/usage-workday.json, usage/usage-calibration.json). Each test takes its numbers from a node test it ports
// (runner/ts/tests/usagegate, usageauto and usageplan) and asserts the figures where node asserted the words.
mod usagecase;

use jiff::Timestamp;
use serde_json::{json, Value};
use std::fs;
use usagecase::{iso, now, tz, week_with_builds, Case, DAY, HOUR};

/// The "Ok" of the figures at `at`
fn ok(c: &Case, at: i64) -> Value {
    let got = c.figures(at);
    assert!(got.get("Ok").is_some(), "{got}");
    got["Ok"].clone()
}

/// A time as the figures say it: "Thu 14:20" (this Mac's, Berlin)
fn said(at: i64, pattern: &str) -> String {
    Timestamp::from_millisecond(at)
        .unwrap()
        .to_zoned(tz())
        .strftime(pattern)
        .to_string()
}

fn today() -> String {
    said(now(), "%Y-%m-%d")
}

fn near(got: &Value, want: f64) {
    assert!(
        (got.as_f64().unwrap_or(f64::NAN) - want).abs() < 1e-9,
        "{got} is not {want}"
    );
}

/// The week with its calendar now at `calendar` %, and its use over time: [calendar %, % of the week used] each, as replies
/// at those moments (1000 units a %), the live reading their sum; its reset
fn week(c: &Case, calendar: f64, used: &[(f64, f64)]) -> i64 {
    let start = now() - (7.0 * DAY as f64 * calendar / 100.0) as i64;
    let replies: Vec<(i64, f64)> = used
        .iter()
        .map(|(at, pct)| (start + (7.0 * DAY as f64 * at / 100.0) as i64, pct * 1000.0))
        .collect();
    c.log("x", "s", &replies);
    let reset = start + 7 * DAY;
    c.reading(used.iter().map(|u| u.1).sum(), reset, Value::Null);
    reset
}

fn held(c: &Case) -> std::path::PathBuf {
    c.at("state", "gate-held.json")
}

#[test]
fn over_the_pause_line_builds_wait_and_only_the_gate_writes_the_file() {
    let c = Case::new("figures-held");
    let build = [(30.0, 20.0), (33.0, 20.0), (36.0, 17.0)]; // a long build: 57 % by the calendar's 36 %
    c.write("state", "gate.json", json!({"points": 10, "gap": 5})); // pause 10 over the calendar, go on 5 over
    let reset = week(&c, 50.0, &build); // nobody asked since: the pause line at 60 %
    let got = ok(&c, now());
    let back = reset - 7 * DAY + (7.0 * DAY as f64 * 0.52) as i64; // where the resume line reaches 57 %
    assert_eq!(
        (
            got["week"].as_f64(),
            got["calendar"].as_f64(),
            got["pace"].as_str()
        ),
        (Some(57.0), Some(50.0), Some("7.0 % ahead"))
    );
    assert_eq!(got["back"], json!(said(back, "%a %H:%M")));
    assert_eq!(
        (got["opens"].clone(), got["free"].clone()),
        (json!(said(reset - 12 * HOUR, "%a %H:%M")), json!(false))
    );
    assert!(!held(&c).exists(), "the figures run leaves no file");
    c.gate(&[]); // the gate's own answer writes it, by the keys the board reads
    let kept: Value = c.read("state", "gate-held.json");
    assert_eq!(kept["week_reset"], json!(iso(reset)));
    assert!(
        kept["since"]
            .as_str()
            .is_some_and(|t| t.ends_with("+00:00")),
        "{kept}"
    );
    week(&c, 53.0, &build); // later: the resume line at 58 %
    c.gate(&[]);
    assert!(!held(&c).exists(), "under the resume line the file goes");
}

#[test]
fn the_resume_line_is_5_under_by_default() {
    let c = Case::new("figures-resume");
    let build = [(30.0, 20.0), (33.0, 20.0), (36.0, 17.0)];
    c.write("state", "gate.json", json!({"points": 10})); // no gap given: 5
    week(&c, 51.5, &build);
    c.gate(&[]);
    assert!(held(&c).exists(), "over 56.5 %: it waits");
    week(&c, 52.5, &build);
    c.gate(&[]);
    assert!(!held(&c).exists(), "under 57.5 %");
    c.write(
        "state",
        "gate.json",
        json!({"points": 10, "gap": 5, "resume": false}),
    ); // the switch off: the pause line now
    week(&c, 46.0, &build);
    c.gate(&[]);
    assert!(held(&c).exists(), "over 56 %");
    week(&c, 48.0, &build);
    c.gate(&[]);
    assert!(!held(&c).exists(), "under 58 %, though over 53 %");
}

#[test]
fn budget_and_rate_figures_are_the_builds_own() {
    let c = Case::new("figures-builds");
    let reset = now() + 7 * DAY / 2; // the calendar at 50 %
    let start = reset - 7 * DAY;
    week_with_builds(&c, reset, 60.0); // 10 % ahead: the builds 24 %, PR Watch 12 %
    c.write(
        "state",
        "gate.json",
        json!({"mode": "budget", "budget": 40}),
    );
    let got = ok(&c, now());
    near(&got["builds"], 24.0);
    assert_eq!(
        (
            got["from"].clone(),
            got["allowed"].clone(),
            got["day"].clone()
        ),
        (Value::Null, Value::Null, Value::Null)
    );
    assert_eq!(
        got["back"],
        json!(said(start + (7.0 * DAY as f64 * 0.6) as i64, "%a %H:%M"))
    ); // their line reaches 24 % at 60 %
    c.gate(&[]);
    assert!(held(&c).exists(), "told to the devboard");
    c.write(
        "state",
        "gate.json",
        json!({"mode": "budget", "budget": 50}),
    ); // their line at 25 %: under it
    let got = ok(&c, now());
    near(&got["builds"], 24.0);
    assert_eq!(got["back"], json!(""));
    c.gate(&[]);
    assert!(!held(&c).exists());
    // the rate: one line for the week, 0 % at its start and 5 % a day, 3.5 days on: 17.5 %; the builds are at 37.5 % now
    let c = Case::new("figures-rate");
    let reset = now() + 7 * DAY / 2;
    c.runner("b1", now() - 3 * DAY, "build");
    c.log(
        "-Users-x-pr-watch",
        "b1",
        &[(now() - 2 * DAY, 10000.0), (now() - 3 * HOUR, 20000.0)],
    );
    c.log("-Users-x-pr-watch", "me", &[(now() - 3 * DAY / 2, 10000.0)]);
    c.reading(50.0, reset, Value::Null);
    c.write("state", "gate.json", json!({"mode": "rate", "rate": 5})); // the line: 17.5 %
    let got = ok(&c, now());
    near(&got["builds"], 37.5);
    assert_eq!(got["from"], Value::Null);
    near(&got["allowed"], 17.5);
    c.gate(&[]);
    assert!(held(&c).exists());
    c.write(
        "state",
        "gate.json",
        json!({"mode": "rate", "rate": 5, "rate_start": 25}),
    ); // 25 % at the start: 42.5 %, they are under it
    near(&ok(&c, now())["allowed"], 42.5);
    c.gate(&[]);
    assert!(!held(&c).exists());
    c.write("state", "gate.json", json!({"mode": "rate", "rate": 60})); // 30 % a day: they are under it
    c.gate(&[]);
    assert!(!held(&c).exists());
    for mode in ["whole", "workdays", "share"] {
        c.write("state", "gate.json", json!({"mode": mode}));
        let got = ok(&c, now());
        assert_eq!(
            (
                got["builds"].clone(),
                got["calendar"].as_f64(),
                got["pace"].as_str()
            ),
            (Value::Null, Some(50.0), Some("on pace")),
            "{mode}"
        );
    }
}

/// The day's start in the auto tests (the reset 3.5 days off, at 14:00 now): 12 h ago
fn day_start() -> i64 {
    now() - 12 * HOUR
}

/// Auto (daily) with the learned day 1.0, the reading `used` %, the reset 3.5 days off
fn auto_week(c: &Case, reset: i64, used: f64) {
    c.runner("b1", now() - 3 * DAY, "build");
    c.log("-Users-x-pr-watch", "b1", &[(now() - 2 * DAY, 20000.0)]);
    c.log("-Users-x-pr-watch", "me", &[(now() - 3 * DAY / 2, 30000.0)]);
    c.write(
        "usage",
        "usage-workday.json",
        json!({"date": today(), "day": 1.0, "weekend": 0.0}),
    );
    c.reading(used, reset, Value::Null);
    c.write("state", "gate.json", json!({"mode": "auto-daily"}));
}

#[test]
fn auto_has_no_pause_words() {
    let c = Case::new("figures-auto");
    auto_week(&c, now() + 7 * DAY / 2, 50.0);
    ok(&c, day_start()); // the first look starts the day's line: what ran before it ran free
    let got = ok(&c, now());
    assert_eq!(
        (got["opens"].clone(), got["free"].clone()),
        (json!(""), json!(false))
    );
    near(&got["day"], 1.0);
    near(&got["day_rate"], 13.4); // 47 % left (100 - 50 - 3 work days), over the 3.5 days from now to the reset: the pace is set from now
    near(&got["from"], 20.0);
    near(&got["builds"], 0.0);
    near(&got["allowed"], 5.9); // half a day of it, the day having started 12 h ago
}

#[test]
fn auto_daily_keeps_its_pieces_and_writes_them_only_when_new() {
    let c = Case::new("figures-pieces");
    let reset = now() + 7 * DAY / 2;
    c.runner("b1", now() - 3 * DAY, "build");
    c.write(
        "usage",
        "usage-workday.json",
        json!({"date": today(), "day": 1.0, "weekend": 0.0}),
    );
    c.reading(50.0, reset, Value::Null);
    c.write("state", "gate.json", json!({"mode": "auto-daily"}));
    ok(&c, day_start()); // the first look, at the day's start: a piece from there
    let kept = c.read("state", "gate-pieces.json");
    assert_eq!(
        (kept["week_reset"].clone(), kept.get("start")),
        (json!(iso(reset)), None),
        "the week has one start: none is written"
    );
    let one = kept["pieces"].as_array().unwrap();
    assert_eq!(one.len(), 1);
    for key in ["at", "y0", "per_sec", "day"] {
        assert!(one[0].get(key).is_some(), "{key}");
    }
    assert!(
        one[0]["at"].as_str().unwrap().ends_with("+02:00"),
        "a day piece is written in this Mac's zone, Berlin in July"
    );
    ok(&c, now()); // the line is not over, the last piece 12 h old: a pace piece
    let two = c.read("state", "gate-pieces.json")["pieces"].clone();
    assert_eq!(two.as_array().unwrap().len(), 2, "a pace piece from now on");
    assert_eq!(two[0], kept["pieces"][0], "the first one as it was");
    let old = fs::metadata(c.at("state", "gate-pieces.json"))
        .unwrap()
        .modified()
        .unwrap();
    ok(&c, now());
    assert_eq!(
        fs::metadata(c.at("state", "gate-pieces.json"))
            .unwrap()
            .modified()
            .unwrap(),
        old,
        "the same pieces: not written again"
    );
    // a fall leaves the pieces
    c.write("state", "gate-pieces.json", json!({"week_reset": iso(reset), "pieces": [{"at": iso(now() - 3 * HOUR), "y0": 18.0, "per_sec": 0.0001, "day": 2.0}]}));
    c.write("state", "usage-refill.json", json!({"week_reset": iso(reset), "falls": [{"at": iso(now() - HOUR), "before": 60.0, "after": 50.0}]}));
    ok(&c, now());
    let kept = c.read("state", "gate-pieces.json");
    assert!(
        kept["pieces"]
            .as_array()
            .unwrap()
            .iter()
            .any(|p| p["y0"] == json!(18.0)),
        "the piece stays after a fall"
    );
}

#[test]
fn the_work_day_is_learned_once_a_day() {
    let c = Case::new("figures-workday");
    c.write(
        "usage",
        "usage-calibration.json",
        json!({"week_per_pct": 10000.0}),
    ); // 10000 units: 1 %
    c.write("state", "gate.json", json!({"mode": "auto-daily"}));
    let noon = |back: i64| now() - 2 * HOUR - back * DAY; // 12:00 Berlin, `back` days before today
    let weekend = |back: i64| matches!(said(noon(back), "%a").as_str(), "Sat" | "Sun");
    let own: Vec<(i64, f64)> = (1..=28)
        .map(|b| (noon(b), if weekend(b) { 50000.0 } else { 10000.0 }))
        .collect();
    c.runner("r1", now() - 5 * DAY, "build");
    c.log(
        "-Users-x-pr-watch",
        "me",
        &[own.clone(), vec![(noon(29), 90000.0), (now(), 90000.0)]].concat(),
    ); // too old, and today
    c.log("-Users-x-pr-watch", "r1", &[(noon(2), 90000.0)]); // a runner's: left out
    c.reading(50.0, now() + 7 * DAY / 2, Value::Null);
    ok(&c, now());
    let file = c.read("usage", "usage-workday.json");
    assert_eq!(file["date"], json!(today()));
    near(&file["day"], 1.0); // 20 work days, 1 % each
    near(&file["weekend"], 5.0); // 8 weekend days, 5 % each
    near(&file["end"], 12.0); // one reply a day, at noon
    c.log("-Users-x-pr-watch", "me", &[(noon(3), 99999.0)]);
    ok(&c, now());
    near(&c.read("usage", "usage-workday.json")["day"], 1.0); // the same day: the file
    c.write(
        "usage",
        "usage-workday.json",
        json!({"date": "2000-01-01", "day": 9.0, "weekend": 9.0}),
    );
    ok(&c, now());
    assert!(
        c.read("usage", "usage-workday.json")["day"]
            .as_f64()
            .unwrap()
            < 9.0,
        "another day: again"
    );
}

#[test]
fn a_plan_with_no_5_hour_window_has_none() {
    for five in [json!({}), json!({"five_hour": null})] {
        let c = Case::new("figures-plan");
        let reset = now() + 2 * DAY;
        let mut answer = five.clone();
        answer["seven_day"] = json!({"utilization": 99.0, "resets_at": iso(reset)});
        let got = c.figures_with(now(), move || Ok(answer.clone()))["Ok"].clone();
        assert_eq!(
            (
                got["week"].as_f64(),
                got["window"].clone(),
                got["window_resets"].clone()
            ),
            (Some(99.0), Value::Null, json!("")),
            "{five}"
        );
    }
}

#[test]
fn a_live_reading_calibrates_and_no_calibration_is_an_err() {
    let c = Case::new("figures-calibrate");
    let got = c.figures(now());
    assert!(
        got["Err"]
            .as_str()
            .is_some_and(|e| e.starts_with("no calibration: prw-dev run usage --calibrate")),
        "{got}"
    );
    c.log(
        "x",
        "s",
        &[(now() - DAY, 100000.0), (now() - HOUR, 50000.0)],
    );
    let reset = now() + 7 * DAY / 2;
    let answer = json!({"five_hour": {"utilization": 10.0, "resets_at": iso(now() + 2 * HOUR)}, "seven_day": {"utilization": 40.0, "resets_at": iso(reset)}});
    let got = c.figures_with(now(), move || Ok(answer.clone()))["Ok"].clone();
    assert_eq!(
        (got["window"].as_f64(), got["estimated"].clone()),
        (Some(10.0), json!(false))
    );
    let cal = c.read("usage", "usage-calibration.json");
    near(&cal["week_per_pct"], 3750.0); // 150000 units over 40 %
    near(&cal["window_per_pct"], 5000.0); // 50000 units in the window, over 10 %
    assert_eq!(
        (cal["week_reset"].clone(), cal["window_reset"].clone()),
        (json!(iso(reset)), json!(iso(now() + 2 * HOUR)))
    );
    let later = ok(&c, now() + 10 * 60_000); // the live reading has gone stale and the fetch has no login: the last reading
    assert_eq!(
        (later["estimated"].clone(), later["week"].as_f64()),
        (json!(true), Some(40.0))
    );
}

#[test]
fn the_plan_s_name_and_its_limits_come_from_the_login_and_the_answer() {
    let reset = now() + 7 * DAY / 2;
    let week = json!({"utilization": 40.0, "resets_at": iso(reset)});
    let ultra = json!({"seven_day": week});
    let max = json!({"five_hour": {"utilization": 10.0, "resets_at": iso(now() + 2 * HOUR)}, "seven_day": week});
    let c = Case::new("figures-plan-ultra");
    c.log("x", "s", &[(now() - DAY, 100000.0)]);
    let got = c.figures_as(now(), Some("ultra"), move || Ok(ultra.clone()))["Ok"].clone();
    assert_eq!(
        (
            got["plan"].clone(),
            got["no_window"].clone(),
            got["window"].clone()
        ),
        (json!("Ultra"), json!(true), Value::Null)
    );
    let later = c.figures_as(now() + 10 * 60_000, Some("ultra"), || Ok(Value::Null))["Ok"].clone(); // an estimate from the anchor
    assert_eq!(
        (
            later["plan"].clone(),
            later["no_window"].clone(),
            later["estimated"].clone()
        ),
        (json!("Ultra"), json!(true), json!(true))
    );
    let c = Case::new("figures-plan-max");
    c.log(
        "x",
        "s",
        &[(now() - DAY, 100000.0), (now() - HOUR, 50000.0)],
    );
    let got = c.figures_as(now(), Some("max"), move || Ok(max.clone()))["Ok"].clone();
    assert_eq!(
        (got["plan"].clone(), got["no_window"].clone()),
        (json!("Max"), json!(false))
    );
}

#[test]
fn a_live_reading_with_no_5_hour_window_still_calibrates_the_week() {
    let c = Case::new("figures-calibrate-ultra");
    c.log(
        "x",
        "s",
        &[(now() - DAY, 100000.0), (now() - HOUR, 50000.0)],
    );
    c.write("usage", "usage-calibration.json", json!({"at": iso(now() - DAY), "week_reset": iso(now() + DAY), "window_reset": iso(now() - HOUR), "week_per_pct": 1.0, "window_per_pct": 1.0}));
    let answer = json!({"seven_day": {"utilization": 40.0, "resets_at": iso(now() + 7 * DAY / 2)}});
    c.figures_as(now(), Some("ultra"), move || Ok(answer.clone()));
    let cal = c.read("usage", "usage-calibration.json");
    near(&cal["week_per_pct"], 3750.0);
    assert!(
        cal.get("window_per_pct").is_none() && cal.get("window_reset").is_none(),
        "{cal}"
    );
}

#[test]
fn the_extra_usage_comes_from_the_answer() {
    let reset = now() + 7 * DAY / 2;
    let mut answer: Value =
        serde_json::from_str(include_str!("../fixtures/usage-answer.json")).unwrap();
    answer["seven_day"] = json!({"utilization": 100.0, "resets_at": iso(reset)});
    answer["five_hour"] = Value::Null;
    answer["extra_usage"]["is_enabled"] = json!(true);
    answer["extra_usage"]["monthly_limit"] = json!(5000.0);
    let c = Case::new("figures-extra");
    c.log("x", "s", &[(now() - DAY, 100000.0)]);
    let with = answer.clone();
    let got = c.figures_as(now(), Some("ultra"), move || Ok(with.clone()))["Ok"].clone();
    assert_eq!(
        (got["extra_used"].clone(), got["extra_limit"].clone()),
        (json!(101.77), json!(50.0))
    );
    answer.as_object_mut().unwrap().remove("extra_usage");
    let c = Case::new("figures-extra-none");
    c.log("x", "s", &[(now() - DAY, 100000.0)]);
    let got = c.figures_as(now(), Some("ultra"), move || Ok(answer.clone()))["Ok"].clone();
    assert_eq!(
        (got["extra_used"].clone(), got["extra_limit"].clone()),
        (Value::Null, Value::Null)
    );
}

#[test]
fn a_live_fetch_keeps_one_extra_usage_reading() {
    let reset = now() + 7 * DAY / 2;
    let mut answer: Value =
        serde_json::from_str(include_str!("../fixtures/usage-answer.json")).unwrap();
    answer["seven_day"] = json!({"utilization": 100.0, "resets_at": iso(reset)});
    answer["five_hour"] = Value::Null;
    answer["extra_usage"]["is_enabled"] = json!(true);
    answer["extra_usage"]["monthly_limit"] = json!(5000.0);
    let c = Case::new("figures-extra-kept");
    c.log("x", "s", &[(now() - DAY, 100000.0)]);
    c.figures_as(now(), Some("ultra"), move || Ok(answer.clone()));
    let kept: Value =
        serde_json::from_str(&fs::read_to_string(c.at("usage", "usage-extra.json")).unwrap())
            .unwrap();
    assert_eq!(kept.as_array().map(Vec::len), Some(1), "{kept}");
    assert_eq!(
        (kept[0]["used"].clone(), kept[0]["limit"].clone()),
        (json!(101.77), json!(50.0))
    );
}
