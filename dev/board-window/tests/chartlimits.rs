use jiff::tz::TimeZone;
use prw_dev::chart::Chart;
use prw_dev::cmds::usage::chatroom::ChatRoom;
use prw_dev::curve::{pause_y, shape_of};
use prw_dev::gatewords::GateWords;
use prw_dev::limitmarks::LimitMarks;
use prw_dev::limits::Limits;
use prw_dev::reader::gaterule::{Mode, MODES};
use prw_dev::reader::usage::Usage;
use prw_dev::snapshot::Snapshot;
use prw_dev::weekchart::WeekChart;
use serde_json::{json, Value};

fn list(v: &Value) -> &[Value] {
    Snapshot::list(v)
}

fn point(v: &Value) -> Option<[f64; 2]> {
    Snapshot::point(v)
}

fn points(v: &Value) -> Vec<[f64; 2]> {
    Snapshot::points(v)
}

fn tz() -> TimeZone {
    TimeZone::get("Europe/Athens").expect("the zone")
}

fn read(mode: Mode) -> (Value, Usage) {
    let mut read: Value = serde_json::from_str(include_str!("../fixtures/usage.json")).unwrap();
    let mut u: Usage = serde_json::from_value(read["usage"].clone()).unwrap();
    let g = &mut u.gate;
    (g.mode, g.points, g.gap, g.pause_start, g.corner) = (mode, 10.0, 2.0, 2.0, 1.0);
    g.keep_day = 8.0;
    u.keep = (mode == Mode::Workdays).then_some(10.0);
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
        assert_eq!(has(&l["quiet"]), calendar, "{name}: quiet");
        let steps = mode == Mode::Workdays;
        assert_eq!(!chart["steps"].is_null(), steps, "{name}: steps");
        assert!(!chart["week_line"].is_null(), "{name}: the week's line");
    }
}

#[test]
fn the_weeks_line_runs_from_the_week_used_to_100_at_the_reset() {
    let (read, u) = read(Mode::Calendar);
    let line = points(&read["usage"]["chart"]["week_line"]);
    let used = u.used().expect("a week read");
    assert_eq!(line.len(), 3, "now, the next day start, the reset");
    assert!(
        line[0][0] > 0.0 && line[0][0] < 100.0 && (line[0][1] - used).abs() < 1e-9,
        "it starts at the week used now: {:?}",
        line[0]
    );
    assert_eq!(line[2], [100.0, 100.0], "it ends at 100 % at the reset");
}

#[test]
fn the_week_line_shows_in_calendar_and_workdays() {
    let ms = |text: &str| {
        let day: jiff::civil::DateTime = text.parse().unwrap();
        day.to_zoned(tz()).unwrap().timestamp().as_millisecond()
    };
    for mode in [Mode::Calendar, Mode::Workdays] {
        let (read, u) = read(mode);
        let chart = &read["usage"]["chart"];
        let line = points(&chart["week_line"]);
        assert_eq!(line.len(), 3, "{mode:?}: the week's line");
        let pace = u.pace_line.as_ref().expect("a pace line");
        let (_, _, room) = ChatRoom::room(u.used().unwrap(), ms(&pace.now), ms(&pace.to), &tz());
        assert!(
            (line[1][1] - line[0][1] - room).abs() < 1e-9,
            "{mode:?}: the room at the tick: {} against {room}",
            line[1][1] - line[0][1]
        );
        let words = chart["week_room"]["words"].as_str().unwrap_or_default();
        assert!(
            words.starts_with(&format!("{room:.1} % until ")),
            "{mode:?}: {words}"
        );
    }
}

