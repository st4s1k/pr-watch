// The Usage the window reads from real files in a temp tools folder (the read in Rust, part 12): the usage line slow.rs keeps,
// gate.json, gate-held.json, the calibration, the learned work day, auto (daily)'s pieces and the week hour by
// hour. What it cannot read is a reason in red and counted in the header, never 0.
mod common;
use common::{at, Tools};
use jiff::tz::TimeZone;
use prw_dev::cmds::usage::figures::Figures;
use prw_dev::reader::gaterule::Mode;
use prw_dev::reader::usage::{self, PaceLine, Usage};
use prw_dev::reader::{Kept, Moment};
use serde_json::{json, Value};

const NOW: &str = "2026-10-29 05:58:44";

/// The figures as `prw-dev run usage --figures` prints them
fn figures(f: Figures) -> String {
    serde_json::to_string(&Ok::<Figures, String>(f)).unwrap()
}

/// The figures of a plan with a 5 h window, the week with its tenths and the gate's times
fn line() -> String {
    figures(Figures {
        window: Some(40.0),
        window_resets: "14:00".into(),
        week: 62.0,
        week_resets: "Mon 02 07:00".into(),
        week_used: Some(62.4),
        calendar: Some(55.5),
        pace: "7 points ahead".into(),
        back: "Wed 10:30".into(),
        opens: "Tue 09:00".into(),
        estimated: true,
        ..Figures::default()
    })
}

/// A day's line of auto (daily): the builds' use and the work day
fn daily() -> String {
    figures(Figures {
        window: Some(40.0),
        window_resets: "14:00".into(),
        week: 62.0,
        week_resets: "Mon 02 07:00".into(),
        calendar: Some(55.5),
        pace: "7 points ahead".into(),
        builds: Some(3.0),
        from: Some(2.0),
        allowed: Some(4.0),
        day: Some(7.5),
        day_rate: Some(1.5),
        ..Figures::default()
    })
}

/// The usage read at `now` (a stamp, this Mac's time)
fn read_at(t: &Tools, now: &str) -> Usage {
    usage::read(
        &mut Kept::default(),
        t.path(),
        &at(now).to_zoned(TimeZone::system()),
    )
}

fn read(t: &Tools) -> Usage {
    read_at(t, NOW)
}

fn gate(t: &Tools, text: &str) {
    t.file("state/gate.json", text);
}

fn calibrated(t: &Tools) {
    t.file(
        "usage/usage-calibration.json",
        r#"{"week_per_pct": 2500000, "window_per_pct": 0, "week_reset": "2026-11-02T07:00:00"}"#,
    );
}

