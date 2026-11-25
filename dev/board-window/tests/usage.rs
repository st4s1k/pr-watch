// The Usage card from the saved read and the chart's numbers the terminal board's model made from it: the gate in auto
// (daily), named so on its dropdown; "Day" over the chart opens the Day view on the day that holds now, which steps to
// the day before and back to the week; a day on the week chart shows who used how much of it, and a click opens it.
// With BOARD_PICTURES=<folder> each test also saves its picture there, at 144 dpi.
mod common;
use common::saved;
use common::{board, card, drawn_from, picture, settle, texts_and_dots, WIDE};

use eframe::egui::{self, accesskit::Role, PointerButton};
use egui_kittest::kittest::{By, NodeT, Queryable};
use egui_kittest::Harness;
use prw_dev::reader::gateheld::GatePause;
use prw_dev::Board;

/// The days the chart offers, from the saved chart: (its first hour in ms, where it starts and ends in % of the week)
fn days() -> Vec<(i64, f64, f64)> {
    saved()["usage"]["chart"]["days"]
        .as_array()
        .unwrap()
        .iter()
        .map(|d| {
            (
                d["start"].as_f64().unwrap() as i64,
                d["from"].as_f64().unwrap(),
                d["to"].as_f64().unwrap(),
            )
        })
        .collect()
}

fn pick(h: &mut Harness<'static, Board>, dropdown: &str, option: &str) {
    h.get_by_label(dropdown).click();
    settle(h);
    h.get_all(By::new().label(option))
        .find(|n| n.accesskit_node().role() != Role::ComboBox)
        .expect("the option")
        .click();
    settle(h);
}

fn shows(h: &Harness<'static, Board>, words: &str) -> bool {
    h.query_all_by_label_contains(words).count() > 0
}

#[test]
fn the_gate_is_named_as_the_terminal_board_names_its_mode() {
    // the maintainer, 2026-10-29, of auto (daily): "auto daily works great"; the read's mode is auto-daily
    let h = board(WIDE);
    let face = h
        .get_by_label("builds may use")
        .accesskit_node()
        .value()
        .unwrap_or_default()
        .to_string();
    assert_eq!(
        face, "auto (daily)",
        "the gate's dropdown does not name the read's mode"
    );
    for line in ["Builds' line", "Builds stop"] {
        assert!(shows(&h, line), "the week chart's legend has no {line}");
    }
    let usage = card(&h, "USAGE").frame;
    let mut h = h;
    picture(&mut h, "usage-week", Some(usage));
}

#[test]
fn builds_go_on_time_is_said_in_the_callout_and_the_usage_card() {
    // the maintainer, 2026-10-30, "yes": the lanes and Usage say when builds go on (goeson.rs has the rest)
    let h = board(WIDE);
    assert!(shows(&h, "Waits for room"), "the callout has no wait");
    assert!(
        shows(&h, "Next build about"),
        "Usage has no next build time"
    );
    assert!(
        !shows(&h, "their share reaches"),
        "Usage still gives the share"
    );
}

#[test]
fn day_opens_the_day_that_holds_now_and_steps_to_the_one_before() {
    let mut h = board(WIDE);
    pick(&mut h, "chart", "Day");
    assert!(
        shows(&h, "Sat 31 Oct, 07:00 to 07:00"),
        "the Day view does not open on the day that holds now (Sat 16:08 is in Saturday's day)"
    );
    assert!(
        shows(&h, "An hour at most"),
        "no table of that day's use by who"
    );
    assert!(
        shows(&h, "The next build fits"),
        "no room for the next build on today"
    );
    assert!(
        h.query_by_label("Sun").is_none(),
        "a step to a day after the one that holds now"
    );
    h.remove_cursor();
    settle(&mut h);
    let usage = card(&h, "USAGE").frame;
    picture(&mut h, "day-today", Some(usage));

    h.get_by_label("Fri").click();
    settle(&mut h);
    assert!(
        shows(&h, "Fri 30 Oct, 07:00 to 07:00"),
        "Fri does not step to Friday"
    );
    assert_eq!(h.state().day, Some(days()[4].0));
    assert!(h.query_by_label("Thu").is_some() && h.query_by_label("Sat").is_some());
    assert!(
        !shows(&h, "The next build"),
        "a past day shows the room for the next build"
    );
    h.remove_cursor();
    settle(&mut h);
    let usage = card(&h, "USAGE").frame;
    picture(&mut h, "day-fri", Some(usage));

    h.get_by_label("Back to the week").click();
    settle(&mut h);
    assert!(
        prw_dev::drawn(&h.ctx).iter().any(|d| d.key == "WEEK CHART"),
        "Back to the week does not show the week"
    );
    assert_eq!(h.state().day, None);
}

