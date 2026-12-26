use crate::usagecase;
use prw_dev::whole::Whole;

use jiff::Timestamp;
use serde_json::{json, Value};
use std::fs;
use usagecase::{day_ms, iso, now, tz, Case, DAY, HOUR};

fn said(at: i64, pattern: &str) -> String {
    Timestamp::from_millisecond(at)
        .unwrap()
        .to_zoned(tz())
        .strftime(pattern)
        .to_string()
}

fn room(at: i64) -> String {
    said(
        at,
        if said(at, "%Y-%m-%d") == said(now(), "%Y-%m-%d") {
            "%H:%M"
        } else {
            "%a %H:%M"
        },
    )
}

fn held(c: &Case) -> std::path::PathBuf {
    c.at("state", "gate-held.json")
}

fn has(said: &str, part: &str) {
    assert!(said.contains(part), "{said}");
}

#[test]
fn calendar_waits_over_the_line_and_says_when() {
    let c = Case::new("gate-calendar");
    let reset = now() + 7 * DAY / 2;
    c.write("state", "gate.json", &json!({"points": 0}));
    c.reading(49.0, reset, Value::Null);
    assert_eq!(c.gate(&[]), (0, String::new()));
    c.reading(55.0, reset, Value::Null);
    let (code, words) = c.gate(&[]);
    assert_eq!(code, 2);
    let back = reset - 7 * DAY + Whole::of(7.0 * day_ms() * 0.55);
    has(&words, "Build waits for room: 55.0 % of the week is used, the calendar is at 50.0 % (5.0 % ahead).");
    has(
        &words,
        &format!(
            "Room about {}, no pause from {}.",
            room(back),
            said(reset - 12 * HOUR, "%a %H:%M")
        ),
    );
    has(
        &words,
        "Small fixes can go on; the maintainer lifts it for today with: date +%Y-%m-%d > ",
    );
    assert!(held(&c).exists(), "told to the devboard");
}

#[test]
fn a_fall_never_moves_the_calendar_so_builds_go_on_under_it() {
    let c = Case::new("gate-fall");
    let reset = now() + 7 * DAY / 2;
    c.write("state", "gate.json", &json!({"points": 0}));
    c.log("x", "s", &[(now() - 2 * DAY, 100000.0)]);
    c.write("state", "usage-refill.json", &json!({"at": iso(now() - HOUR), "week_reset": iso(reset), "falls": [{"at": iso(now() - HOUR), "before": 80.0, "after": 32.0}]}));
    c.reading(32.0, reset, Value::Null);
    assert_eq!(
        c.gate(&[]),
        (0, String::new()),
        "32 % is under the calendar's 50 %"
    );
    assert!(!held(&c).exists(), "the wait at 80 % ended with the fall");
    c.reading(55.0, reset, Value::Null);
    let (code, words) = c.gate(&[]);
    assert_eq!(code, 2);
    has(&words, "the calendar is at 50.0 % (5.0 % ahead)");
}

#[test]
fn the_fit_check_counts_the_builds_running() {
    let c = Case::new("gate-fit");
    let (reset, start) = (now() + 7 * DAY / 2, now() - 7 * DAY / 2);
    c.write("state", "gate.json", &json!({"points": 0, "resume": false}));
    c.reading(49.7, reset, Value::Null);
    assert_eq!(
        c.gate(&["--cost", "0.2", "--running", "0"]),
        (0, String::new())
    );
    let (code, words) = c.gate(&["--cost", "0.2", "--running", "0.2"]);
    assert_eq!(code, 2);
    has(&words, "Build waits for room: 49.7 % of the week is used, the calendar is at 50.0 % (0.3 % to spare).");
    has(
        &words,
        "The builds running still need about 0.2 % and this one about 0.2 %.",
    );
    has(
        &words,
        &format!(
            "Room about {}, no pause from",
            room(start + Whole::of(7.0 * day_ms() * 50.1 / 100.0))
        ),
    );
    let (code, words) = c.gate(&["--cost", "0.2", "--running", "0.4"]);
    assert_eq!(code, 2);
    has(
        &words,
        &format!(
            "Room about {}, no pause from",
            room(start + Whole::of(7.0 * day_ms() * 0.503))
        ),
    );
    assert_eq!(
        c.gate(&["--cost", "x", "--running", "-3"]),
        (0, String::new()),
        "no number or under 0 counts as 0"
    );
}

#[test]
fn the_last_12_hours_never_wait() {
    let c = Case::new("gate-free");
    c.write("state", "gate.json", &json!({"points": 0}));
    c.reading(99.0, now() + 6 * HOUR, Value::Null);
    assert_eq!(c.gate(&[]), (0, String::new()));
    assert_eq!(
        c.gate(&["--cost", "5", "--running", "5"]),
        (0, String::new())
    );
}

