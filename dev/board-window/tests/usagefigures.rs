use crate::usagecase;
use prw_dev::whole::Whole;

use jiff::Timestamp;
use serde_json::{json, Value};
use std::fs;
use usagecase::{day_ms, iso, now, tz, week_with_builds, Case, DAY, HOUR};

fn ok(c: &Case, at: i64) -> Value {
    let got = c.figures(at);
    assert!(got.get("Ok").is_some(), "{got}");
    got["Ok"].clone()
}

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

fn week(c: &Case, calendar: f64, used: &[(f64, f64)]) -> i64 {
    let start = now() - Whole::of(7.0 * day_ms() * calendar / 100.0);
    let replies: Vec<(i64, f64)> = used
        .iter()
        .map(|(at, pct)| (start + Whole::of(7.0 * day_ms() * at / 100.0), pct * 1000.0))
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
    let build = [(30.0, 20.0), (33.0, 20.0), (36.0, 17.0)];
    c.write("state", "gate.json", &json!({"points": 10, "gap": 5}));
    let reset = week(&c, 50.0, &build);
    let got = ok(&c, now());
    let back = reset - 7 * DAY + Whole::of(7.0 * day_ms() * 0.52);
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
    c.gate(&[]);
    let kept: Value = c.read("state", "gate-held.json");
    assert_eq!(kept["week_reset"], json!(iso(reset)));
    assert!(
        kept["since"]
            .as_str()
            .is_some_and(|t| t.ends_with("+00:00")),
        "{kept}"
    );
    week(&c, 53.0, &build);
    c.gate(&[]);
    assert!(!held(&c).exists(), "under the resume line the file goes");
}

#[test]
fn the_resume_line_is_5_under_by_default() {
    let c = Case::new("figures-resume");
    let build = [(30.0, 20.0), (33.0, 20.0), (36.0, 17.0)];
    c.write("state", "gate.json", &json!({"points": 10}));
    week(&c, 51.5, &build);
    c.gate(&[]);
    assert!(held(&c).exists(), "over 56.5 %: it waits");
    week(&c, 52.5, &build);
    c.gate(&[]);
    assert!(!held(&c).exists(), "under 57.5 %");
    c.write(
        "state",
        "gate.json",
        &json!({"points": 10, "gap": 5, "resume": false}),
    );
    week(&c, 46.0, &build);
    c.gate(&[]);
    assert!(held(&c).exists(), "over 56 %");
    week(&c, 48.0, &build);
    c.gate(&[]);
    assert!(!held(&c).exists(), "under 58 %, though over 53 %");
}