#[test]
fn a_day_on_the_week_chart_shows_who_used_it_and_opens_on_a_click() {
    // the maintainer, 2026-10-29: "there's no hover on day to view usage split by who used what and stuff"
    let mut h = board(WIDE);
    let chart = card(&h, "WEEK CHART").frame;
    let (start, from, to) = days()[1];
    let at = chart.lerp_inside(egui::vec2(((from + to) / 2.0 / 100.0) as f32, 0.5));
    h.hover_at(at);
    settle(&mut h);
    for words in [
        "Tue 27 Oct",
        "Your sessions",
        "allowed",
        "Click to open this day",
    ] {
        assert!(
            shows(&h, words),
            "the pointer on Tuesday does not show {words:?}"
        );
    }
    let tip = h.get_by_label("Click to open this day").rect();
    picture(&mut h, "week-day-hover", Some(chart.union(tip)));

    for pressed in [true, false] {
        h.event(egui::Event::PointerButton {
            pos: at,
            button: PointerButton::Primary,
            pressed,
            modifiers: Default::default(),
        });
        h.step();
    }
    settle(&mut h);
    assert_eq!(
        h.state().day,
        Some(start),
        "the click does not open Tuesday"
    );
    assert!(
        shows(&h, "Tue 27 Oct, 07:00 to 07:00"),
        "no Day view of Tuesday after the click"
    );
}

#[test]
fn the_week_chart_lights_a_day_only_while_the_pointer_is_inside() {
    // the maintainer, 2026-10-30: the chart's cursor followed the pointer anywhere in the window
    let mut h = board(WIDE);
    settle(&mut h);
    let chart = card(&h, "WEEK CHART").frame;
    let (_, from, to) = days()[1];
    let x = chart
        .lerp_inside(egui::vec2(((from + to) / 2.0 / 100.0) as f32, 0.5))
        .x;
    // the chart asks for a frame by itself only when its lit day changes (egui asks on a pointer move, too)
    let chart_asks = |h: &mut Harness<'static, Board>| {
        (0..8)
            .filter(|_| {
                h.step();
                h.ctx
                    .repaint_causes()
                    .iter()
                    .any(|c| c.to_string().contains("weekchart.rs"))
            })
            .count()
    };
    h.hover_at(egui::pos2(x, chart.top() - 20.0));
    assert_eq!(
        chart_asks(&mut h),
        0,
        "a pointer above the chart lights a day"
    );
    h.hover_at(egui::pos2(x, chart.center().y));
    assert!(
        chart_asks(&mut h) >= 1,
        "a pointer inside the chart lights no day"
    );
    settle(&mut h);
    assert!(shows(&h, "Tue 27 Oct"), "a pointer on Tuesday shows no day");
}

/// The percent the tag on the week chart's axis reads (a number and " %", left of the chart), nearest to height `y`
fn axis_tag(h: &Harness<'static, Board>, chart: egui::Rect, y: f32) -> f64 {
    let (texts, _) = texts_and_dots(h);
    let tag = texts
        .iter()
        .filter(|t| t.words.ends_with(" %") && t.rect.max.x <= chart.left() + 1.0)
        .min_by(|a, b| {
            (a.rect.center().y - y)
                .abs()
                .total_cmp(&(b.rect.center().y - y).abs())
        })
        .expect("no tag on the percent axis");
    tag.words.trim_end_matches(" %").parse().expect("a number")
}