#[test]
fn todays_override_lifts_the_calendar() {
    let c = Case::new("gate-override");
    c.write("state", "gate.json", &json!({"points": 0}));
    c.reading(55.0, now() + 7 * DAY / 2, Value::Null);
    assert_eq!(c.gate(&[]).0, 2);
    fs::write(
        c.at("state", "gate-override"),
        format!("{}\n", said(now(), "%Y-%m-%d")),
    )
    .unwrap();
    assert_eq!(c.gate(&[]), (0, String::new()));
    fs::write(c.at("state", "gate-override"), "2026-07-14\n").unwrap();
    assert_eq!(c.gate(&[]).0, 2);
}

#[test]
fn points_count_only_without_gate_json() {
    let c = Case::new("gate-points");
    c.reading(55.0, now() + 7 * DAY / 2, Value::Null);
    assert_eq!(c.gate(&["0"]).0, 2);
    assert_eq!(c.gate(&["10"]), (0, String::new()));
    c.write("state", "gate.json", &json!({}));
    assert_eq!(c.gate(&["10"]), (0, String::new()));
    c.write("state", "gate.json", &json!({"points": 0}));
    assert_eq!(c.gate(&["10"]).0, 2);
}

#[test]
fn no_week_known_is_no_wait() {
    let c = Case::new("gate-noweek");
    c.write("state", "gate.json", &json!({"points": 0}));
    assert_eq!(c.gate(&[]), (0, String::new()));
}

#[test]
fn workdays_wait_over_100_less_the_measured_reserve() {
    let c = Case::new("gate-workdays");
    let reset = now() + 7 * DAY / 2;
    c.write(
        "state",
        "gate.json",
        &json!({"mode": "workdays", "keep_day": 8}),
    );
    c.reading(50.5, reset, Value::Null);
    let (code, words) = c.gate(&["--cost", "1"]);
    assert_eq!(code, 2);
    has(
        &words,
        "50.5 % of the week is used; own sessions 14.4 % a day, 3.5 days left, 50.5 % kept.",
    );
    c.reading(49.0, reset, Value::Null);
    assert_eq!(c.gate(&["--cost", "1"]), (0, String::new()));
}

#[test]
fn workdays_with_no_own_use_keep_the_monday_step() {
    let c = Case::new("gate-workdays-quiet");
    let reset = now() + 7 * DAY / 2;
    c.write(
        "state",
        "gate.json",
        &json!({"mode": "workdays", "keep_day": 8}),
    );
    c.reading(0.0, reset, Value::Null);
    assert_eq!(c.gate(&["--cost", "70"]), (0, String::new()));
    let (code, words) = c.gate(&["--cost", "80"]);
    assert_eq!(code, 2);
    has(
        &words,
        "0 % of the week is used; no own use yet this week, 8 % a work day kept.",
    );
}

#[test]
fn a_wait_writes_the_file_with_its_times() {
    let c = Case::new("gate-file-times");
    let reset = now() + 7 * DAY / 2;
    c.write("state", "gate.json", &json!({"points": 0}));
    c.reading(50.1, reset, Value::Null);
    assert_eq!(c.gate(&[]).0, 2);
    let kept: Value = c.read("state", "gate-held.json");
    let goes_on = kept["goes_on"]
        .as_str()
        .unwrap()
        .parse::<Timestamp>()
        .unwrap()
        .as_second();
    assert!((goes_on - now() / 1000 - 600).abs() < 120, "{kept}");
    assert_eq!(
        kept["next_look"],
        json!(iso((goes_on / 60 * 60 + 60) * 1000)),
        "a minute after the room's minute: {kept}"
    );
    assert_eq!(
        (kept["week_reset"].clone(), kept["since"].clone()),
        (json!(iso(reset)), json!(iso(now())))
    );
    c.reading(49.0, reset, Value::Null);
    assert_eq!(c.gate(&[]).0, 0);
    assert!(!held(&c).exists());
}

#[test]
fn workdays_wait_writes_the_file_too() {
    let c = Case::new("gate-file-workdays");
    let reset = now() + 7 * DAY / 2;
    c.write(
        "state",
        "gate.json",
        &json!({"mode": "workdays", "keep_day": 8}),
    );
    c.reading(100.0 - 24.0 + 1.0, reset, Value::Null);
    assert_eq!(c.gate(&[]).0, 2);
    let kept: Value = c.read("state", "gate-held.json");
    assert_eq!(
        (kept["goes_on"].clone(), kept["next_look"].clone()),
        (json!(""), json!(iso(now() + 30 * 60 * 1000))),
        "{kept}"
    );
    c.reading(10.0, reset, Value::Null);
    assert_eq!(c.gate(&[]).0, 0);
    assert!(!held(&c).exists());
}

