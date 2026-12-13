use crate::common;
use common::{at, Tools};
use jiff::tz::TimeZone;
use prw_dev::cmds::usage::figures::Figures;
use prw_dev::reader::gaterule::Mode;
use prw_dev::reader::usage::{self, PaceLine, Usage};
use prw_dev::reader::{Kept, Moment};
use serde_json::{json, Value};

const NOW: &str = "2026-10-29 05:58:44";

fn figures(f: Figures) -> String {
    serde_json::to_string(&Ok::<Figures, String>(f)).unwrap()
}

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

fn daily() -> String {
    figures(Figures {
        window: Some(40.0),
        window_resets: "14:00".into(),
        week: 62.0,
        week_resets: "Mon 02 07:00".into(),
        calendar: Some(55.5),
        pace: "7 points ahead".into(),
        ..Figures::default()
    })
}

fn reserved() -> String {
    figures(Figures {
        reserve: Some(prw_dev::cmds::usage::workday::Reserve {
            per_day: 10.0,
            days_left: 4.7,
            kept: 47.0,
            keep_day: 8.0,
            measured: true,
            end: None,
            pool: false,
        }),
        week: 62.0,
        week_resets: "Mon 02 07:00".into(),
        calendar: Some(55.5),
        ..Figures::default()
    })
}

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
fn a_points_string_is_red() {
    let t = Tools::new("badgate");
    gate(
        &t,
        r#"{"mode": "calendar", "points": "x", "keep_day": null}"#,
    );
    let u = read(&t);
    assert_eq!(u.gate.points, 0.0, "its default, not the string");
    assert_eq!(
        u.gate.bad["points"],
        r#"state/gate.json: "points" is "x", not a number"#
    );
    assert!(u.gate.bad.contains_key("keep_day"));
    assert!(
        u.unread()
            .contains(&r#"Usage: state/gate.json: "points" is "x", not a number"#.to_string()),
        "{:?}",
        u.unread()
    );
    gate(&t, r#"{"mode": "banana", "budget": 40}"#);
    let u = read(&t);
    assert_eq!(u.gate.mode, Mode::Calendar);
    assert!(
        u.gate.bad["mode"].contains("\"banana\""),
        "{:?}",
        u.gate.bad
    );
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
    t.file("state/gate-held.json", &at("2026-10-29T05:55:00"));
    assert!(
        read(&t).held.is_none(),
        "nobody looked again: not known to hold"
    );
    t.file("state/gate-held.json", &at("2026-10-29T05:57:30"));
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
fn the_share_kept_is_the_figures_reserve_in_workdays_only() {
    let t = Tools::new("keep");
    calibrated(&t);
    t.file("state/.progress-usage", &reserved());
    gate(&t, r#"{"mode": "workdays", "keep_day": 8}"#);
    assert_eq!(read(&t).keep, Some(47.0));
    for mode in ["whole", "calendar"] {
        gate(&t, &format!(r#"{{"mode": "{mode}"}}"#));
        assert_eq!(read(&t).keep, None, "{mode}");
    }
    t.file("state/.progress-usage", &daily());
    gate(&t, r#"{"mode": "workdays"}"#);
    assert_eq!(read(&t).keep, None, "figures with no reserve");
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

#[test]
fn a_file_with_no_mode_reads_as_before() {
    let t = Tools::new("modes");
    for (text, mode) in [
        (r#"{"budget": 40}"#, Mode::Calendar),
        (r#"{"on": true}"#, Mode::Calendar),
        (r#"{"on": false}"#, Mode::Whole),
        (r#"{"on": false, "keep": 15}"#, Mode::Workdays),
        (
            r#"{"on": false, "keep": 15, "keep_on": false}"#,
            Mode::Whole,
        ),
    ] {
        gate(&t, text);
        assert_eq!(read(&t).gate.mode, mode, "{text}");
    }
}

#[test]
fn usage_unread_for_hides_off_source_errors() {
    use prw_dev::reader::sources::{Pool, Step, Way};
    use prw_dev::session::masters::Masters;

    let u = Usage {
        line: Err("claude line unread".into()),
        series: Err("claude series unread".into()),
        credit: Err("credit unread".into()),
        gate: prw_dev::reader::gaterule::Gate {
            bad: [("mode".into(), "gate bad".into())].into_iter().collect(),
            ..Default::default()
        },
        ..Usage::default()
    };
    assert_eq!(u.unread_for(Masters::NONE), Vec::<String>::new());
    let agy_only = Masters::NONE.with(Step::Agy(Pool::Gemini, Way::Subscription), true);
    assert_eq!(u.unread_for(agy_only), vec!["Usage: gate bad"]);
    let api_only = Masters::NONE.with(Step::Api, true);
    assert_eq!(u.unread_for(api_only), vec!["Usage: credit unread"]);
    assert_eq!(u.unread().len(), 4);
}
