// The picked mode draws only its own limits (src/limits.rs, usage.chart.limits) on the Week chart and the Day view: the
// pause and go-on lines in the calendar only, the quiet hours in calendar, budget and rate, the free moment in auto.
// Each of the eight modes on fixtures/usage.json with today's gate.json numbers.
use jiff::tz::TimeZone;
use prw_dev::chart::Chart;
use prw_dev::curve::{pause_y, shape_of};
use prw_dev::limits::Limits;
use prw_dev::read::{list, point, points};
use prw_dev::reader::gaterule::{Mode, MODES};
use prw_dev::reader::usage::Usage;
use prw_dev::weekchart::WeekChart;
use serde_json::{json, Value};

fn tz() -> TimeZone {
    TimeZone::get("Europe/Chisinau").expect("the zone")
}

/// The fixture's read with `mode` picked and today's gate.json numbers, its chart made
fn read(mode: Mode) -> (Value, Usage) {
    let mut read: Value = serde_json::from_str(include_str!("../fixtures/usage.json")).unwrap();
    let mut u: Usage = serde_json::from_value(read["usage"].clone()).unwrap();
    let g = &mut u.gate;
    (g.mode, g.points, g.gap, g.pause_start, g.corner) = (mode, 10.0, 2.0, 2.0, 1.0);
    (g.keep, g.keep_day, g.budget, g.rate, g.start) = (10.0, 8.0, 40.0, 5.0, 5.0);
    (g.under, g.free_day, g.free_hour) = (10.0, 5.0, 17.0);
    u.keep = matches!(mode, Mode::Workdays | Mode::Share | Mode::AutoDaily).then_some(10.0); // the read keeps a share in these
    read["usage"] = json!(u);
    Chart::fill_in(&mut read, &tz());
    let u: Usage = serde_json::from_value(read["usage"].clone()).unwrap();
    (read, u)
}

#[test]
fn each_mode_has_only_its_own_limits() {
    for mode in MODES {
        let (read, _) = read(mode);
        let (chart, name) = (&read["usage"]["chart"], mode.key());
        let l = &chart["limits"];
        let has = |v: &Value| !v.is_null();
        let calendar = mode == Mode::Calendar;
        assert_eq!(
            (has(&l["pause"]), has(&l["go_on"])),
            (calendar, calendar),
            "{name}: pause and go on"
        );
        let quiet = matches!(mode, Mode::Calendar | Mode::Budget | Mode::Rate);
        assert_eq!(has(&l["quiet"]), quiet, "{name}: quiet");
        assert_eq!(has(&l["free"]), mode == Mode::Auto, "{name}: free");
        let steps = matches!(mode, Mode::Workdays | Mode::Share | Mode::AutoDaily);
        assert_eq!(!chart["steps"].is_null(), steps, "{name}: steps");
        let plan = matches!(
            mode,
            Mode::Budget | Mode::Rate | Mode::Auto | Mode::AutoDaily
        );
        assert_eq!(
            !list(&chart["plan"]["line"]).is_empty(),
            plan,
            "{name}: the builds' line"
        );
        assert_eq!(
            !chart["week_line"].is_null(),
            mode == Mode::Line,
            "{name}: the week's line"
        );
    }
}

#[test]
fn the_weeks_line_runs_from_the_week_used_to_100_at_the_reset() {
    let (read, u) = read(Mode::Line);
    let line = points(&read["usage"]["chart"]["week_line"]);
    let used = u.used().expect("a week read");
    assert_eq!(line.len(), 2);
    assert!(
        line[0][0] > 0.0 && line[0][0] < 100.0 && (line[0][1] - used).abs() < 1e-9,
        "it starts at the week used now: {:?}",
        line[0]
    );
    assert_eq!(line[1], [100.0, 100.0], "it ends at 100 % at the reset");
}

#[test]
fn the_legend_names_the_weeks_line_and_drops_builds_stop() {
    let names = |mode| {
        WeekChart::legend(&read(mode).1)
            .into_iter()
            .map(|s| s.name)
            .collect::<Vec<_>>()
    };
    let (line, rate) = (names(Mode::Line), names(Mode::Rate));
    assert!(
        line.contains(&"Week's line".to_string())
            && !line.contains(&"Builds' line".to_string())
            && !line.contains(&"Builds stop".to_string()),
        "{line:?}"
    );
    assert!(
        rate.contains(&"Builds' line".to_string()) && rate.contains(&"Builds stop".to_string()),
        "{rate:?}"
    );
}