#[test]
fn whole_never_waits_and_drops_the_held_file() {
    let c = Case::new("gate-whole");
    let reset = now() + 7 * DAY / 2;
    c.write("state", "gate.json", &json!({"mode": "whole", "points": 0}));
    c.reading(99.0, reset, Value::Null);
    c.write(
        "state",
        "gate-held.json",
        &json!({"since": iso(now()), "week_reset": iso(reset)}),
    );
    assert_eq!(
        c.gate(&["--cost", "5", "--running", "5"]),
        (0, String::new())
    );
    assert!(!held(&c).exists());
}

#[test]
fn session_sums_each_session_with_its_agents() {
    let c = Case::new("gate-session");
    let at = now() - DAY;
    c.log("clone-a", "aaa", &[(at, 5_000_000.0)]);
    c.log("clone-a", "aaa/subagents/agent-1", &[(at, 2_000_000.0)]);
    c.log("clone-b", "bbb", &[(at, 1_000_000.0)]);
    assert_eq!(
        c.said(&["--session", "aaa"]),
        (0, "7.00 M units (2 replies)".into())
    );
    assert_eq!(
        c.said(&["--session", "bbb"]),
        (0, "1.00 M units (1 replies)".into())
    );
    assert_eq!(
        c.said(&["--session", "aaa", "bbb"]),
        (0, "8.00 M units (3 replies)".into())
    );
    assert_eq!(
        c.said(&["--session", "nope"]),
        (0, "0.00 M units (0 replies)".into())
    );
    assert_eq!(
        c.said(&["--session", "../clone-a/aaa"]),
        (0, "0.00 M units (0 replies)".into())
    );
}

#[test]
fn since_sums_every_session() {
    let c = Case::new("gate-since");
    c.log(
        "clone-a",
        "aaa",
        &[(now() - 2 * DAY, 1_000_000.0), (now() - HOUR, 2_000_000.0)],
    );
    c.log("clone-b", "bbb", &[(now() - 2 * HOUR, 3_000_000.0)]);
    let since = iso(now() - 3 * HOUR);
    assert_eq!(
        c.said(&["--since", &since]),
        (0, format!("5.00 M units since {since} (2 replies)"))
    );
    assert!(c.said(&["--since"]).1.starts_with("usage:"));
    assert!(c.said(&["--since", "no time"]).1.starts_with("usage:"));
}

#[test]
fn calibrate_writes_units_per_percent() {
    let c = Case::new("gate-calibrate");
    let (week_reset, window_reset) = (now() + 7 * DAY / 2, now() + 2 * HOUR);
    c.log(
        "x",
        "s",
        &[
            (now() - 2 * DAY, 40_000_000.0),
            (now() - HOUR / 2, 10_000_000.0),
        ],
    );
    let (code, words) = c.said(&[
        "--calibrate",
        "40",
        "10",
        &iso(week_reset),
        &iso(window_reset),
    ]);
    assert_eq!(
        (code, words.as_str()),
        (
            0,
            "calibrated: 1 % of the week = 1.25 M units, 1 % of a 5 h window = 1.00 M units"
        )
    );
    let file = c.read("usage", "usage-calibration.json");
    assert_eq!(file["week_per_pct"], json!(1_250_000.0));
    assert_eq!(file["window_per_pct"], json!(1_000_000.0));
    assert_eq!(
        (
            file["at"].clone(),
            file["week_reset"].clone(),
            file["window_reset"].clone()
        ),
        (
            json!(iso(now())),
            json!(iso(week_reset)),
            json!(iso(window_reset))
        )
    );
    assert!(c
        .said(&[
            "--calibrate",
            "0",
            "10",
            &iso(week_reset),
            &iso(window_reset)
        ])
        .1
        .contains("0 %"));
    assert!(c.said(&["--calibrate", "40", "10"]).1.starts_with("usage:"));
    assert!(c
        .said(&["--calibrate", "40", "10", "x", "y"])
        .1
        .starts_with("usage:"));
}

#[test]
fn a_form_it_does_not_know_is_a_usage_line() {
    let c = Case::new("gate-unknown");
    assert!(c
        .said(&["--nope"])
        .1
        .starts_with("usage: prw-dev run usage"));
}

fn follow_case(name: &str, follow: bool) -> (Case, i64) {
    let c = Case::new(name);
    let reset = now() + 7 * DAY / 2;
    c.write(
        "state",
        "gate.json",
        &json!({"points": 20, "follow_line": follow}),
    );
    (c, reset)
}

#[test]
fn following_the_line_stops_where_the_points_rule_lets_it_go() {
    let (c, reset) = follow_case("gate-follow-on", true);
    c.reading(5.0, reset, Value::Null);
    assert_eq!(c.gate(&[]), (0, String::new()), "under the line");
    c.reading(30.0, reset, Value::Null);
    let (code, words) = c.gate(&[]);
    assert_eq!(code, 2);
    has(&words, "Build waits for room: 30.0 % of the week is used");
    let (c, reset) = follow_case("gate-follow-off", false);
    c.reading(30.0, reset, Value::Null);
    assert_eq!(c.gate(&[]), (0, String::new()), "points allow 70 %");
}