#[test]
fn the_legend_names_the_weeks_line_in_every_mode() {
    for mode in MODES {
        let names: Vec<_> = WeekChart::legend(&read(mode).1, &prw_ui::theme::SPRING_NIGHT)
            .into_iter()
            .map(|s| s.name)
            .collect();
        assert!(
            names.contains(&"Pace to reset".to_string())
                && !names.contains(&"Week's line".to_string())
                && !names.contains(&"Builds' line".to_string()),
            "{mode:?}: {names:?}"
        );
    }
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
    let (sh, from) = (shape_of(&u.gate, 0), 0.0);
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
        Limits::limits(&u, &json!(null), None, &tz())["ring"].is_null(),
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
        let (_, mut u) = read(Mode::Calendar);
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
    let (read0, mut u) = read(Mode::Calendar);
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

#[test]
fn following_the_line_draws_one_weeks_line_and_legend_entry() {
    let (mut read, mut u) = read(Mode::Calendar);
    u.gate.follow_line = true;
    u.follow = Some([20.0, 10.0]);
    let used = u.used().expect("a week read");
    read["usage"] = json!(u);
    Chart::fill_in(&mut read, &tz());
    let u: Usage = serde_json::from_value(read["usage"].clone()).unwrap();
    let line = points(&read["usage"]["chart"]["week_line"]);
    let now_x = u.series().unwrap().points.last().unwrap()[0];
    assert!(
        (line[0][0] - now_x).abs() < 0.2 && (line[0][1] - used).abs() < 1e-6,
        "week_line starts at (now, used_now) even with follow_line=true: {line:?}"
    );
    assert!(!read["usage"]["chart"]["limits"]["pause"].is_null());
    let names: Vec<_> = WeekChart::legend(&u, &prw_ui::theme::SPRING_NIGHT)
        .into_iter()
        .map(|s| s.name)
        .collect();
    for expected in [
        "Daily budget",
        "Pace to reset",
        "Builds stop",
        "Estimated usage",
    ] {
        assert_eq!(
            names.iter().filter(|n| *n == expected).count(),
            1,
            "{expected} in {names:?}"
        );
    }
    assert!(
        !names.iter().any(|n| n == "The week allows"),
        "The week allows must be absent: {names:?}"
    );
}

#[test]
fn follow_line_draws_pause_and_go_on_from_day_start() {
    let (mut read, mut u) = read(Mode::Calendar);
    u.gate.follow_line = true;
    u.follow = Some([20.0, 10.0]);
    read["usage"] = json!(u);
    Chart::fill_in(&mut read, &tz());
    let u: Usage = serde_json::from_value(read["usage"].clone()).unwrap();
    let pause = points(&read["usage"]["chart"]["limits"]["pause"]);
    let go_on = points(&read["usage"]["chart"]["limits"]["go_on"]);
    let opens = u.series().unwrap().opens;
    assert!(!pause.is_empty(), "pause line present");
    assert!(!go_on.is_empty(), "go_on line present");
    assert!(
        (pause[0][0] - 20.0).abs() < 1e-6 && (pause[0][1] - 10.0).abs() < 1e-6,
        "starts at [20, 10]: {:?}",
        pause[0]
    );
    let pause_at_60 = pause
        .iter()
        .min_by(|a, b| (a[0] - 60.0).abs().total_cmp(&(b[0] - 60.0).abs()))
        .unwrap()[1];
    assert!(
        (pause_at_60 - 55.0).abs() < 0.1,
        "pause at x = 60 is 55 %: {pause_at_60}"
    );
    let go_on_at_60 = go_on
        .iter()
        .min_by(|a, b| (a[0] - 60.0).abs().total_cmp(&(b[0] - 60.0).abs()))
        .unwrap()[1];
    assert!(
        (go_on_at_60 - 53.0).abs() < 0.1,
        "go_on at x = 60 is 53 %: {go_on_at_60}"
    );
    assert!(
        pause.last().unwrap()[0] <= opens + 1e-6,
        "pause does not pass opens"
    );
    assert!(
        go_on.last().unwrap()[0] <= opens + 1e-6,
        "go_on does not pass opens"
    );

    let names: Vec<_> = WeekChart::legend(&u, &prw_ui::theme::SPRING_NIGHT)
        .into_iter()
        .map(|s| s.name)
        .collect();
    assert_eq!(
        names.iter().filter(|n| *n == "Pause").count(),
        1,
        "Pause once in legend: {names:?}"
    );
    let tags = LimitMarks::tags(&u, &prw_ui::theme::SPRING_NIGHT);
    let pause_tag = tags
        .iter()
        .find(|t| t.words.starts_with("Pause "))
        .expect("Pause tag");
    let expected_num = format!("{:.0}\u{a0}%", pause_tag.y);
    let gate_words = GateWords::paused(&u, &tz());
    assert!(
        gate_words.contains(&expected_num),
        "tag {:?} matches GateWords::paused {gate_words:?}",
        pause_tag.words
    );
    let today = list(&read["usage"]["chart"]["days"])
        .iter()
        .find(|d| d["today"] == json!(true))
        .expect("today");
    assert!(
        !points(&today["pause"]).is_empty(),
        "today's day has pause line"
    );
}

#[test]
fn follow_line_with_no_reading_leaves_pause_and_go_on_null() {
    let (mut read, mut u) = read(Mode::Calendar);
    u.gate.follow_line = true;
    u.follow = None;
    read["usage"] = json!(u);
    Chart::fill_in(&mut read, &tz());
    assert!(read["usage"]["chart"]["limits"]["pause"].is_null());
    assert!(read["usage"]["chart"]["limits"]["go_on"].is_null());
}

#[test]
fn hover_pause_row_matches_follow_mode() {
    let (mut read_on, mut u_on) = read(Mode::Calendar);
    u_on.gate.follow_line = true;
    u_on.follow = Some([20.0, 10.0]);
    read_on["usage"] = json!(u_on);
    Chart::fill_in(&mut read_on, &tz());
    let u_on: Usage = serde_json::from_value(read_on["usage"].clone()).unwrap();
    let rows_on = WeekChart::limit_rows(&u_on, 60.0, &prw_ui::theme::SPRING_NIGHT);
    let pause_on = rows_on
        .iter()
        .find(|(name, _, _)| *name == "Pause")
        .expect("Pause row in follow mode");
    assert!(
        !pause_on.1.contains("Ahead at most"),
        "follow on: {}",
        pause_on.1
    );

    let (_, u_off) = read(Mode::Calendar);
    let rows_off = WeekChart::limit_rows(&u_off, 60.0, &prw_ui::theme::SPRING_NIGHT);
    let pause_off = rows_off
        .iter()
        .find(|(name, _, _)| *name == "Pause")
        .expect("Pause row with follow off");
    assert!(
        pause_off.1.contains("Ahead at most"),
        "follow off: {}",
        pause_off.1
    );
}

#[test]
fn follow_off_keeps_staircase_allowed_and_legend_entries() {
    let (read, u) = read(Mode::Workdays);
    let line = points(&read["usage"]["chart"]["week_line"]);
    assert!(!line.is_empty(), "week_line present");
    assert!(!WeekChart::staircase(&u).is_empty(), "staircase present");
    assert_eq!(
        prw_ui::weekchart::WeekChart::daily_ladder().len(),
        14,
        "daily_ladder present"
    );
    let names: Vec<_> = WeekChart::legend(&u, &prw_ui::theme::SPRING_NIGHT)
        .into_iter()
        .map(|s| s.name)
        .collect();
    for name in ["Daily budget", "Pace to reset", "Builds stop"] {
        assert_eq!(names.iter().filter(|n| *n == name).count(), 1, "{names:?}");
    }
    assert!(
        !names.iter().any(|n| n == "The week allows"),
        "The week allows must be absent: {names:?}"
    );
}

#[test]
fn estimated_usage_legend_shows_only_when_zig_present() {
    let (_, mut u) = read(Mode::Calendar);
    let names_with: Vec<_> = WeekChart::legend(&u, &prw_ui::theme::SPRING_NIGHT)
        .into_iter()
        .map(|s| s.name)
        .collect();
    assert!(
        names_with.contains(&"Estimated usage".to_string()),
        "{names_with:?}"
    );
    let swatches = WeekChart::legend(&u, &prw_ui::theme::SPRING_NIGHT);
    let week_used = swatches.iter().find(|s| s.name == "Week used");
    let used = swatches.iter().find(|s| s.name == "Estimated usage");
    assert_eq!(
        used.map(|s| s.colour),
        week_used.map(|s| s.colour),
        "the key matches Week used"
    );
    u.chart["zig"] = json!([]);
    let names_without: Vec<_> = WeekChart::legend(&u, &prw_ui::theme::SPRING_NIGHT)
        .into_iter()
        .map(|s| s.name)
        .collect();
    assert!(
        !names_without.contains(&"Estimated usage".to_string()),
        "{names_without:?}"
    );
}

#[test]
fn follow_line_keeps_pause_anchor_at_day_start_while_pace_starts_at_now() {
    let (mut read, mut u) = read(Mode::Calendar);
    u.gate.follow_line = true;
    let pace = u.pace_line.clone().unwrap();
    let from = pace
        .from
        .parse::<jiff::civil::DateTime>()
        .unwrap()
        .to_zoned(tz())
        .unwrap()
        .timestamp()
        .as_second();
    let to = pace
        .to
        .parse::<jiff::civil::DateTime>()
        .unwrap()
        .to_zoned(tz())
        .unwrap()
        .timestamp()
        .as_second();
    let now_dt: jiff::civil::DateTime = pace.now.parse().unwrap();
    let now_z = now_dt.to_zoned(tz()).unwrap();
    let paced = u.clone().paced(Some((from, to)), &now_z);
    let [anchor_x, anchor_y] = paced.follow.expect("anchor set at day start");
    let used = paced.used().expect("used");

    read["usage"] = json!(paced);
    Chart::fill_in(&mut read, &tz());
    let drawn_line = points(&read["usage"]["chart"]["week_line"]);
    assert!(
        (drawn_line[0][1] - used).abs() < 1e-6 && drawn_line[0][0] > anchor_x,
        "Pace to reset starts at (now, used_now) after anchor ({anchor_x}, {anchor_y}): {drawn_line:?}"
    );
    assert_eq!(drawn_line[2], [100.0, 100.0]);
}

#[test]
fn the_day_chart_lifts_pause_go_on_and_zig_with_spend_now() {
    let (mut read0, mut u) = read(Mode::Calendar);
    u.gate.points = 1.0;
    u.gate.gap = 0.5;
    read0["usage"] = json!(u);
    Chart::fill_in(&mut read0, &tz());
    let u: Usage = serde_json::from_value(read0["usage"].clone()).unwrap();
    let today_of = |r: &Value| {
        list(&r["usage"]["chart"]["days"])
            .iter()
            .find(|d| d["today"] == json!(true))
            .cloned()
            .expect("today")
    };
    let day0 = today_of(&read0);
    let pause0 = points(&day0["pause"]);
    let go0 = points(&day0["go_on"]);
    assert!(!pause0.is_empty(), "baseline day pause line");
    assert!(!go0.is_empty(), "baseline day go_on line");

    let mut u_with = u.clone();
    u_with.gate.spend = 4.0;
    u_with.gate.spend_until = "tools".into();
    let mut with = read0.clone();
    with["usage"] = json!(u_with);
    with["queues"]["tools"] = json!({
        "rows": [{"n": 1, "id": "item-1", "title": "Item 1", "cost": 1.0}],
        "bad": []
    });
    Chart::fill_in(&mut with, &tz());
    let day1 = today_of(&with);
    let pause1 = points(&day1["pause"]);
    let go1 = points(&day1["go_on"]);
    let base = day1["base"].as_f64().unwrap();
    let now_x = u.series().unwrap().points.last().unwrap()[0];
    let p0 = pause0
        .iter()
        .find(|p| p[0] >= now_x)
        .copied()
        .expect("baseline pause point at or after now");
    let p1 = pause1
        .iter()
        .find(|p| (p[0] - p0[0]).abs() < 1e-6)
        .copied()
        .expect("matching pause x");
    let expected_p = (p0[1] + 4.0).min(100.0 - base);
    assert!(
        (p1[1] - expected_p).abs() < 0.2,
        "day pause lifted: base={} got={} expected={}",
        p0[1],
        p1[1],
        expected_p
    );
    let g0 = go0
        .iter()
        .find(|p| p[0] >= now_x)
        .copied()
        .expect("baseline go_on point at or after now");
    let g1 = go1
        .iter()
        .find(|p| (p[0] - g0[0]).abs() < 1e-6)
        .copied()
        .expect("matching go_on x");
    let expected_g = (g0[1] + 4.0).min(100.0 - base);
    assert!(
        (g1[1] - expected_g).abs() < 0.2,
        "day go_on lifted: base={} got={} expected={}",
        g0[1],
        g1[1],
        expected_g
    );
    let zig0 = points(&day0["zig"]);
    let zig1 = points(&day1["zig"]);
    assert_ne!(zig0, zig1, "day zig reflects lifted pause line");
}

#[test]
fn the_legend_leaves_out_the_pace_to_reset_a_week_does_not_draw() {
    let (_, mut u) = read(Mode::Calendar);
    u.chart["week_line"] = json!([]);
    let names: Vec<_> = WeekChart::legend(&u, &prw_ui::theme::SPRING_NIGHT)
        .into_iter()
        .map(|s| s.name)
        .collect();
    assert!(!names.iter().any(|n| n == "Pace to reset"), "{names:?}");
}