#[test]
fn calendar_dotted_line_ends_at_100_at_runs_out() {
    let (read, u) = read(Mode::Calendar);
    let chart = &read["usage"]["chart"];
    let zig = points(&chart["zig"]);
    assert!(
        zig.iter().all(|p| p[1] <= 100.0 + 1e-9),
        "no point over 100"
    );
    if let Some(out) = chart["out"].as_f64() {
        assert_eq!(
            zig.last().copied(),
            Some([out, 100.0]),
            "it ends where the week runs out"
        );
    }
    assert_eq!(Limits::top(&u), 104.0);
    let (sh, from) = (shape_of(&u.gate), 0.0);
    for key in ["pause", "go_on"] {
        let drop = if key == "pause" { 0.0 } else { 2.0 };
        let path = points(&chart["limits"][key]);
        let at = path
            .iter()
            .find(|p| (p[0] - 50.0).abs() < 0.05)
            .expect("a point near 50");
        assert!(
            (at[1] - pause_y(&sh, from, at[0], drop)).abs() < 1e-9,
            "{key} at {}",
            at[0]
        );
        assert!(path.iter().all(|p| p[1] <= 100.0));
    }
    assert!(
        Limits::limits(&u, &json!(null), &tz())["ring"].is_null(),
        "no room, no ring"
    );
}

#[test]
fn the_day_has_the_week_s_pause_line_cut_to_it() {
    let (read, _) = read(Mode::Calendar);
    let chart = &read["usage"]["chart"];
    let day = list(&chart["days"])
        .iter()
        .find(|d| d["today"] == json!(true))
        .expect("today");
    let (from, to, base) = (
        day["from"].as_f64().unwrap(),
        day["to"].as_f64().unwrap(),
        day["base"].as_f64().unwrap(),
    );
    let week = points(&chart["limits"]["pause"]);
    let cut = points(&day["pause"]);
    assert!(!cut.is_empty(), "today's pause line");
    assert!(
        cut.iter().all(|p| p[0] >= from - 1e-9 && p[0] <= to + 1e-9),
        "inside the day"
    );
    let mid = cut[cut.len() / 2];
    let whole = week
        .iter()
        .min_by(|a, b| (a[0] - mid[0]).abs().total_cmp(&(b[0] - mid[0]).abs()))
        .unwrap();
    assert!(
        (mid[1] - (whole[1] - base)).abs() < 0.1,
        "lowered by the day's base {base}"
    );
    assert!(point(&day["go_on"][0]).is_some());
}

#[test]
fn the_top_is_the_monthly_cap_until_the_spend_passes_it() {
    let top = |high: f64| {
        let (_, mut u) = read(Mode::Line);
        let mut s = u.series().cloned().unwrap_or_default();
        s.points = vec![[0.0, 50.0]];
        (s.extra, s.extra_cap) = (vec![[10.0, 100.0], [20.0, high]], Some(50.0));
        u.series = Ok(Some(s));
        Limits::top(&u)
    };
    assert_eq!(top(190.0), 200.0, "90 % spent: the top stays the cap");
    assert_eq!(top(200.0), 200.0, "all of it spent");
    assert_eq!(top(220.0), 220.0, "past the cap: the highest point");
}

#[test]
fn the_day_draws_the_extra_line_cut_to_it() {
    let (read0, mut u) = read(Mode::Line);
    let days = |r: &Value| list(&r["usage"]["chart"]["days"]).to_vec();
    let today = days(&read0)
        .into_iter()
        .find(|d| d["today"] == json!(true))
        .expect("today");
    let from = today["from"].as_f64().unwrap();
    let mut s = u.series().cloned().unwrap_or_default();
    let now_x = s.points.last().expect("points")[0];
    s.extra = vec![
        [from + 1.0, 100.0],
        [from + 2.0, 100.0],
        [from + 2.0, 130.0],
        [now_x, 130.0],
    ];
    u.series = Ok(Some(s.clone()));
    let mut with = read0.clone();
    with["usage"] = json!(u);
    Chart::fill_in(&mut with, &tz());
    let day = days(&with)
        .into_iter()
        .find(|d| d["today"] == json!(true))
        .expect("today");
    let (from, to, base) = (
        day["from"].as_f64().unwrap(),
        day["to"].as_f64().unwrap(),
        day["base"].as_f64().unwrap(),
    );
    let extra = points(&day["extra"]);
    assert!(!extra.is_empty(), "today's extra line");
    assert!(
        extra
            .iter()
            .all(|p| p[0] >= from - 1e-9 && p[0] <= to + 1e-9),
        "inside the day"
    );
    assert!((extra[0][1] - (100.0 - base)).abs() < 1e-6, "first y");
    assert!(
        (extra.last().unwrap()[1] - (130.0 - base)).abs() < 1e-6,
        "last y"
    );
    assert!(
        day["high"].as_f64().unwrap() >= 130.0 - base,
        "the axis reaches the extra"
    );
    for d in days(&with)
        .iter()
        .filter(|d| d["today"] == json!(false) && d["to"].as_f64().unwrap() < from + 1.0)
    {
        assert!(points(&d["extra"]).is_empty(), "a day before it has none");
    }
    s.extra = vec![];
    u.series = Ok(Some(s));
    let mut without = read0;
    without["usage"] = json!(u);
    Chart::fill_in(&mut without, &tz());
    let day = days(&without)
        .into_iter()
        .find(|d| d["today"] == json!(true))
        .expect("today");
    assert!(points(&day["extra"]).is_empty(), "no extra in the week");
}