#[test]
fn only_calendar_reads_follow_line_and_the_last_12_hours_never_wait() {
    for mode in ["whole", "workdays"] {
        let answers: Vec<(i32, String)> = [true, false]
            .into_iter()
            .map(|follow| {
                let c = Case::new(&format!("gate-follow-{mode}-{follow}"));
                let reset = now() + 7 * DAY / 2;
                c.write(
                    "state",
                    "gate.json",
                    &json!({"mode": mode, "points": 20, "follow_line": follow}),
                );
                c.reading(30.0, reset, Value::Null);
                c.gate(&[])
            })
            .collect();
        assert_eq!(answers[0], answers[1], "{mode}");
    }
    let c = Case::new("gate-follow-last-hours");
    let reset = now() + 6 * HOUR;
    c.write("state", "gate.json", &json!({"follow_line": true}));
    c.reading(90.0, reset, Value::Null);
    assert_eq!(c.gate(&[]), (0, String::new()));
}

fn put_item(c: &Case, rel_dir: &str, lane: &str, id: &str) {
    let dir = c.at("queue", rel_dir);
    fs::create_dir_all(&dir).unwrap();
    let item = json!({
        "id": id,
        "title": "Sample item",
        "size": "S",
        "kind": "feature",
        "lane": lane,
        "content": ["items/sample.md"],
        "queued": "2026-12-03 10:00"
    });
    fs::write(dir.join(format!("{id}.json")), item.to_string()).unwrap();
}

#[test]
fn spend_now_lifts_pause_and_resume_and_other_modes_ignore_it() {
    let c = Case::new("gate-spend-lift");
    let reset = now() + 7 * DAY / 2;
    put_item(&c, "tools", "tools", "item-one");
    c.write(
        "state",
        "gate.json",
        &json!({"mode": "calendar", "points": 20, "gap": 5, "corner": 0, "pause_start": 10, "spend": 4, "spend_until": "tools"}),
    );
    c.reading(73.0, reset, Value::Null);
    assert_eq!(c.gate(&[]), (0, String::new()), "73 % is under 74 %");
    c.reading(75.0, reset, Value::Null);
    let (code, words) = c.gate(&[]);
    assert_eq!(code, 2);
    has(&words, "24 % allowed");

    for mode in ["whole", "workdays"] {
        let answers: Vec<(i32, String)> = [0, 10]
            .into_iter()
            .map(|spend| {
                let c = Case::new(&format!("gate-spend-{mode}-{spend}"));
                let reset = now() + 7 * DAY / 2;
                c.write(
                    "state",
                    "gate.json",
                    &json!({"mode": mode, "points": 20, "spend": spend, "spend_until": "time", "spend_at": now() + HOUR}),
                );
                c.reading(60.0, reset, Value::Null);
                c.gate(&[])
            })
            .collect();
        assert_eq!(answers[0], answers[1], "{mode} ignores spend");
    }
}

#[test]
fn spend_tick_ends_on_empty_lane_or_time_and_clears_after_slope() {
    let c = Case::new("gate-spend-tick");
    let tools = c.dir.as_path();
    put_item(&c, "tools", "tools", "item-active");
    put_item(&c, "parked/tools", "tools", "item-parked");
    c.write(
        "state",
        "gate.json",
        &json!({"mode": "calendar", "points": 20, "spend": 4, "spend_until": "tools"}),
    );
    let t0 = now();
    prw_dev::spend::tick(tools, t0);
    let after = c.read("state", "gate.json");
    assert!(after.get("spend_end").is_none(), "active item holds lift");

    fs::remove_file(c.at("queue", "tools/item-active.json")).unwrap();
    prw_dev::spend::tick(tools, t0 + HOUR);
    let after = c.read("state", "gate.json");
    assert_eq!(
        after["spend_end"].as_i64(),
        Some(t0 + HOUR),
        "parked item does not hold lift"
    );

    prw_dev::spend::tick(tools, t0 + 13 * HOUR);
    let cleared = c.read("state", "gate.json");
    assert_eq!(cleared["spend"].as_f64(), Some(0.0));
    assert!(cleared.get("spend_until").is_none());
    assert!(cleared.get("spend_end").is_none());
    let log = fs::read_to_string(c.at("state", "queue.log")).unwrap_or_default();
    assert!(
        log.contains("Spend now ended, the gate is back at 20 %"),
        "{log}"
    );

    c.write(
        "state",
        "gate.json",
        &json!({"mode": "calendar", "points": 20, "spend": 4, "spend_until": "time", "spend_at": t0 + 2 * HOUR}),
    );
    prw_dev::spend::tick(tools, t0 + HOUR);
    assert!(c.read("state", "gate.json").get("spend_end").is_none());
    prw_dev::spend::tick(tools, t0 + 3 * HOUR);
    assert_eq!(
        c.read("state", "gate.json")["spend_end"].as_i64(),
        Some(t0 + 2 * HOUR)
    );
}