#[test]
fn the_week_chart_line_follows_the_pointer_to_the_edges_and_the_chart_does_not_grow() {
    // the maintainer, 2026-11-02: "don't lock horizontal usage line indicator at 100, but also don't let it expand the
    // horizontal axis to infinity, let it cover all visible range"
    let mut h = board(WIDE);
    settle(&mut h);
    let chart = card(&h, "WEEK CHART").frame;
    let x = chart.center().x;
    for (name, y, above) in [
        ("week-line-top", chart.top() + 1.0, true),
        ("week-line-bottom", chart.bottom() - 1.0, false),
    ] {
        h.hover_at(egui::pos2(x, y));
        h.step();
        let first = axis_tag(&h, chart, y);
        h.run_steps(10);
        let later = axis_tag(&h, chart, y);
        assert_eq!(
            first, later,
            "{name}: the chart grew under the line ({first} then {later})"
        );
        assert!(
            if above { later > 100.0 } else { later <= 1.0 }, // the top is 104 %, the foot is 0 %: no margin under it
            "{name}: the tag reads {later} %, not at the edge"
        );
        // the tag sits left of the chart: the picture takes in its width
        picture(
            &mut h,
            name,
            Some(chart.union(chart.translate(egui::vec2(-30.0, 0.0)))),
        );
    }
}

#[test]
fn the_gates_words_show_beside_the_week_pill_only_while_the_gate_holds() {
    // the maintainer, 2026-10-30: the hold shows as its own words, not as the pill's colour; now "Waits for room"
    for held in [false, true] {
        let mut r = saved();
        common::usage(&mut r, |u| u.held = held.then(GatePause::default));
        let h = drawn_from(Board::new(r), WIDE);
        let usage = common::card(&h, "USAGE").frame;
        let pill = h
            .query_all_by_label_contains("Waits for room")
            .any(|n| usage.contains(n.rect().center()));
        assert_eq!(pill, held, "held {held}");
    }
}

/// The maintainer, 2026-10-31: the week row read "Resets Mon 07:…" with both pills beside its value. The time is whole
/// at 760 pt, at 1,100 and at 1,700, where the figures sit in one row
#[test]
fn the_week_row_keeps_its_reset_whole() {
    let reset = "Resets Mon 07:00";
    let mut r = saved();
    common::usage(&mut r, |u| u.held = Some(GatePause::default()));
    let mut h = drawn_from(Board::new(r), WIDE);
    for window in [760.0, 1100.0, 1700.0] {
        h.set_size(egui::vec2(window, 900.0));
        settle(&mut h);
        assert!(
            shows(&h, "Waits for room") && shows(&h, "ahead"),
            "both pills at {window}"
        );
        let label = h.get_by_label(reset).rect();
        let font = prw_dev::theme::regular(prw_dev::theme::BODY);
        let whole = h.ctx.fonts_mut(|f| {
            f.layout_no_wrap(reset.into(), font, egui::Color32::WHITE)
                .size()
                .x
        });
        assert!(
            label.width() >= whole - 0.5,
            "{reset} is cut at {window}: {} of {whole}",
            label.width()
        );
    }
}

/// The words painted inside the Usage card
fn words_in_usage(h: &Harness<'static, Board>) -> Vec<common::Text> {
    let frame = card(h, "USAGE").frame;
    common::texts_and_dots(h)
        .0
        .into_iter()
        .filter(|x| frame.contains(x.rect.center()))
        .collect()
}

#[test]
fn a_failed_usage_call_shows_red_not_0() {
    // no usage line: the old card drew "0 %", "0.0 %" and "Resets " as if they were real
    let why = "no usage line yet: prw-dev run usage has not answered";
    let mut r = saved();
    common::usage(&mut r, |u| u.line = Err(why.into()));
    let h = drawn_from(Board::new(r), WIDE);
    let words = words_in_usage(&h);
    let red = words
        .iter()
        .find(|x| x.words == why)
        .expect("the reason is drawn");
    assert_eq!(red.colour, prw_dev::theme::RED);
    // (the chart's own axis says "0 %": the figures are what must not be drawn)
    for made_up in [
        "0.0 %",
        "Resets",
        "5-hour window",
        "This week",
        "of the week gone",
        "at this week",
    ] {
        assert!(
            !words.iter().any(|x| x.words.starts_with(made_up)),
            "{made_up} is drawn with no line"
        );
    }
    // the chart still draws what the series says; the gate still names its choice
    assert!(shows(&h, "builds may use"));
}