#[test]
fn the_work_day_is_learned_once_a_day() {
    let c = Case::new("figures-workday");
    c.write("state", "gate.json", &json!({"mode": "workdays"}));
    let noon = |back: i64| now() - 2 * HOUR - back * DAY;
    let weekend = |back: i64| matches!(said(noon(back), "%a").as_str(), "Sat" | "Sun");
    let own: Vec<(i64, f64)> = (1..=28).map(|b| (noon(b), 10000.0)).collect();
    c.runner("r1", now() - 5 * DAY, "build");
    c.log(
        "-Users-x-pr-watch",
        "me",
        &[own, vec![(noon(29), 90000.0), (now(), 90000.0)]].concat(),
    );
    c.log("-Users-x-pr-watch", "r1", &[(noon(2), 90000.0)]);
    c.reading(50.0, now() + 7 * DAY / 2, Value::Null);
    c.gate(&[]);
    let file = c.read("usage", "usage-workday.json");
    assert_eq!(file["date"], json!(today()));
    near(&file["end"], 12.0);
    let workday = (1..=28).find(|b| !weekend(*b)).unwrap();
    c.log(
        "-Users-x-pr-watch",
        "late",
        &[(noon(workday) + 10 * HOUR, 90000.0)],
    );
    c.gate(&[]);
    near(&c.read("usage", "usage-workday.json")["end"], 12.0);
    let old = json!({"date": "2000-01-01", "end": 3.0});
    c.write("usage", "usage-workday.json", &old);
    c.gate(&[]);
    let moved = c.read("usage", "usage-workday.json")["end"]
        .as_f64()
        .unwrap();
    assert!(moved > 12.0, "the late row moves a new end: {moved}");
    c.log("-Users-x-pr-watch", "late", &[]);
    c.write("usage", "usage-workday.json", &old);
    c.gate(&[]);
    let again = c.read("usage", "usage-workday.json");
    assert_eq!(again["date"], json!(today()), "another day: again");
    near(&again["end"], 12.0);
    let before = json!({"date": today(), "day": 9.0, "weekend": 9.0, "end": 7.0});
    c.write("usage", "usage-workday.json", &before);
    c.gate(&[]);
    assert_eq!(c.read("usage", "usage-workday.json"), before);
    near(&ok(&c, now())["reserve"]["end"], 7.0);
    assert_eq!(
        file.as_object().unwrap().keys().collect::<Vec<_>>(),
        ["date", "end"],
        "only the end hour is kept"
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
    near(&cal["week_per_pct"], 3750.0);
    near(&cal["window_per_pct"], 5000.0);
    assert_eq!(
        (cal["week_reset"].clone(), cal["window_reset"].clone()),
        (json!(iso(reset)), json!(iso(now() + 2 * HOUR)))
    );
    let later = ok(&c, now() + 10 * 60_000);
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
    let later = c.figures_as(now() + 10 * 60_000, Some("ultra"), || Ok(Value::Null))["Ok"].clone();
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
    c.write("usage", "usage-calibration.json", &json!({"at": iso(now() - DAY), "week_reset": iso(now() + DAY), "window_reset": iso(now() - HOUR), "week_per_pct": 1.0, "window_per_pct": 1.0}));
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

#[test]
fn a_broken_extra_usage_file_is_kept_unchanged_on_a_live_fetch() {
    let reset = now() + 7 * DAY / 2;
    let mut answer: Value =
        serde_json::from_str(include_str!("../fixtures/usage-answer.json")).unwrap();
    answer["seven_day"] = json!({"utilization": 100.0, "resets_at": iso(reset)});
    answer["five_hour"] = Value::Null;
    answer["extra_usage"]["is_enabled"] = json!(true);
    answer["extra_usage"]["monthly_limit"] = json!(5000.0);
    let c = Case::new("figures-extra-broken");
    c.log("x", "s", &[(now() - DAY, 100000.0)]);
    let path = c.at("usage", "usage-extra.json");
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    let broken = [0xff, 0xfe];
    fs::write(&path, broken).unwrap();
    c.figures_as(now(), Some("ultra"), move || Ok(answer.clone()));
    assert_eq!(fs::read(&path).unwrap(), broken);
}

#[test]
fn builds_do_not_count_as_own_use() {
    let clone = "-Users-x-pr-watch";
    let reset = now() + 7 * DAY / 2;
    let c = Case::new("figures-reserve");
    week_with_builds(&c, reset, 60.0);
    c.write("state", "gate.json", &json!({"mode": "workdays"}));
    let got = ok(&c, now());
    near(&got["reserve"]["kept"], 36.0);
    assert_eq!(got["reserve"]["measured"], json!(true));
    c.log(
        clone,
        "b1",
        &[(now() - 2 * DAY, 20000.0), (now() - HOUR, 20000.0)],
    );
    c.reading(72.0, reset, Value::Null);
    let more = ok(&c, now());
    near(&more["reserve"]["kept"], 36.0);
    c.write("state", "gate.json", &json!({"mode": "calendar"}));
    assert!(ok(&c, now())["reserve"].is_null(), "only workdays has one");
}

#[test]
fn four_writers_of_one_usage_file_in_one_process_never_show_a_cut_file() {
    let c = Case::new("figures-writers");
    let path = c.at("usage", "usage-race.json");
    let values: Vec<Value> = (0..4)
        .map(|w| Value::Array((0..30_000).map(|k| json!(format!("w{w}-{k:05}"))).collect()))
        .collect();
    let texts: Vec<String> = values.iter().map(Value::to_string).collect();
    assert!(
        texts.iter().all(|t| t.len() > 300_000),
        "{}",
        texts[0].len()
    );
    let writers: Vec<_> = values
        .into_iter()
        .map(|value| {
            let (dir, path) = (c.dir.clone(), path.clone());
            std::thread::spawn(move || {
                let world = prw_dev::cmds::usage::World {
                    tools: dir.clone(),
                    claude: dir.join("home/.claude"),
                    tz: tz(),
                    fetch: Box::new(|| Ok(Value::Null)),
                    kind: Box::new(|| None),
                };
                for _ in 0..200 {
                    world.put(&path, &value);
                }
            })
        })
        .collect();
    let mut seen = 0;
    while writers.iter().any(|w| !w.is_finished()) {
        let Ok(bytes) = fs::read(&path) else {
            continue;
        };
        let text = String::from_utf8(bytes).unwrap();
        assert!(
            serde_json::from_str::<Value>(&text).is_ok(),
            "a read found a cut file of {} bytes",
            text.len()
        );
        assert!(
            texts.contains(&text),
            "a read found a mix of {} bytes",
            text.len()
        );
        seen += 1;
    }
    for w in writers {
        w.join().unwrap();
    }
    assert!(seen > 0, "no read found the file");
    let names: Vec<String> = fs::read_dir(c.dir.join("usage"))
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().to_string())
        .collect();
    assert!(names.contains(&"usage-race.json".to_string()), "{names:?}");
    assert!(
        !names.iter().any(|n| std::path::Path::new(n)
            .extension()
            .is_some_and(|e| e == "tmp")),
        "{names:?}"
    );
}