#[test]
fn gate_set_refuses_empty_lane_replaces_slope_and_clears_on_zero() {
    let c = Case::new("gate-spend-set");
    let tools = c.dir.as_path();
    c.write(
        "state",
        "gate.json",
        &json!({"mode": "calendar", "points": 20}),
    );
    let err = prw_dev::cmds::gateset::GateSet::run(
        tools,
        &[r#"{"spend":4,"spend_until":"tools"}"#.into()],
        false,
    )
    .unwrap_err();
    assert_eq!(err.to_string(), "The tools lane is empty now.");
    assert_eq!(err.exit_code(), 1);
    let unchanged = c.read("state", "gate.json");
    assert!(
        unchanged.get("spend").is_none(),
        "file untouched on refusal"
    );

    put_item(&c, "tools", "tools", "item-one");
    c.write(
        "state",
        "gate.json",
        &json!({"mode": "calendar", "points": 20, "spend": 4, "spend_until": "tools", "spend_end": now()}),
    );
    prw_dev::cmds::gateset::GateSet::run(
        tools,
        &[r#"{"spend":6,"spend_until":"tools"}"#.into()],
        false,
    )
    .unwrap();
    let replaced = c.read("state", "gate.json");
    assert_eq!(replaced["spend"].as_f64(), Some(6.0));
    assert!(replaced.get("spend_end").is_none(), "slope replaced");

    prw_dev::cmds::gateset::GateSet::run(tools, &[r#"{"spend":0}"#.into()], false).unwrap();
    let cleared = c.read("state", "gate.json");
    assert_eq!(cleared["spend"].as_f64(), Some(0.0));
    assert!(cleared.get("spend_until").is_none());
    assert!(cleared.get("spend_at").is_none());
    assert!(cleared.get("spend_end").is_none());
}

#[test]
fn spend_tick_defaults_empty_until_to_tools() {
    let c = Case::new("gate-spend-tick-default-tools");
    let tools = c.dir.as_path();
    put_item(&c, "tools", "tools", "item-active");
    c.write(
        "state",
        "gate.json",
        &json!({"mode": "calendar", "points": 20, "spend": 4}),
    );
    let t0 = now();
    prw_dev::spend::tick(tools, t0);
    assert!(
        c.read("state", "gate.json").get("spend_end").is_none(),
        "active tools item holds lift"
    );

    fs::remove_file(c.at("queue", "tools/item-active.json")).unwrap();
    prw_dev::spend::tick(tools, t0 + HOUR);
    assert_eq!(
        c.read("state", "gate.json")["spend_end"].as_i64(),
        Some(t0 + HOUR),
        "empty spend_until defaults to tools"
    );
}

#[test]
fn gate_set_refuses_time_without_spend_at() {
    let c = Case::new("gate-spend-time-no-at");
    let tools = c.dir.as_path();
    c.write(
        "state",
        "gate.json",
        &json!({"mode": "calendar", "points": 20}),
    );
    let err = prw_dev::cmds::gateset::GateSet::run(
        tools,
        &[r#"{"spend":4,"spend_until":"time"}"#.into()],
        false,
    )
    .unwrap_err();
    assert_eq!(err.exit_code(), 1);
    assert!(
        c.read("state", "gate.json").get("spend").is_none(),
        "file untouched on missing spend_at"
    );

    let err = prw_dev::cmds::gateset::GateSet::run(
        tools,
        &[r#"{"spend":4,"spend_until":"time","spend_at":null}"#.into()],
        false,
    )
    .unwrap_err();
    assert_eq!(err.exit_code(), 1);

    let at = now() + 2 * HOUR;
    prw_dev::cmds::gateset::GateSet::run(
        tools,
        &[json!({"spend": 4, "spend_until": "time", "spend_at": at}).to_string()],
        false,
    )
    .unwrap();

    let err = prw_dev::cmds::gateset::GateSet::run(tools, &[r#"{"spend_at":null}"#.into()], false)
        .unwrap_err();
    assert_eq!(err.exit_code(), 1);

    prw_dev::cmds::gateset::GateSet::run(tools, &[r#"{"spend":6}"#.into()], false).unwrap();
    assert_eq!(c.read("state", "gate.json")["spend"].as_f64(), Some(6.0));
    assert_eq!(c.read("state", "gate.json")["spend_at"].as_i64(), Some(at));
}

#[test]
fn spend_now_lifts_progress_usage_words() {
    let mut u = prw_dev::reader::usage::Usage::default();
    u.gate.mode = prw_dev::reader::gaterule::Mode::Calendar;
    u.gate.points = 20.0;
    u.gate.spend = 4.0;
    u.gate.spend_until = "tools".into();
    u.line = Ok(prw_dev::cmds::usage::figures::Figures {
        week: 62.0,
        calendar: Some(40.0),
        pace: "22.0 % ahead".into(),
        ..Default::default()
    });
    let text = prw_dev::progress::usagewords::UsageWords::lines(&u).join("\n");
    assert!(
        text.contains("builds pause past 24 points ahead"),
        "expected lifted pause points in progress output: {text}"
    );
    assert!(
        !text.contains("builds pause past 20 points ahead"),
        "unlifted pause points leaked into progress output: {text}"
    );
}

fn followed(c: &Case, follow: bool) -> String {
    let reset = now() + 7 * DAY / 2;
    c.write(
        "state",
        "gate.json",
        &json!({"mode": "calendar", "follow_line": follow, "points": 17}),
    );
    c.reading(77.9, reset, Value::Null);
    let (code, words) = c.gate(&[]);
    assert_eq!(code, 2, "{words}");
    words
}

#[test]
fn a_followed_line_names_the_line_and_its_room_not_the_share() {
    let words = followed(&Case::new("gate-follow-words"), true);
    assert!(!words.contains("allowed"), "{words}");
    has(&words, "the week's line is at 77.9 %, room ");
}

#[test]
fn a_fixed_share_still_says_allowed_when_the_line_is_not_followed() {
    let words = followed(&Case::new("gate-fixed-words"), false);
    has(&words, "17 % allowed");
}

fn progress_words(follow: bool) -> String {
    let mut u = prw_dev::reader::usage::Usage::default();
    u.gate.mode = prw_dev::reader::gaterule::Mode::Calendar;
    u.gate.points = 17.0;
    u.gate.follow_line = follow;
    u.room = follow.then_some([77.9, 5.0]);
    u.line = Ok(prw_dev::cmds::usage::figures::Figures {
        week: 77.9,
        calendar: Some(63.1),
        pace: "14.8 % ahead".into(),
        ..Default::default()
    });
    prw_dev::progress::usagewords::UsageWords::lines(&u).join("\n")
}

#[test]
fn a_followed_line_names_the_line_and_room_in_the_progress_words() {
    let text = progress_words(true);
    has(&text, "the week's line at 77.9 %, room 5.0 %");
    assert!(
        !text.contains("17 points ahead") && !text.contains("allowed"),
        "{text}"
    );
}

#[test]
fn the_progress_words_keep_the_share_when_the_line_is_not_followed() {
    has(&progress_words(false), "builds pause past 17 points ahead");
}

const CLAUDE_POOL: &str = "antigravity-claude-subscription";
const GEMINI_POOL: &str = "antigravity-gemini-subscription";

fn quota(c: &Case, limits: &[Value]) {
    c.write(
        "state",
        ".progress-quota.json",
        &json!({"at": now() / 1000, "limits": limits}),
    );
}

fn week(family: &str, used: u8, reset: i64) -> Value {
    json!({"family": family, "span": "Week", "left": 100 - used, "refill": iso(reset)})
}

fn goes_on(c: &Case) -> String {
    c.read("state", "gate-held.json")["goes_on"]
        .as_str()
        .unwrap()
        .to_string()
}

#[test]
fn every_pool_held_writes_the_earliest_refill() {
    let c = Case::new("gate-pools-held");
    let reset = now() + 7 * DAY / 2;
    c.write("state", "gate.json", &json!({"points": 0}));
    c.reading(55.0, reset, Value::Null);
    quota(
        &c,
        &[
            week("Claude Opus", 70, reset),
            week("Gemini 4 Neon", 60, reset),
        ],
    );
    let all = [CLAUDE_POOL, GEMINI_POOL, "subscription"].join(",");
    let (code, words) = c.gate(&["--pool", &all]);
    assert_eq!(code, 2, "{words}");
    for label in [
        "Antigravity Claude subscription: 70.0 % of the week is used",
        "Antigravity Gemini subscription: 60.0 % of the week is used",
        "Claude subscription: 55.0 % of the week is used",
    ] {
        has(&words, label);
    }
    let back = reset - 7 * DAY + Whole::of(7.0 * day_ms() * 0.55);
    assert!(
        words.contains(&format!("Room about {}, no pause", room(back))),
        "the earliest room comes first: {words}"
    );
    let earliest = goes_on(&c);
    let mut each = vec![];
    for pool in [CLAUDE_POOL, GEMINI_POOL, "subscription"] {
        assert_eq!(c.gate(&["--pool", pool]).0, 2);
        each.push(goes_on(&c));
    }
    assert_eq!(Some(&earliest), each.iter().min());
}

#[test]
fn a_pool_with_room_opens_the_ask_and_says_its_word() {
    let c = Case::new("gate-pool-open");
    let reset = now() + 7 * DAY / 2;
    c.write("state", "gate.json", &json!({"points": 0}));
    c.reading(55.0, reset, Value::Null);
    quota(
        &c,
        &[
            week("Claude Opus", 70, reset),
            week("Gemini 4 Neon", 20, reset),
        ],
    );
    let all = [CLAUDE_POOL, GEMINI_POOL, "subscription"].join(",");
    assert_eq!(c.gate(&["--pool", &all]), (0, GEMINI_POOL.to_string()));
    assert!(!held(&c).exists(), "a pool with room ends the wait");
}

#[test]
fn a_pool_ask_records_the_pools_it_holds() {
    let c = Case::new("gate-pool-records");
    let reset = now() + 7 * DAY / 2;
    c.write("state", "gate.json", &json!({"points": 0}));
    c.reading(55.0, reset, Value::Null);
    quota(
        &c,
        &[
            week("Claude Opus", 70, reset),
            week("Gemini 4 Neon", 20, reset),
        ],
    );
    let all = [CLAUDE_POOL, GEMINI_POOL, "subscription"].join(",");
    assert_eq!(c.gate(&["--pool", &all]), (0, GEMINI_POOL.to_string()));
    let pools = c.read("state", "gate-pools.json");
    assert!(pools.get(CLAUDE_POOL).is_some(), "{pools}");
    assert!(pools.get(GEMINI_POOL).is_none(), "{pools}");
    quota(
        &c,
        &[
            week("Claude Opus", 20, reset),
            week("Gemini 4 Neon", 20, reset),
        ],
    );
    assert_eq!(c.gate(&["--pool", &all]), (0, CLAUDE_POOL.to_string()));
    assert!(!c.at("state", "gate-pools.json").exists());
}

#[test]
fn no_pool_flag_answers_the_claude_week() {
    let c = Case::new("gate-no-pool");
    let reset = now() + 7 * DAY / 2;
    c.write("state", "gate.json", &json!({"points": 0}));
    c.reading(49.0, reset, Value::Null);
    quota(
        &c,
        &[
            week("Claude Opus", 90, reset),
            week("Gemini 4 Neon", 90, reset),
        ],
    );
    assert_eq!(c.gate(&[]), (0, String::new()));
    assert_eq!(c.gate(&["--pool", CLAUDE_POOL]).0, 2);
}

#[test]
fn a_pool_at_0_in_its_5_hours_rests_until_the_refill() {
    let c = Case::new("gate-pool-rest");
    let reset = now() + 7 * DAY / 2;
    c.write("state", "gate.json", &json!({"points": 0}));
    let back = now() + 2 * HOUR;
    quota(
        &c,
        &[
            week("Gemini 4 Neon", 10, reset),
            json!({"family": "Gemini 4 Neon", "span": "FiveHours", "left": 0, "refill": iso(back)}),
        ],
    );
    let (code, words) = c.gate(&["--pool", GEMINI_POOL]);
    assert_eq!(code, 2, "{words}");
    has(
        &words,
        &format!(
            "Build waits for room: Antigravity Gemini subscription is at 0 % until {}.",
            room(back)
        ),
    );
    assert_eq!(goes_on(&c), iso(back));
}

#[test]
fn only_the_pools_week_paces() {
    let c = Case::new("gate-pool-week");
    let reset = now() + 7 * DAY / 2;
    c.write("state", "gate.json", &json!({"points": 0}));
    quota(
        &c,
        &[
            week("Gemini 4 Neon", 10, reset),
            json!({"family": "Gemini 4 Neon", "span": "FiveHours", "left": 5, "refill": iso(now() + 2 * HOUR)}),
        ],
    );
    assert_eq!(
        c.gate(&["--pool", GEMINI_POOL]),
        (0, GEMINI_POOL.to_string()),
        "95 % of the 5 hours is used, the week is far under its line"
    );
    quota(&c, &[week("Gemini 4 Neon", 60, reset)]);
    assert_eq!(c.gate(&["--pool", GEMINI_POOL]).0, 2);
}

#[test]
fn workdays_on_a_pool_keep_a_share_for_each_workday_left() {
    let c = Case::new("gate-pool-workdays");
    let reset = now() + 7 * DAY / 2;
    c.write(
        "state",
        "gate.json",
        &json!({"mode": "workdays", "keep_day": 8}),
    );
    quota(&c, &[week("Gemini 4 Neon", 95, reset)]);
    let (code, words) = c.gate(&["--pool", GEMINI_POOL]);
    assert_eq!(code, 2, "{words}");
    has(
        &words,
        "Antigravity Gemini subscription: 95 % of the week is used; ",
    );
    has(&words, "work days left, ");
    quota(&c, &[week("Gemini 4 Neon", 1, reset)]);
    assert_eq!(c.gate(&["--pool", GEMINI_POOL]).0, 0);
}

#[test]
fn a_second_ask_on_another_pool_list_keeps_the_first_ones_hold() {
    let c = Case::new("gate-pool-keeps");
    let reset = now() + 7 * DAY / 2;
    c.write("state", "gate.json", &json!({"points": 0}));
    c.reading(20.0, reset, Value::Null);
    quota(
        &c,
        &[
            week("Claude Opus", 70, reset),
            week("Gemini 4 Neon", 20, reset),
        ],
    );
    let all = [CLAUDE_POOL, GEMINI_POOL, "subscription"].join(",");
    assert_eq!(c.gate(&["--pool", &all]), (0, GEMINI_POOL.to_string()));
    assert_eq!(c.gate(&[]), (0, String::new()));
    let pools = c.read("state", "gate-pools.json");
    assert!(pools.get(CLAUDE_POOL).is_some(), "{pools}");
}

#[test]
fn a_claude_wait_caused_by_the_builds_cost_is_recorded() {
    let c = Case::new("gate-pool-cost");
    let reset = now() + 7 * DAY / 2;
    c.write("state", "gate.json", &json!({"points": 0, "resume": false}));
    c.reading(49.7, reset, Value::Null);
    let (code, _) = c.gate(&["--cost", "0.2", "--running", "0.2"]);
    assert_eq!(code, 2);
    let pools = c.read("state", "gate-pools.json");
    assert!(pools.get("subscription").is_some(), "{pools}");
}

#[test]
fn decimal_quota_does_not_trip_calendar_gate_early_in_week() {
    let c = Case::new("gate-pool-decimal-early");
    let reset = now() + 7 * DAY - Whole::of(7.0 * day_ms() * 0.0073);
    c.write("state", "gate.json", &json!({"points": 0, "corner": 0}));
    let parsed =
        prw_dev::reader::quota::parse(&format!("Claude\tweek\t99.43% left\t{}\n", iso(reset)));
    quota(&c, &[serde_json::to_value(&parsed[0]).unwrap()]);
    assert_eq!(
        c.gate(&["--pool", CLAUDE_POOL]),
        (0, CLAUDE_POOL.to_string()),
        "0.57% used at 0.73% of week must not trip calendar gate"
    );
    quota(&c, &[week("Claude", 1, reset)]);
    assert_eq!(c.gate(&["--pool", CLAUDE_POOL]).0, 2);
}

#[test]
fn gate_set_over_unparseable_gate_json_refuses_and_writes_nothing() {
    let c = Case::new("gate-set-broken-json");
    let tools = c.dir.as_path();
    let path = c.dir.join("state/gate.json");
    std::fs::write(&path, "{").unwrap();
    let err = prw_dev::cmds::gateset::GateSet::run(tools, &[r#"{"points":20}"#.into()], false)
        .unwrap_err();
    assert!(
        err.to_string().contains("state/gate.json"),
        "unexpected error: {err}"
    );
    assert_eq!(std::fs::read_to_string(&path).unwrap(), "{");
}

#[test]
fn pool_mid_week_drop_clears_pre_refill_pause_and_reanchors_follow_line() {
    let c = Case::new("gate-pool-midweek-drop");
    let reset = now() + 7 * DAY / 2;
    let reading = |at_ms: i64, used: u8| {
        json!({
            "at": at_ms / 1000,
            "limits": [week("Gemini 4 Neon", used, reset)],
        })
    };

    c.write(
        "state",
        "gate.json",
        &json!({"points": 10, "gap": 5, "resume": true}),
    );
    c.write(
        "state",
        "agy-quota-reads.json",
        &json!([reading(now() - 2 * HOUR, 70), reading(now() - HOUR, 57),]),
    );
    quota(&c, &[week("Gemini 4 Neon", 57, reset)]);
    assert_eq!(
        c.gate(&["--pool", GEMINI_POOL]),
        (0, GEMINI_POOL.to_string()),
        "mid-week refill below pause line clears pre-refill pause"
    );

    c.write(
        "state",
        "gate.json",
        &json!({"follow_line": true, "gap": 5, "resume": true}),
    );
    let day = now() - 12 * HOUR;
    c.write(
        "state",
        "agy-quota-reads.json",
        &json!([
            reading(day, 67),
            reading(day + HOUR, 75),
            reading(now() - 2 * HOUR, 30),
        ]),
    );
    quota(&c, &[week("Gemini 4 Neon", 30, reset)]);
    assert_eq!(
        c.gate(&["--pool", GEMINI_POOL]),
        (0, GEMINI_POOL.to_string()),
        "same-day refill clears pre-refill follow_line pause"
    );

    c.write(
        "state",
        "agy-quota-reads.json",
        &json!([reading(day, 67), reading(now() - 2 * HOUR, 0),]),
    );
    quota(&c, &[week("Gemini 4 Neon", 40, reset)]);
    let (code, words) = c.gate(&["--pool", GEMINI_POOL]);
    assert_eq!(
        code, 2,
        "same-day refill re-anchors follow_line at post-refill usage instead of pre-refill 67%: {words}"
    );
}