#[test]
fn a_series_that_does_not_read_is_red_where_the_chart_would_be() {
    let why = "state/.progress-series: 6 day names, not 7";
    let mut r = saved();
    common::usage(&mut r, |u| u.series = Err(why.into()));
    let h = drawn_from(Board::new(r), WIDE);
    let words = words_in_usage(&h);
    let red = words
        .iter()
        .find(|x| x.words == why)
        .expect("the reason is drawn");
    assert_eq!(red.colour, prw_dev::theme::RED);
    assert!(!shows(&h, "Week used"), "no chart legend with no week");
}

#[test]
fn the_share_column_says_reading_unknown_or_a_number() {
    use prw_dev::reader::shares::ByRunner;
    let col = |r: serde_json::Value| {
        let h = drawn_from(Board::new(r), WIDE);
        let frame = card(&h, "RUNNERS").frame;
        common::texts_and_dots(&h)
            .0
            .into_iter()
            .filter(|x| frame.contains(x.rect.center()))
            .collect::<Vec<_>>()
    };
    // every session read once: a number each, its part of all the use counted ("< 1 %" is a runner under half a percent)
    let mut r = saved();
    let one = common::usage_of(&r).week_unit.expect("a week unit"); // M units in 1 % of the week
    r["shares"] = serde_json::json!(Ok::<_, String>(Some(ByRunner {
        runner: one,
        bugs: 2.0 * one,
        ..ByRunner::default()
    })));
    let words = col(r.clone());
    assert!(
        words.iter().any(|x| x.words == "33 %")
            && words.iter().any(|x| x.words == "67 %")
            && words.iter().any(|x| x.words == "< 1 %"),
        "{:?}",
        words.iter().map(|x| &x.words).collect::<Vec<_>>()
    );
    // a session not read yet: "reading", not "< 1 %"
    r["shares"] = serde_json::json!(Ok::<_, String>(None::<ByRunner>));
    let words = col(r.clone());
    assert!(
        words.iter().any(|x| x.words == "reading"),
        "the Share column says reading"
    );
    assert!(!words.iter().any(|x| x.words == "< 1 %"));
    // shares that cannot be said, or no unit of the week: "unknown" in red
    r["shares"] = serde_json::json!(Err::<Option<ByRunner>, _>(
        "the week's start is not known: no usage calibration".to_string()
    ));
    let words = col(r.clone());
    let unknown = words
        .iter()
        .find(|x| x.words == "unknown")
        .expect("unknown");
    assert_eq!(unknown.colour, prw_dev::theme::RED);
    // a share is its part of the use counted, so no unit of the week leaves the number as it is
    let mut r = saved();
    r["shares"] = serde_json::json!(Ok::<_, String>(Some(ByRunner {
        runner: one,
        bugs: 2.0 * one,
        ..ByRunner::default()
    })));
    common::usage(&mut r, |u| u.week_unit = None);
    let words = col(r);
    assert!(
        words.iter().any(|x| x.words == "33 %") && !words.iter().any(|x| x.words == "unknown"),
        "no unit: still the numbers"
    );
}

#[test]
fn a_course_that_is_not_read_is_not_0_in_the_sessions_line() {
    // an older usage gave PR Watch's use as one number: no course, so no "PR Watch 0 %" and no inflated "Your sessions"
    let mut r = saved();
    let h = drawn_from(Board::new(r.clone()), WIDE);
    assert!(shows(&h, "Your sessions") && shows(&h, "the gate never stops these"));
    common::usage(&mut r, |u| {
        if let Ok(Some(series)) = &mut u.series {
            series.prwatch.clear();
        }
    });
    let h = drawn_from(Board::new(r), WIDE);
    assert!(
        !words_in_usage(&h)
            .iter()
            .any(|x| x.words.contains("the gate never stops these")),
        "the line claims PR Watch used 0 %"
    );
}