#[test]
fn the_usage_figures_give_their_numbers() {
    let t = Tools::new("line");
    t.file("state/.progress-usage", &line());
    let u = read(&t);
    let line = u.line().expect("the line");
    assert_eq!(
        (
            line.window,
            line.window_resets.as_str(),
            line.week,
            line.week_resets.as_str()
        ),
        (Some(40.0), "14:00", 62.0, "Mon 02 07:00")
    );
    assert_eq!(line.reset(), "Mon 07:00", "the day's number is not said");
    assert_eq!(
        (line.week_used, line.calendar, line.pace.as_str()),
        (Some(62.4), Some(55.5), "7 points ahead")
    );
    assert_eq!(
        (
            line.back.as_str(),
            line.opens.as_str(),
            line.free,
            line.estimated
        ),
        ("Wed 10:30", "Tue 09:00", false, true)
    );
    assert_eq!(u.used(), Some(62.4), "the week with its tenths");
    // the builds' own use: a day's line says it from the day's start on, and the day's words
    t.file("state/.progress-usage", &daily());
    gate(&t, r#"{"mode": "auto-daily"}"#);
    let u = read(&t);
    assert_eq!(
        (
            u.builds(),
            u.rate_from(),
            u.allowed(),
            u.day_rate(),
            u.auto_day
        ),
        (Some(5.0), Some(2.0), Some(4.0), Some(1.5), Some(7.5))
    );
    gate(&t, r#"{"mode": "rate"}"#);
    let u = read(&t);
    assert_eq!(
        (u.builds(), u.rate_from(), u.day_rate(), u.auto_day),
        (Some(3.0), None, None, None),
        "a rate is one line from the week's start: no day's start, work day or daily rate"
    );
    gate(&t, r#"{"mode": "budget"}"#);
    let u = read(&t);
    assert_eq!(
        (u.builds(), u.rate_from(), u.allowed()),
        (Some(3.0), None, None),
        "only a day's line adds the day's start"
    );
    // the last 12 h
    t.file(
        "state/.progress-usage",
        &figures(Figures {
            window: Some(5.0),
            week: 98.0,
            calendar: Some(95.0),
            pace: "3 % ahead".into(),
            free: true,
            ..Figures::default()
        }),
    );
    let line = read(&t).line().cloned().unwrap();
    assert_eq!(
        (
            line.free,
            line.back.as_str(),
            line.opens.as_str(),
            line.week_used,
            line.estimated
        ),
        (true, "", "", None, false)
    );
}

#[test]
fn usage_figures_that_are_not_there_or_say_nothing_are_red_not_0() {
    let t = Tools::new("noline");
    let u = read(&t);
    assert_eq!(
        u.line.as_ref().unwrap_err(),
        "no usage line yet: prw-dev run usage --figures has not answered"
    );
    assert_eq!(u.used(), None);
    t.file(
        "state/.progress-usage",
        "  40 % of this 5 h window (resets 14:00), 62 % of the week, an old text line\n",
    );
    let u = read(&t);
    assert!(
        u.line().is_none()
            && u.line
                .as_ref()
                .unwrap_err()
                .contains("not the usage figures"),
        "{:?}",
        u.line
    );
    assert!(
        u.unread()
            .iter()
            .any(|l| l.starts_with("Usage: state/.progress-usage")),
        "{:?}",
        u.unread()
    );
    // the overlay counts it for the header
    let mut made = json!({});
    Moment::now(t.path()).overlay(&mut Kept::default(), &mut made);
    assert!(
        made["unread"].as_array().unwrap().iter().any(|l| l
            .as_str()
            .unwrap()
            .starts_with("Usage: state/.progress-usage")),
        "{:?}",
        made["unread"]
    );
    t.file(
        "state/.progress-usage",
        r#"{"Err":"no calibration: prw-dev run usage --calibrate <week %> ..."}"#,
    );
    let u = read(&t);
    assert_eq!(
        u.line.as_ref().unwrap_err(),
        "no calibration: prw-dev run usage --calibrate <week %> ...",
        "the reason comes through the file"
    );
}

#[test]
fn budget_mode_from_mode_and_from_an_old_budget_40() {
    let t = Tools::new("modes");
    gate(
        &t,
        r#"{"mode": "budget", "budget": 40, "points": 3, "gap": 2, "resume": false}"#,
    );
    let u = read(&t);
    assert_eq!(
        (
            u.gate.mode,
            u.budget(),
            u.gate.points,
            u.gate.gap,
            u.gate.resume
        ),
        (Mode::Budget, Some(40.0), 3.0, 2.0, false)
    );
    // an older file with only "budget": 40 reads budget too; the other older words
    for (text, mode) in [
        (r#"{"budget": 40}"#, Mode::Budget),
        (r#"{"on": true}"#, Mode::Calendar),
        (r#"{"on": false}"#, Mode::Whole),
        (r#"{"on": false, "keep": 15}"#, Mode::Share),
        (
            r#"{"on": false, "keep": 15, "keep_on": false}"#,
            Mode::Whole,
        ),
        (r#"{"mode": "auto-daily", "on": false}"#, Mode::AutoDaily),
    ] {
        gate(&t, text);
        assert_eq!(read(&t).gate.mode, mode, "{text}");
    }
    // no file: the defaults, and the calendar
    std::fs::remove_file(t.path().join("state/gate.json")).unwrap();
    let u = read(&t);
    assert_eq!(u.gate, prw_dev::reader::gaterule::Gate::default());
    assert_eq!(
        (
            u.gate.mode,
            u.gate.points,
            u.gate.gap,
            u.gate.budget,
            u.gate.keep_day,
            u.gate.free_hour
        ),
        (Mode::Calendar, 0.0, 5.0, 40.0, 8.0, 17.0)
    );
    // numbers are kept in their range
    gate(
        &t,
        r#"{"mode": "auto", "corner": 4, "free_day": 9, "free_hour": 30, "start": 250}"#,
    );
    let g = read(&t).gate;
    assert_eq!(
        (g.corner, g.free_day, g.free_hour, g.start),
        (1.0, 7.0, 23.0, 100.0)
    );
}

#[test]
fn a_points_string_is_red() {
    let t = Tools::new("badgate");
    gate(&t, r#"{"mode": "calendar", "points": "x", "keep": null}"#);
    let u = read(&t);
    assert_eq!(u.gate.points, 0.0, "its default, not the string");
    assert_eq!(
        u.gate.bad["points"],
        r#"state/gate.json: "points" is "x", not a number"#
    );
    assert!(u.gate.bad.contains_key("keep"));
    assert!(
        u.unread()
            .contains(&r#"Usage: state/gate.json: "points" is "x", not a number"#.to_string()),
        "{:?}",
        u.unread()
    );
    // a mode it does not know is said, and an older file's words decide
    gate(&t, r#"{"mode": "banana", "budget": 40}"#);
    let u = read(&t);
    assert_eq!(u.gate.mode, Mode::Budget);
    assert!(
        u.gate.bad["mode"].contains("\"banana\""),
        "{:?}",
        u.gate.bad
    );
    // a file that is no JSON
    gate(&t, "{ not json");
    let u = read(&t);
    assert!(
        u.gate.bad["gate.json"].starts_with("state/gate.json is not JSON"),
        "{:?}",
        u.gate.bad
    );
    assert_eq!(u.gate.mode, Mode::Calendar, "the defaults");
}

#[test]
fn a_gate_held_reset_ahead_holds() {
    let t = Tools::new("held");
    assert!(read(&t).held.is_none(), "no file");
    t.file("state/gate-held.json", r#"{"week_reset": "2026-11-02T07:00:00", "goes_on": "", "next_look": "2026-10-29T06:00:00"}"#);
    assert!(read(&t).held.is_some(), "a wait of this week");
    t.file("state/gate-held.json", r#"{"week_reset": "2026-10-26T07:00:00", "goes_on": "", "next_look": "2026-10-29T06:00:00"}"#);
    assert!(read(&t).held.is_none(), "a reset gone");
}

#[test]
fn a_gate_held_past_its_next_look_holds_nothing() {
    let t = Tools::new("held-stale");
    let at = |look: &str| {
        format!(
            r#"{{"week_reset": "2026-11-02T07:00:00", "goes_on": "2026-10-29T17:30:00", "next_look": "{look}"}}"#
        )
    };
    t.file("state/gate-held.json", &at("2026-10-29T05:55:00")); // three minutes ago
    assert!(
        read(&t).held.is_none(),
        "nobody looked again: not known to hold"
    );
    t.file("state/gate-held.json", &at("2026-10-29T05:57:30")); // a minute ago: within two minutes
    let pause = read(&t).held.expect("still held");
    assert_eq!(pause.until, "17:30");
}

#[test]
fn the_calibration_gives_units_and_the_pace_line() {
    let t = Tools::new("calibration");
    let u = read(&t);
    assert_eq!(
        (u.week_unit, u.window_unit, u.pace_line),
        (None, None, None),
        "not calibrated"
    );
    calibrated(&t);
    let line = PaceLine {
        from: "2026-10-26T07:00:00".into(),
        to: "2026-11-02T07:00:00".into(),
        now: "2026-10-29T05:58:44".into(),
    };
    let u = read(&t);
    assert_eq!(
        (u.week_unit, u.window_unit),
        (Some(2.5), None),
        "a window unit of 0 is none"
    );
    assert_eq!(u.pace_line, Some(line.clone()));
    assert_eq!(u.week_from(), Some(at("2026-10-26 07:00").as_second()));
    // a reset moved on in whole weeks is the same week
    for reset in ["2026-10-26T07:00:00", "2026-11-09T07:00:00"] {
        t.file(
            "usage/usage-calibration.json",
            &json!({"week_per_pct": 2500000, "week_reset": reset}).to_string(),
        );
        assert_eq!(read(&t).pace_line, Some(line.clone()), "{reset}");
    }
}

#[test]
fn a_refill_file_never_moves_the_pace_line_start() {
    let t = Tools::new("refill");
    calibrated(&t);
    let from = |t: &Tools| read(t).pace_line.unwrap().from;
    t.file(
        "state/usage-refill.json",
        r#"{"at": "2026-10-28T10:00:00", "week_reset": "2026-11-02T07:30:00"}"#,
    );
    assert_eq!(
        from(&t),
        "2026-10-26T07:00:00",
        "the old form, a refill in this week"
    );
    t.file("state/usage-refill.json", r#"{"week_reset": "2026-11-02T07:00:00", "falls": [{"at": "2026-10-28T10:00:00", "before": 80.0, "after": 32.0}]}"#);
    assert_eq!(from(&t), "2026-10-26T07:00:00", "a fall in this week");
}

#[test]
fn pieces_of_another_week_are_not_used() {
    let t = Tools::new("pieces");
    calibrated(&t);
    gate(&t, r#"{"mode": "auto-daily"}"#);
    let file = |reset: &str, start: &str| {
        let piece = json!({"at": "2026-10-26T07:00:00+02:00", "y0": 1.5, "per_sec": 0.00005});
        t.file("state/gate-pieces.json", &json!({"week_reset": reset, "start": start, "pieces": [piece, {"at": "x", "y0": 0, "per_sec": 1}]}).to_string());
    };
    file("2026-11-02T07:00:00", "2026-10-26T07:00:00");
    let pieces = read(&t).pieces;
    assert_eq!(pieces.len(), 1, "the piece with no time is left out");
    assert_eq!(
        (pieces[0].at.as_str(), pieces[0].y0),
        ("2026-10-26T07:00:00+02:00", 1.5)
    );
    assert!(
        (pieces[0].per_day - 4.32).abs() < 1e-9,
        "a slope in % a day: {}",
        pieces[0].per_day
    );
    file("2026-11-09T07:00:00", "2026-10-26T07:00:00");
    assert!(read(&t).pieces.is_empty(), "another week");
    file("2026-11-02T07:00:00", "2026-10-28T10:00:00");
    assert_eq!(
        read(&t).pieces.len(),
        1,
        "the start an older file names is not read"
    );
    file("2026-11-02T07:00:00", "2026-10-26T07:00:00");
    gate(&t, r#"{"mode": "auto"}"#);
    assert!(read(&t).pieces.is_empty(), "only auto (daily) keeps pieces");
}

#[test]
fn the_share_kept_comes_from_the_mode_the_work_days_left_and_the_learned_day() {
    let t = Tools::new("keep");
    calibrated(&t);
    t.file("state/.progress-usage", &daily());
    gate(&t, r#"{"mode": "share", "keep": 12.5, "keep_day": 8}"#);
    assert_eq!(read(&t).keep, Some(12.5));
    // Thu morning with a Monday reset: Thu and Fri are left, 8 % each
    gate(&t, r#"{"mode": "workdays", "keep_day": 8}"#);
    assert_eq!(read(&t).keep, Some(16.0));
    // after the end of the day (18:00 until it is learned) only Fri is left
    assert_eq!(read_at(&t, "2026-10-29 18:30").keep, Some(8.0));
    t.file(
        "usage/usage-workday.json",
        r#"{"day": 13.2, "weekend": 4.0, "end": 20.5}"#,
    );
    assert_eq!(
        read_at(&t, "2026-10-29 18:30").keep,
        Some(16.0),
        "the learned end of the day"
    );
    assert_eq!(
        (read(&t).day_end, read(&t).auto_day),
        (Some(20.5), Some(13.2)),
        "the learned day, in any choice"
    );
    // auto (daily): the day the line says, else the learned one, else 8
    gate(&t, r#"{"mode": "auto-daily"}"#);
    // Thu and Fri 7.5 %, Sat and Sun 4 %
    assert_eq!((read(&t).auto_day, read(&t).keep), (Some(7.5), Some(23.0)));
    gate(&t, r#"{"mode": "whole"}"#);
    assert_eq!(read(&t).keep, None);
    // with no calibration the work days left are not known: no share kept, not 0
    std::fs::remove_file(t.path().join("usage/usage-calibration.json")).unwrap();
    gate(&t, r#"{"mode": "workdays"}"#);
    assert_eq!(read(&t).keep, None);
}

#[test]
fn a_series_with_6_day_names_is_red() {
    let t = Tools::new("series");
    let series = |days: Value| json!({"points": [[0, 0], [1, 2]], "opens": 92.86, "falls": [{"x": 30, "before": 80, "after": 32, "estimate": true}], "days": days, "start": "2026-10-26T05:00:00+00:00", "builds": [[0, 0]], "prwatch": 3});
    let week = json!(["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"]);
    assert_eq!(read(&t).series, Ok(None), "not there: not an error");
    t.file("state/.progress-series", &series(week.clone()).to_string());
    let u = read(&t);
    let s = u.series().expect("a good series");
    assert_eq!(
        (
            s.points.len(),
            s.falls.len(),
            s.opens,
            s.days.len(),
            s.builds.len(),
            s.prwatch.len()
        ),
        (2, 1, 92.86, 7, 1, 0),
        "PR Watch's use as one number (an older usage) is none"
    );
    assert!(u.unread().iter().all(|l| !l.contains("series")));
    t.file(
        "state/.progress-series",
        &series(json!(["Mon", "Tue", "Wed", "Thu", "Fri", "Sat"])).to_string(),
    );
    let u = read(&t);
    assert_eq!(
        u.series,
        Err("state/.progress-series: 6 day names, not 7".to_string())
    );
    assert!(
        u.unread()
            .contains(&"Usage: state/.progress-series: 6 day names, not 7".to_string()),
        "{:?}",
        u.unread()
    );
    for (text, why) in [
        ("{ not json", "is not JSON"),
        (r#"{"points": [], "opens": 1, "days": []}"#, "no points"),
        (
            r#"{"points": [[0,0]], "opens": "x"}"#,
            "opens is not a number",
        ),
    ] {
        t.file("state/.progress-series", text);
        let err = read(&t).series.unwrap_err();
        assert!(err.contains(why), "{text}: {err}");
    }
}
