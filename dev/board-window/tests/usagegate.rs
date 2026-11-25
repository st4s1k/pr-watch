// `prw-dev run usage --gate`, `--session`, `--since` and `--calibrate` (src/cmds/usage/gate.rs, mod.rs, logs.rs). Each test
// takes its numbers from a node test it ports (runner/ts/tests/usagegate, usageauto and usagesession), and asserts the words and
// the exit status as node did: 0 room, 2 a build waits.
mod usagecase;

use jiff::Timestamp;
use serde_json::{json, Value};
use std::fs;
use usagecase::{iso, now, tz, week_with_builds, Case, DAY, HOUR, MIN};

/// A time as the gate says it, this Mac's (Berlin)
fn said(at: i64, pattern: &str) -> String {
    Timestamp::from_millisecond(at)
        .unwrap()
        .to_zoned(tz())
        .strftime(pattern)
        .to_string()
}

/// "22:24" on today's day, else "Thu 22:24"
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
    let reset = now() + 7 * DAY / 2; // the calendar at 50 %
    c.write("state", "gate.json", json!({"points": 0}));
    c.reading(49.0, reset, Value::Null);
    assert_eq!(c.gate(&[]), (0, String::new()));
    c.reading(55.0, reset, Value::Null);
    let (code, words) = c.gate(&[]);
    assert_eq!(code, 2);
    let back = reset - 7 * DAY + (7.0 * DAY as f64 * 0.55) as i64; // where the line reaches 55 %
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
    let reset = now() + 7 * DAY / 2; // the calendar at 50 %
    c.write("state", "gate.json", json!({"points": 0}));
    c.log("x", "s", &[(now() - 2 * DAY, 100000.0)]);
    // a fall an hour ago, in a file that still has the old form's moment too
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
    c.write("state", "gate.json", json!({"points": 0, "resume": false})); // the fit check: the resume line off
    c.reading(49.7, reset, Value::Null);
    assert_eq!(
        c.gate(&["--cost", "0.2", "--running", "0"]),
        (0, String::new())
    );
    let (code, words) = c.gate(&["--cost", "0.2", "--running", "0.2"]); // the second counts the first one's build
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
            room(start + (7.0 * DAY as f64 * 50.1 / 100.0) as i64)
        ),
    );
    let (code, words) = c.gate(&["--cost", "0.2", "--running", "0.4"]); // the third: both builds running
    assert_eq!(code, 2);
    has(
        &words,
        &format!(
            "Room about {}, no pause from",
            room(start + (7.0 * DAY as f64 * 0.503) as i64)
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
    ); // however big the builds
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
    fs::write(c.at("state", "gate-override"), "2026-07-14\n").unwrap(); // yesterday's does not
    assert_eq!(c.gate(&[]).0, 2);
}

#[test]
fn points_count_only_without_gate_json() {
    let c = Case::new("gate-points");
    c.reading(55.0, now() + 7 * DAY / 2, Value::Null);
    assert_eq!(c.gate(&[]).0, 2);
    assert_eq!(c.gate(&["10"]), (0, String::new())); // no gate.json: POINTS is its points
    c.write("state", "gate.json", json!({}));
    assert_eq!(c.gate(&["10"]), (0, String::new()));
    c.write("state", "gate.json", json!({"points": 0}));
    assert_eq!(c.gate(&["10"]).0, 2); // a gate.json has its own
}

#[test]
fn no_week_known_is_no_wait() {
    let c = Case::new("gate-noweek");
    c.write("state", "gate.json", json!({"points": 0}));
    assert_eq!(c.gate(&[]), (0, String::new()));
}

#[test]
fn share_waits_over_100_less_the_kept() {
    let c = Case::new("gate-share");
    let reset = now() + 7 * DAY / 2;
    c.write(
        "state",
        "gate.json",
        json!({"mode": "share", "points": 40, "keep": 20}),
    );
    c.reading(79.0, reset, Value::Null); // 79 + 1.5 over 80
    let (code, words) = c.gate(&["--cost", "1", "--running", "0.5"]);
    assert_eq!(code, 2);
    assert_eq!(
        words,
        "Build waits for room: 79 % of the week is used; 20 % is kept for your own work. The builds running still need about 0.5 % and this one about 1.0 %."
    );
    c.reading(77.0, reset, Value::Null); // 77 + 1.5 under it
    assert_eq!(
        c.gate(&["--cost", "1", "--running", "0.5"]),
        (0, String::new())
    );
}