#[test]
fn the_day_chart_follows_the_pointer_only_while_it_is_inside() {
    // the maintainer, 2026-11-04: "day view still follows my cursor outside the chart unlike week view on usage"
    let mut h = board(WIDE);
    pick(&mut h, "chart", "Day");
    settle(&mut h);
    let chart = card(&h, "DAY CHART").frame;
    let x = chart.lerp_inside(egui::vec2(0.5, 0.5)).x;
    h.hover_at(egui::pos2(x, chart.top() - 20.0));
    settle(&mut h);
    assert!(
        !shows(&h, "18:00 to 19:00"),
        "a pointer above the day chart shows an hour"
    );
    h.hover_at(egui::pos2(x, chart.center().y));
    settle(&mut h);
    assert!(
        shows(&h, "18:00 to 19:00"),
        "a pointer inside the day chart shows no hour"
    );
}

/// The maintainer, 2026-11-08: "after we get rid of the split, tese could be horizontal, no Runs out on a second row".
/// A plan with no 5-hour limit has three figures, in one row inside the Usage card
#[test]
fn three_figures_sit_in_one_row() {
    let mut r = saved();
    common::line(&mut r, |l| l.window = None);
    common::usage(&mut r, |u| u.held = Some(GatePause::default()));
    let mut h = drawn_from(Board::new(r), WIDE);
    for window in [1100.0, 1700.0] {
        h.set_size(egui::vec2(window, 900.0));
        settle(&mut h);
        let frame = card(&h, "USAGE").frame;
        let at = |name: &str| {
            h.get_all_by_label(name)
                .map(|n| n.rect().min)
                .find(|p| frame.contains(*p))
                .unwrap_or_else(|| panic!("no {name} in the card"))
        };
        let (week, cal, runs) = (at("This week"), at("Calendar"), at("Runs out"));
        assert!(
            (week.y - cal.y).abs() < 4.0 && (cal.y - runs.y).abs() < 4.0,
            "one row at {window}: {week:?} {cal:?} {runs:?}"
        );
        assert!(
            week.x < cal.x && cal.x < runs.x,
            "x rises at {window}: {week:?} {cal:?} {runs:?}"
        );
    }
}

/// The week as it is on 2026-11-07: 82.9 % used with 74.7 % of the week gone, used at an even pace
fn even_week(r: &mut serde_json::Value, mode: prw_dev::reader::gaterule::Mode) {
    common::usage(r, |u| {
        u.gate.mode = mode;
        u.keep = Some(10.0);
        if let Ok(Some(s)) = &mut u.series {
            let to = (0..=498).map(|i| i as f64 * 0.15).collect::<Vec<f64>>();
            s.points = to.iter().map(|x| [*x, x * 82.9 / 74.7]).collect();
            s.builds = to.iter().map(|x| [*x, 0.0]).collect();
            s.prwatch = to.iter().map(|x| [*x, 0.0]).collect();
        }
    });
    let tz = jiff::tz::TimeZone::get("Europe/Chisinau").expect("the zone");
    prw_dev::chart::Chart::fill_in(r, &tz);
}

/// The 2026-11-07 dig: in share mode the card said "Not this week" at 82.9 % used with 74.7 % of the week gone, when the
/// week runs out on Sunday before the Monday reset; the Day view's path (zigzag) knows it, the card read the plan alone
#[test]
fn runs_out_shows_a_time_in_share_mode_when_the_week_goes_past_100_before_the_reset() {
    use prw_dev::reader::gaterule::Mode;
    for mode in [Mode::Share, Mode::Whole, Mode::Workdays] {
        let mut r = saved();
        even_week(&mut r, mode);
        let h = drawn_from(Board::new(r), WIDE);
        let words = words_in_usage(&h);
        assert!(
            !words.iter().any(|x| x.words == "Not this week"),
            "{mode:?}: the card says Not this week"
        );
        let time = words
            .iter()
            .find(|x| x.words.starts_with("Sun 14") || x.words.starts_with("Sun 15"))
            .unwrap_or_else(|| {
                panic!(
                    "{mode:?}: no run-out time on Sunday afternoon in {:?}",
                    words.iter().map(|x| &x.words).collect::<Vec<_>>()
                )
            });
        assert_eq!(
            time.colour,
            prw_dev::theme::RED,
            "{mode:?}: the run-out time is not red"
        );
    }
}

