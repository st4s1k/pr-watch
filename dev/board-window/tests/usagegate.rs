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
    c.write("state", "gate.json", json!({"points": 0}));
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
    c.write("state", "gate.json", json!({"points": 0}));
    c.log("x", "s", &[(now() - 2 * DAY, 100000.0)]);
    c.write("state", "usage-refill.json", json!({"at": iso(now() - HOUR), "week_reset": iso(reset), "falls": [{"at": iso(now() - HOUR), "before": 80.0, "after": 32.0}]}));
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
    c.write("state", "gate.json", json!({"points": 0, "resume": false}));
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
    c.write("state", "gate.json", json!({"points": 0}));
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
    c.write("state", "gate.json", json!({"points": 0}));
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
    c.write("state", "gate.json", json!({}));
    assert_eq!(c.gate(&["10"]), (0, String::new()));
    c.write("state", "gate.json", json!({"points": 0}));
    assert_eq!(c.gate(&["10"]).0, 2);
}

#[test]
fn no_week_known_is_no_wait() {
    let c = Case::new("gate-noweek");
    c.write("state", "gate.json", json!({"points": 0}));
    assert_eq!(c.gate(&[]), (0, String::new()));
}

#[test]
fn workdays_wait_over_100_less_the_measured_reserve() {
    let c = Case::new("gate-workdays");
    let reset = now() + 7 * DAY / 2;
    c.write(
        "state",
        "gate.json",
        json!({"mode": "workdays", "keep_day": 8}),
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
        json!({"mode": "workdays", "keep_day": 8}),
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
    c.write("state", "gate.json", json!({"points": 0}));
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
        json!({"mode": "workdays", "keep_day": 8}),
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
    c.write("state", "gate.json", json!({"mode": "whole", "points": 0}));
    c.reading(99.0, reset, Value::Null);
    c.write(
        "state",
        "gate-held.json",
        json!({"since": iso(now()), "week_reset": iso(reset)}),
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
        json!({"points": 20, "follow_line": follow}),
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
                    json!({"mode": mode, "points": 20, "follow_line": follow}),
                );
                c.reading(30.0, reset, Value::Null);
                c.gate(&[])
            })
            .collect();
        assert_eq!(answers[0], answers[1], "{mode}");
    }
    let c = Case::new("gate-follow-last-hours");
    let reset = now() + 6 * HOUR;
    c.write("state", "gate.json", json!({"follow_line": true}));
    c.reading(90.0, reset, Value::Null);
    assert_eq!(c.gate(&[]), (0, String::new()));
}