#[test]
fn share_waits_with_todays_override_and_in_the_last_12_hours_too() {
    let c = Case::new("gate-share-free");
    c.write(
        "state",
        "gate.json",
        json!({"mode": "share", "points": 40, "keep": 20}),
    );
    c.reading(79.0, now() + 7 * DAY / 2, Value::Null);
    assert_eq!(c.gate(&["--cost", "1", "--running", "0.5"]).0, 2);
    fs::write(c.at("state", "gate-override"), said(now(), "%Y-%m-%d")).unwrap();
    assert_eq!(c.gate(&["--cost", "1", "--running", "0.5"]).0, 2); // today's override too
    c.reading(79.0, now() + 6 * HOUR, Value::Null); // the week's last 12 h too
    assert_eq!(c.gate(&["--cost", "1", "--running", "0.5"]).0, 2);
}

#[test]
fn work_days_wait_over_100_less_the_keep_for_each_work_day_left() {
    let c = Case::new("gate-workdays");
    let reset = now() + 7 * DAY / 2; // Wed 14:00 to Sat 02:00: Wed, Thu and Fri are left of the work days
    c.write(
        "state",
        "gate.json",
        json!({"mode": "workdays", "keep_day": 8}),
    );
    c.reading(100.0 - 24.0 - 0.5, reset, Value::Null);
    let (code, words) = c.gate(&["--cost", "1"]);
    assert_eq!(code, 2);
    has(&words, "is used; 24 % is kept for your own work.");
    c.reading(100.0 - 24.0 - 2.0, reset, Value::Null);
    assert_eq!(c.gate(&["--cost", "1"]), (0, String::new()));
}