/// A mode with a plan of its own keeps the plan's time (auto (daily) of the saved read runs out Sunday 21:17 in its plan)
#[test]
fn runs_out_keeps_the_plan_s_time_in_a_mode_with_a_plan() {
    let r = saved();
    let out = r["usage"]["chart"]["plan"]["out"]
        .as_f64()
        .expect("a plan that runs out");
    assert!((out - 94.218).abs() < 0.01, "the saved plan changed: {out}");
    let h = drawn_from(Board::new(r), WIDE);
    assert!(
        words_in_usage(&h).iter().any(|x| x.words == "Sun 21:17"),
        "the card does not show the plan's Sun 21:17"
    );
}

#[test]
fn a_week_that_lasts_says_not_before_the_reset() {
    let mut r = saved();
    r["usage"]["chart"]["out"] = serde_json::Value::Null;
    let u = prw_dev::read::usage(&r);
    assert_eq!(
        prw_dev::usage::UsageCard::runs_words(&u, "Mon 09:00"),
        (
            "Not before Mon 09:00".to_string(),
            prw_dev::theme::Tone::Good
        )
    );
    let (words, tone) =
        prw_dev::usage::UsageCard::runs_words(&prw_dev::read::usage(&saved()), "Mon 09:00");
    assert_eq!(
        (words.as_str(), tone),
        ("Sun 21:17", prw_dev::theme::Tone::Bad)
    );
}

/// The week's path up to `used` % at `gone` % of the week, the builds' use flat from 40 % of the week on
fn paused_week(
    r: &mut serde_json::Value,
    mode: prw_dev::reader::gaterule::Mode,
    used: f64,
    gone: f64,
) {
    common::usage(r, |u| {
        u.gate.mode = mode;
        u.keep = Some(10.0);
        if let Ok(l) = &mut u.line {
            l.week = used;
            l.week_used = None;
        }
        if let Ok(Some(s)) = &mut u.series {
            let to = (0..=(gone / 0.15) as i64)
                .map(|i| i as f64 * 0.15)
                .collect::<Vec<f64>>();
            s.points = to.iter().map(|x| [*x, x * used / gone]).collect();
            s.builds = to.iter().map(|x| [*x, x.min(40.0) * 0.1]).collect();
            s.prwatch = to.iter().map(|x| [*x, 0.0]).collect();
        }
    });
    let tz = jiff::tz::TimeZone::get("Europe/Chisinau").expect("the zone");
    prw_dev::chart::Chart::fill_in(r, &tz);
}

#[test]
fn runs_out_says_out_at_100() {
    use prw_dev::reader::gaterule::Mode;
    for mode in [Mode::Share, Mode::Budget] {
        let mut r = saved();
        paused_week(&mut r, mode, 100.0, 74.7);
        let u = prw_dev::read::usage(&r);
        assert_eq!(
            prw_dev::usage::UsageCard::runs_words(&u, "Mon 09:00"),
            ("Out".to_string(), prw_dev::theme::Tone::Bad),
            "{mode:?}"
        );
        let h = drawn_from(Board::new(r), WIDE);
        let out = words_in_usage(&h)
            .into_iter()
            .find(|x| x.words == "Out")
            .unwrap_or_else(|| panic!("{mode:?}: no Out on the card"));
        assert_eq!(out.colour, prw_dev::theme::RED, "{mode:?}");
    }
}

/// Guards the item's case: 98.9 % used at 81.2 % of the week, the builds paused. It passed before the item's change (3b606989b
/// had fixed the cause); the card must keep finding the hour
#[test]
fn runs_out_finds_an_hour_with_the_builds_paused() {
    use prw_dev::reader::gaterule::Mode;
    for mode in [Mode::Share, Mode::Budget, Mode::Rate, Mode::Auto] {
        let mut r = saved();
        paused_week(&mut r, mode, 98.9, 81.2);
        let out = r["usage"]["chart"]["out"]
            .as_f64()
            .unwrap_or_else(|| panic!("{mode:?}: no run-out found"));
        assert!((81.8..=82.6).contains(&out), "{mode:?}: out at {out}");
        let (words, tone) =
            prw_dev::usage::UsageCard::runs_words(&prw_dev::read::usage(&r), "Mon 09:00");
        assert_eq!(tone, prw_dev::theme::Tone::Bad, "{mode:?}: {words}");
        assert!(
            words != "Out" && !words.starts_with("Not"),
            "{mode:?}: {words}"
        );
    }
}