#[test]
fn a_wait_writes_the_file_with_its_times() {
    let c = Case::new("gate-file-times");
    let reset = now() + 7 * DAY / 2;
    c.write("state", "gate.json", json!({"points": 0}));
    c.reading(50.1, reset, Value::Null); // the line reaches it in about 10 minutes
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
    c.reading(49.0, reset, Value::Null); // room: the file goes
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
    c.reading(10.0, reset, Value::Null); // room removes it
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
fn budget_waits_over_its_line() {
    let c = Case::new("gate-budget");
    let reset = now() + 7 * DAY / 2; // the calendar at 50 %
    let start = reset - 7 * DAY;
    week_with_builds(&c, reset, 60.0); // the builds 24 %
    c.write("state", "gate.json", json!({"mode": "budget"})); // 40 without a budget key: their line at 20 %
    let (code, words) = c.gate(&[]);
    assert_eq!(code, 2);
    has(
        &words,
        "the builds used 24 % of the week, their budget line is at 20 % (40 % at the reset).",
    );
    c.write(
        "state",
        "gate.json",
        json!({"mode": "budget", "budget": 50}),
    ); // their line at 25 %
    assert_eq!(c.gate(&[]), (0, String::new()));
    assert_eq!(
        c.gate(&["--cost", "0.5", "--running", "0.4"]),
        (0, String::new())
    ); // their top at 24.9 %
    let (code, words) = c.gate(&["--cost", "0.5", "--running", "0.6"]); // at 25.1 %
    assert_eq!(code, 2);
    has(
        &words,
        "Build waits for room: the builds used 24 % of the week, their budget line is at 25 % (50 % at the reset). The builds running still need about 0.6 % and this one about 0.5 %.",
    );
    has(
        &words,
        &format!(
            "Room about {}, no pause from {}.",
            room(start + (7.0 * DAY as f64 * 25.1 / 50.0) as i64),
            said(reset - 12 * HOUR, "%a %H:%M")
        ),
    );
    assert!(
        !held(&c).exists(),
        "one ask's cost refused it; the week is under its line: no hold for the cards"
    );
}

#[test]
fn rate_waits_over_the_weeks_line() {
    let c = Case::new("gate-rate");
    let reset = now() + 7 * DAY / 2;
    c.runner("b1", now() - 3 * DAY, "build");
    c.log(
        "-Users-x-pr-watch",
        "b1",
        &[(now() - 2 * DAY, 10000.0), (now() - 3 * HOUR, 20000.0)],
    );
    c.log("-Users-x-pr-watch", "me", &[(now() - 3 * DAY / 2, 10000.0)]);
    c.reading(50.0, reset, Value::Null); // 37.5 % now, 3.5 days into the week
    c.write("state", "gate.json", json!({"mode": "rate", "rate": 5})); // the line: 0 % at the week's start, 17.5 % now
    let (code, words) = c.gate(&[]);
    assert_eq!(code, 2);
    has(&words, &"the builds used 37.5 % of the week; their line is at 17.5 % (0 % at the week's start, then 5 % a day).");
    assert!(held(&c).exists());
    c.write("state", "gate.json", json!({"mode": "rate", "rate": 60})); // 30 % a day: they are under it
    assert_eq!(c.gate(&[]), (0, String::new()));
    assert!(!held(&c).exists());
}

/// The Line mode's week: `used` %, the reset 4.8 days off; the line climbs (100 - used) over those days
fn line_week(c: &Case, used: f64) -> i64 {
    let reset = now() + 48 * DAY / 10;
    c.reading(used, reset, Value::Null);
    c.write("state", "gate.json", json!({"mode": "line"}));
    reset
}

/// Where the Line's wait for a build of `cost` % from `since` ends: the line climbs `cost` % at its rate, at most to the reset
fn line_back(since: i64, used: f64, cost: f64, reset: i64) -> i64 {
    let climb_ms = cost / ((100.0 - used) / (48.0 * DAY as f64 / 10.0));
    (since + climb_ms as i64).min(reset)
}

#[test]
fn line_waits_its_cost_over_the_weeks_rate() {
    let c = Case::new("gate-line");
    let reset = line_week(&c, 50.0);
    let (code, words) = c.gate(&["--cost", "0.3"]);
    assert_eq!(code, 2);
    has(&words, "10.4 % a day");
    has(
        &words,
        &format!("Room about {}.", room(line_back(now(), 50.0, 0.3, reset))),
    );
    assert!(held(&c).exists());
}

/// state/gate-line.json: each runner's ask in the line mode, by its lane
fn asks(c: &Case) -> Value {
    c.read("state", "gate-line.json")
}

/// A runner's ask that began `ago` ms back, in the week that ends at `reset`; its wait (0.3 %: 42 min) ends 42 min after it began
fn began(lane: &str, ago: i64, reset: i64) -> Value {
    json!({lane: {"since": iso(now() - ago), "week_reset": iso(reset), "back": iso(now() - ago + 42 * MIN)}})
}

#[test]
fn line_counts_the_wait_from_its_ask() {
    let c = Case::new("gate-line-since");
    let reset = line_week(&c, 50.0);
    assert_eq!(c.gate(&["--lane", "a", "--cost", "0.3"]).0, 2);
    assert_eq!(
        asks(&c)["a"]["since"],
        iso(now()),
        "its ask is kept for its next look"
    );
    c.write("state", "gate-line.json", began("a", 45 * MIN, reset));
    assert_eq!(
        c.gate(&["--lane", "a", "--cost", "0.3"]),
        (0, String::new())
    ); // 41 min of its 0.3 % are past (it began 45 min ago)
    assert!(asks(&c).get("a").is_none() && !held(&c).exists());
}

#[test]
fn line_asks_of_two_runners_are_their_own() {
    let c = Case::new("gate-line-two");
    let reset = line_week(&c, 50.0);
    let mut both = began("a", 45 * MIN, reset);
    both["b"] = began("b", 60_000, reset)["b"].clone();
    c.write("state", "gate-line.json", both);
    assert_eq!(
        c.gate(&["--lane", "a", "--cost", "0.3"]).0,
        0,
        "a's wait is over"
    );
    assert!(
        held(&c).exists(),
        "b still waits: a going on leaves a hold for it"
    );
    assert_eq!(
        c.gate(&["--lane", "b", "--cost", "0.3"]).0,
        2,
        "b's own wait is not cut by a's"
    );
    let left = asks(&c);
    assert!(left.get("a").is_none(), "{left}");
    assert_eq!(
        left["b"]["since"],
        iso(now() - 60_000),
        "and a's pass leaves b's ask as it was"
    );
}

#[test]
fn line_does_not_count_a_hold_of_another_mode() {
    let c = Case::new("gate-line-other");
    let reset = line_week(&c, 50.0);
    c.write("state", "gate-held.json", json!({"since": iso(now() - HOUR), "week_reset": iso(reset), "goes_on": "", "next_look": iso(now())}));
    assert_eq!(
        c.gate(&["--cost", "0.3"]).0,
        2,
        "a hold from before the mode is no ask of the line"
    );
}

#[test]
fn line_waits_longer_at_80_and_ends() {
    let c = Case::new("gate-line-80");
    let reset = line_week(&c, 80.0);
    let (code, words) = c.gate(&["--cost", "0.3"]);
    assert_eq!(code, 2);
    let back = line_back(now(), 80.0, 0.3, reset);
    assert!(back < reset && back > line_back(now(), 50.0, 0.3, reset));
    has(&words, &format!("Room about {}.", room(back)));
}

#[test]
fn line_is_cut_at_the_reset() {
    let c = Case::new("gate-line-top");
    let reset = line_week(&c, 99.9);
    let (code, words) = c.gate(&["--cost", "0.3"]);
    assert_eq!(code, 2);
    has(&words, &format!("Room about {}.", room(reset)));
}

#[test]
fn line_with_no_cost_never_waits_and_keeps_the_hold() {
    let c = Case::new("gate-line-bare");
    let reset = line_week(&c, 50.0);
    let hold = json!({"since": iso(now() - HOUR), "week_reset": iso(reset), "goes_on": "", "next_look": iso(now())});
    c.write("state", "gate-held.json", hold.clone());
    assert_eq!(c.gate(&[]), (0, String::new()));
    assert_eq!(c.read("state", "gate-held.json"), hold);
}

/// Auto (daily) with the learned day 1.0 (the share kept at most 5 %), the reading `used` %
fn auto_week(c: &Case, reset: i64, used: f64) {
    c.runner("b1", now() - 3 * DAY, "build");
    c.log("-Users-x-pr-watch", "b1", &[(now() - 2 * DAY, 20000.0)]);
    c.log("-Users-x-pr-watch", "me", &[(now() - 3 * DAY / 2, 30000.0)]);
    c.write(
        "usage",
        "usage-workday.json",
        json!({"date": said(now(), "%Y-%m-%d"), "day": 1.0, "weekend": 0.0}),
    );
    c.reading(used, reset, Value::Null);
    c.write("state", "gate.json", json!({"mode": "auto-daily"}));
}

#[test]
fn auto_waits_and_says_until_the_reset() {
    let c = Case::new("gate-auto");
    auto_week(&c, now() + 7 * DAY / 2, 50.0);
    assert_eq!(c.gate(&[]), (0, String::new())); // the builds are under their line
    let (code, words) = c.gate(&["--cost", "14"]); // their line is under 32 %: 20 + 14 is over
    assert_eq!(code, 2);
    has(&words, "their line is at ");
    has(&words, "% a day: what is left over the time to the reset");
    assert!(!words.contains("lifts it for today"), "{words}"); // no override
    fs::write(c.at("state", "gate-override"), said(now(), "%Y-%m-%d")).unwrap();
    assert_eq!(c.gate(&["--cost", "14"]).0, 2); // today's override does not lift it
    let reset = now() + 6 * HOUR; // the week's last 12 h: still waits
    auto_week(&c, reset, 100.0);
    let (code, words) = c.gate(&["--cost", "1"]); // a cost: at exactly 100 % with none, the week is not over
    assert_eq!(code, 2);
    has(&words, "nothing is left for the builds this week");
    has(
        &words,
        &format!("builds wait until {}.", said(reset, "%a %H:%M")),
    );
}

#[test]
fn session_sums_each_session_with_its_agents() {
    let c = Case::new("gate-session");
    let at = now() - DAY;
    c.log("clone-a", "aaa", &[(at, 5_000_000.0)]);
    c.log("clone-a", "aaa/subagents/agent-1", &[(at, 2_000_000.0)]);
    c.log("clone-b", "bbb", &[(at, 1_000_000.0)]); // at the same time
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
    ); // an id that is no id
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
    ); // the window opened 3 h ago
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

#[test]
fn line_forgets_an_ask_whose_runner_left_its_wait() {
    let c = Case::new("gate-line-left");
    let reset = line_week(&c, 50.0);
    c.write("state", "gate-line.json", began("a", 5 * HOUR, reset)); // its wait ended hours ago and no build went on
    assert_eq!(
        c.gate(&["--lane", "a", "--cost", "0.3"]).0,
        2,
        "the next build counts from now"
    );
    assert_eq!(asks(&c)["a"]["since"], iso(now()));
}

#[test]
fn line_looks_at_a_runner_ask_with_no_figures_for_a_few_minutes() {
    let c = Case::new("gate-line-blind");
    line_week(&c, 50.0);
    let (code, words) = c.gate(&["--lane", "a"]); // the board could not be read: no figures
    assert_eq!(code, 2);
    has(&words, "not known");
    assert_eq!(
        c.gate(&["--lane", "b", "--cost", "0", "--running", "0"]),
        (0, String::new()),
        "figures of 0 are no wait"
    );
}
