use eframe::egui::vec2;
use jiff::tz::TimeZone;
use jiff::Timestamp;
use prw_dev::chart::Chart;
use prw_dev::cmds::usage::figures::Figures as Line;
use prw_dev::cmds::usage::workday::Reserve;
use prw_dev::curve::DAY_END;
use prw_dev::paceview::PaceView;
use prw_dev::reader::gateheld::GatePause;
use prw_dev::reader::gaterule::Gate;
use prw_dev::reader::gaterule::Mode;
use prw_dev::reader::quota::{Quota, Span};
use prw_dev::reader::series::WeekSeries;
use prw_dev::reader::settings::Settings;
use prw_dev::reader::sources::{Pool, Step, Way};
use prw_dev::reader::usage::Usage;
use prw_dev::reader::when::When;
use prw_dev::session::masters::Masters;
use prw_dev::sources::Sources;
use prw_dev::usage::*;
use prw_dev::Board;
use prw_ui::theme::Tone;
use prw_ui::theme::{regular, BODY, SPRING_NIGHT};

#[test]
fn pr_watch_with_no_use_says_0_never_minus_0() {
    let path = |y: f64| vec![[0.0, 0.0], [50.0, y]];
    let series = WeekSeries {
        points: path(40.0),
        builds: path(16.0),
        prwatch: path(-0.0),
        ..WeekSeries::default()
    };
    let line = Line {
        week_used: Some(40.0),
        ..Line::default()
    };
    let u = Usage {
        line: Ok(line),
        series: Ok(Some(series)),
        ..Usage::default()
    };
    let said = UsageCard::who_line(&u).unwrap();
    assert!(
        said.contains("PR Watch 0\u{a0}%") && !said.contains("-0"),
        "{said}"
    );
    let tiny = WeekSeries {
        prwatch: path(-0.2),
        builds: path(16.0),
        ..WeekSeries::default()
    };
    let u = Usage {
        series: Ok(Some(tiny)),
        ..u
    };
    assert!(!UsageCard::who_line(&u).unwrap().contains("-0"));
}

#[test]
fn the_week_takes_its_tone_from_the_number_only() {
    for held in [false, true] {
        for (used, want) in [
            (58.8, Tone::Red),
            (55.1, Tone::Red),
            (55.0, Tone::Amber),
            (53.0, Tone::Amber),
            (50.0, Tone::Muted),
            (40.0, Tone::Muted),
        ] {
            let line = Line {
                week_used: Some(used),
                calendar: Some(50.0),
                ..Line::default()
            };
            let mut u = Usage {
                line: Ok(line),
                held: held.then(GatePause::default),
                ..Usage::default()
            };
            u.gate.points = 5.0;
            assert_eq!(UsageCard::tone(&u), want, "{used} %, held {held}");
        }
    }
    assert_eq!(
        UsageCard::tone(&Usage::default()),
        Tone::Muted,
        "no line: no claim"
    );
}

fn drawn(width: f32) -> egui_kittest::Harness<'static> {
    drawn_with(width, Some(45.0))
}

fn drawn_with(width: f32, window: Option<f64>) -> egui_kittest::Harness<'static> {
    use egui_kittest::kittest::Queryable;
    let line = Line {
        window,
        week: 80.0,
        week_used: Some(80.0),
        calendar: Some(76.9),
        ..Line::default()
    };
    let u = Usage {
        line: Ok(line),
        ..Usage::default()
    };
    let mut h =
        prw_ui::kit_harness::builder(&prw_ui::theme::SPRING_NIGHT, prw_dev::fonts::Fonts::install)
            .with_size(vec2(width, 400.0))
            .with_pixels_per_point(2.0)
            .build_ui(move |ui| UsageCard::figures(ui, &u));
    h.run_ok();
    assert!(h.query_by_label("This week").is_some());
    h
}

#[test]
fn a_name_is_never_broken_and_goes_above_its_value_where_it_cannot_stand_beside_it() {
    use egui_kittest::kittest::Queryable;
    for (width, above) in [(900.0, true), (460.0, false), (150.0, true), (110.0, true)] {
        let mut h = drawn(width);
        let line = h.ctx.fonts_mut(|f| f.row_height(&regular(BODY)));
        for name in ["5-hour window", "This week", "Calendar", "Runs out"] {
            let r = h.get_by_label(name).rect();
            assert!(
                r.height() < line * 1.5,
                "{name} at {width} is {} high, a line is {line}",
                r.height()
            );
        }
        let (name, value) = (
            h.get_by_label("This week").rect(),
            h.get_by_label_contains("80.0").rect(),
        );
        assert_eq!(
            name.max.y <= value.min.y + 1.0,
            above,
            "at {width}: {name:?} against {value:?}"
        );
        if let Ok(folder) = std::env::var("BOARD_PICTURES") {
            h.render()
                .expect("render")
                .save(format!("{folder}/usage-labels-figures-{width}.png"))
                .expect("save");
        }
    }
}

const NAMES: [&str; 4] = ["5-hour window", "This week", "Calendar", "Runs out"];

#[test]
fn four_figures_sit_in_one_row() {
    use egui_kittest::kittest::Queryable;
    let h = drawn(1070.0);
    let at: Vec<_> = NAMES.iter().map(|n| h.get_by_label(n).rect()).collect();
    for pair in at.windows(2) {
        assert!(
            (pair[0].min.y - pair[1].min.y).abs() < 1.0,
            "one y: {pair:?}"
        );
        assert!(pair[0].min.x < pair[1].min.x, "x rises: {pair:?}");
    }
    assert!(
        at.iter().all(|r| r.max.x <= 1070.0),
        "inside the box: {at:?}"
    );
}

#[test]
fn three_figures_sit_in_one_row_where_they_fit() {
    use egui_kittest::kittest::Queryable;
    let h = drawn_with(550.0, None);
    let at: Vec<_> = NAMES[1..]
        .iter()
        .map(|n| h.get_by_label(n).rect())
        .collect();
    for pair in at.windows(2) {
        assert!(
            (pair[0].min.y - pair[1].min.y).abs() < 1.0,
            "one y: {pair:?}"
        );
        assert!(pair[0].min.x < pair[1].min.x, "x rises: {pair:?}");
    }
    assert!(
        at.iter().all(|r| r.max.x <= 550.0),
        "inside the box: {at:?}"
    );
    if let Ok(folder) = std::env::var("BOARD_PICTURES") {
        let mut h = h;
        h.render()
            .expect("render")
            .save(format!("{folder}/usage-three-in-a-row.png"))
            .expect("save");
    }
}

#[test]
fn in_a_wide_window_the_cells_stay_packed_left_with_every_name_above_its_value() {
    use egui_kittest::kittest::Queryable;
    let h = drawn(1900.0);
    let last = h.get_by_label("Runs out").rect();
    assert!(
        last.min.x < 1900.0 / 2.0 - 100.0,
        "the last cell starts well left of the middle: {last:?}"
    );
    for (name, value) in [
        ("This week", "80.0"),
        ("Calendar", "76.9"),
        ("5-hour window", "45"),
    ] {
        let (name, value) = (
            h.get_by_label(name).rect(),
            h.get_by_label_contains(value).rect(),
        );
        assert!(
            name.max.y <= value.min.y + 1.0,
            "name above value: {name:?} against {value:?}"
        );
    }
}

#[test]
fn too_narrow_for_a_row_the_figures_are_one_column() {
    use egui_kittest::kittest::Queryable;
    let h = drawn(420.0);
    let at: Vec<_> = NAMES.iter().map(|n| h.get_by_label(n).rect()).collect();
    for pair in at.windows(2) {
        assert!(
            (pair[0].min.x - pair[1].min.x).abs() < 1.0,
            "one x: {pair:?}"
        );
        assert!(pair[0].min.y < pair[1].min.y, "y rises: {pair:?}");
    }
}

fn credit_json(at: &str) -> serde_json::Value {
    serde_json::json!({"spent": 137.24, "sessions": [
        {"at": "2026-11-20T10:00:00.000Z", "usd": 0.10}, {"at": "2026-11-21T10:00:00.000Z", "usd": 0.20},
        {"at": at, "usd": 0.0}, {"at": "2026-11-01T10:00:00.000Z", "usd": 5.0}]})
}

fn week_from() -> i64 {
    "2026-11-17T00:00:00Z"
        .parse::<jiff::Timestamp>()
        .unwrap()
        .as_second()
}

fn with_credit(week: f64) -> Usage {
    Usage {
        credit: Ok(Some(prw_dev::reader::credit::Credit {
            week,
            spent: 137.24,
        })),
        ..Usage::default()
    }
}

#[test]
fn the_credit_counts_this_weeks_sessions_only() {
    let c =
        prw_dev::reader::credit::Credit::of(&credit_json("2026-11-22T10:00:00.000Z"), week_from())
            .unwrap();
    let u = Usage {
        credit: Ok(Some(c)),
        ..Usage::default()
    };
    let rows = UsageCard::source_rows(&u, true, true, &SPRING_NIGHT);
    assert_eq!(rows[0].words, "$0.30 this week · $137.24 since on");
}

#[test]
fn a_credit_file_with_a_bad_session_says_why() {
    let why = prw_dev::reader::credit::Credit::of(&credit_json("x"), week_from()).unwrap_err();
    assert!(why.to_string().contains("state/api-credit.json"), "{why}");
    let rows = UsageCard::source_rows(
        &Usage {
            credit: Err(why.to_string()),
            ..Usage::default()
        },
        false,
        true,
        &SPRING_NIGHT,
    );
    assert_eq!(
        (rows[0].name.as_str(), rows[0].colour),
        ("Claude API credit", SPRING_NIGHT.red)
    );
    assert!(
        UsageCard::source_rows(
            &Usage {
                credit: Err(why.to_string()),
                ..Usage::default()
            },
            false,
            false,
            &SPRING_NIGHT,
        )
        .is_empty(),
        "disabled API credit must not show its error"
    );
}

#[test]
fn the_credit_row_shows_only_while_on_and_extra_only_on_claude_sub() {
    assert!(UsageCard::source_rows(&with_credit(0.0), false, false, &SPRING_NIGHT).is_empty());
    assert!(UsageCard::source_rows(&with_credit(0.3), false, false, &SPRING_NIGHT).is_empty());
    assert_eq!(
        UsageCard::source_rows(&with_credit(0.0), false, true, &SPRING_NIGHT).len(),
        1
    );
}

#[test]
fn extra_usage_says_dollars_of_the_cap() {
    let of = |used, limit| {
        let line = Line {
            extra_used: used,
            extra_limit: limit,
            ..Line::default()
        };
        UsageCard::source_rows(
            &Usage {
                line: Ok(line),
                ..Usage::default()
            },
            true,
            false,
            &SPRING_NIGHT,
        )
    };
    let rows = of(Some(12.4), Some(50.0));
    assert_eq!(
        (rows[0].words.as_str(), rows[0].colour),
        ("$12.40 of $50 this month · 25\u{a0}%", SPRING_NIGHT.violet)
    );
    assert_eq!(of(Some(12.4), None)[0].words, "$12.40 this month");
    assert!(of(None, None).is_empty());
    assert_eq!(of(Some(12.4), Some(0.0))[0].words, "$12.40 this month");
    assert!(UsageCard::source_rows(
        &Usage {
            line: Ok(Line {
                extra_used: Some(12.4),
                extra_limit: Some(50.0),
                ..Line::default()
            }),
            ..Usage::default()
        },
        false,
        false,
        &SPRING_NIGHT,
    )
    .is_empty());
}

#[test]
fn a_credit_file_that_cannot_be_read_is_red_not_missing() {
    let dir = std::env::temp_dir().join(format!("prw-credit-{}", std::process::id()));
    std::fs::create_dir_all(dir.join("api-credit.json")).unwrap();
    let got = prw_dev::reader::credit::read(&mut prw_dev::reader::Kept::default(), &dir, 0);
    std::fs::remove_dir_all(&dir).unwrap();
    assert!(got.unwrap_err().to_string().contains("cannot be read"));
}

#[test]
fn the_source_rows_draw_with_all_rows_and_none_with_none() {
    use egui_kittest::kittest::Queryable;
    for (rows, name) in [(true, "all"), (false, "none")] {
        let line = Line {
            extra_used: Some(12.4),
            extra_limit: Some(50.0),
            ..Line::default()
        };
        let u = Usage {
            line: Ok(line),
            credit: with_credit(0.3).credit,
            ..Usage::default()
        };
        let mut shown = if rows {
            UsageCard::source_rows(&u, true, true, &SPRING_NIGHT)
        } else {
            vec![]
        };
        if rows {
            shown.extend(UsageCard::agy_rows(true, None, &SPRING_NIGHT));
        }
        let mut h = prw_ui::kit_harness::builder(
            &prw_ui::theme::SPRING_NIGHT,
            prw_dev::fonts::Fonts::install,
        )
        .with_size(vec2(600.0, 160.0))
        .with_pixels_per_point(2.0)
        .build_ui(move |ui| UsageCard::sources(ui, &shown));
        h.run_ok();
        assert_eq!(h.query_by_label("Other active sources").is_some(), rows);
        assert_eq!(h.query_by_label("Extra usage").is_some(), rows);
        assert_eq!(h.query_by_label("Claude API credit").is_some(), rows);
        assert_eq!(h.query_by_label("Antigravity").is_some(), rows);
        if let Ok(folder) = std::env::var("BOARD_PICTURES") {
            h.render()
                .expect("render")
                .save(format!("{folder}/usage-sources-{name}.png"))
                .expect("save");
        }
    }
}

#[test]
fn the_antigravity_row_shows_not_read_yet_before_the_first_read() {
    let rows = UsageCard::agy_rows(true, None, &SPRING_NIGHT);
    let said: Vec<_> = rows
        .iter()
        .map(|r| (r.name.as_str(), r.words.as_str(), r.colour))
        .collect();
    assert_eq!(said, [("Antigravity", "not read yet", SPRING_NIGHT.faint)]);
    assert!(UsageCard::agy_rows(false, None, &SPRING_NIGHT).is_empty());
}

fn gemini_settings() -> Settings {
    let mut s = Settings {
        on: Masters::two(false, true),
        ..Settings::default()
    };
    s.orders.build = vec![
        Step::Agy(Pool::Gemini, Way::Subscription),
        Step::Subscription,
    ];
    s.orders.plan = s.orders.build.clone();
    s
}

fn sample_quota() -> Quota {
    let at: Timestamp = "2026-12-06T12:53:00Z".parse().unwrap();
    Quota {
        at: at.as_second(),
        limits: vec![
            prw_dev::reader::quota::Limit {
                family: "Gemini".into(),
                span: Span::FiveHours,
                left: Some(81.0),
                refill: "2026-12-06T13:06:00Z".into(),
            },
            prw_dev::reader::quota::Limit {
                family: "Gemini".into(),
                span: Span::Week,
                left: Some(84.0),
                refill: "2026-12-12T22:06:00Z".into(),
            },
            prw_dev::reader::quota::Limit {
                family: "Claude".into(),
                span: Span::Week,
                left: Some(0.0),
                refill: "2026-12-11T15:02:00Z".into(),
            },
        ],
        error: None,
    }
}

#[test]
fn pool_top_shows_head_facts_and_both_reset_times() {
    use egui_kittest::kittest::Queryable;
    let s = gemini_settings();
    let pool = UsageCard::active_pool(&s);
    assert_eq!(pool, Some(Pool::Gemini));
    let q = sample_quota();
    let tz = TimeZone::system();
    let at = Timestamp::from_second(q.at).unwrap();
    let hm = at.to_zoned(tz.clone()).strftime("%H:%M").to_string();
    let facts = UsageCard::head_facts(&Usage::default(), GEMINI_POOL, Some(&q));
    assert_eq!(facts.len(), 2);
    assert_eq!(
        (facts[0].value.as_str(), facts[0].what.as_str()),
        ("Antigravity Gemini", "in use")
    );
    assert_eq!(
        (facts[1].value.as_str(), facts[1].what.as_str()),
        (hm.as_str(), "read")
    );

    let tz = TimeZone::system();
    let said = |refill: &str, pattern: &str| {
        let t: Timestamp = refill.parse().unwrap();
        t.to_zoned(tz.clone()).strftime(pattern).to_string()
    };
    let (reset_5h, reset_week) = (
        said("2026-12-06T13:06:00Z", "%H:%M"),
        said("2026-12-12T22:06:00Z", "%a %H:%M"),
    );
    let u = PaceView::pool(
        &Usage::default(),
        Pool::Gemini,
        Some(&q),
        &[],
        &at.to_zoned(tz.clone()),
    );
    let mut h =
        prw_ui::kit_harness::builder(&prw_ui::theme::SPRING_NIGHT, prw_dev::fonts::Fonts::install)
            .with_size(vec2(900.0, 240.0))
            .with_pixels_per_point(2.0)
            .build_ui(move |ui| UsageCard::figures(ui, &u));
    h.run_ok();
    assert!(h.query_by_label("19 %").is_some());
    assert!(h.query_by_label("16.0 %").is_some());
    assert!(h
        .query_by_label(format!("Resets {reset_5h}").as_str())
        .is_some());
    assert!(h
        .query_by_label(format!("Resets {reset_week}").as_str())
        .is_some());
}

#[test]
fn a_pool_view_paces_its_own_week() {
    let q = sample_quota();
    let tz = TimeZone::system();
    let now = Timestamp::from_second(q.at).unwrap().to_zoned(tz.clone());
    let held = GatePause {
        until: "17:02".into(),
        next_look: "13:00".into(),
    };
    let mut claude = Usage {
        gate: Gate {
            mode: Mode::Workdays,
            keep_day: 8.0,
            ..Gate::default()
        },
        ..Usage::default()
    };
    claude.pools.insert(
        Step::Agy(Pool::Gemini, Way::Subscription).word().into(),
        held.clone(),
    );
    let u = PaceView::pool(&claude, Pool::Gemini, Some(&q), &[], &now);
    let refill: Timestamp = "2026-12-12T22:06:00Z".parse().unwrap();
    assert_eq!(u.used(), Some(16.0));
    assert_eq!(u.week_from(), Some(refill.as_second() - 7 * 24 * 3600));
    assert_eq!(u.held, Some(held));
    let kept = Reserve::pool(q.at * 1000, refill.as_second() * 1000, 8.0, DAY_END, &tz).kept;
    assert_eq!(u.keep, Some(kept));
}

#[test]
fn claude_row_formats_week_window_and_reset() {
    let line = Line {
        window: Some(45.0),
        week: 80.0,
        week_used: Some(80.0),
        week_resets: "Mon 14 07:00".into(),
        ..Line::default()
    };
    let u = Usage {
        line: Ok(line),
        ..Usage::default()
    };
    let row = UsageCard::claude_row(&u, &SPRING_NIGHT);
    assert_eq!(row.name, "Claude");
    assert_eq!(
        row.words,
        "80.0 % week used · 45 % 5h used · resets Mon 07:00"
    );
}

#[test]
fn empty_pool_row_shows_back_day_and_time() {
    let q = sample_quota();
    let tz = TimeZone::system();
    let at = Timestamp::from_second(q.at).unwrap();
    let back = When::ends("2026-12-11T15:02:00Z".parse().unwrap(), at, &tz, "");
    let rows = UsageCard::agy_rows_except(
        Masters::two(false, true),
        Some(&q),
        Some(Pool::Gemini),
        &SPRING_NIGHT,
    );
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].name, "Antigravity Claude");
    assert_eq!(rows[0].words, format!("100.0 % week used · back {back}"));
    assert_eq!(rows[0].colour, SPRING_NIGHT.red);
}

#[test]
fn non_empty_pool_row_shows_weekly_reset_time() {
    let q = sample_quota();
    let tz = TimeZone::system();
    let read_hm = Timestamp::from_second(q.at)
        .unwrap()
        .to_zoned(tz.clone())
        .strftime("read %H:%M")
        .to_string();
    let resets = "2026-12-12T22:06:00Z"
        .parse::<Timestamp>()
        .unwrap()
        .to_zoned(tz)
        .strftime("resets %a %H:%M")
        .to_string();
    let rows = UsageCard::agy_rows_except(
        Masters::two(false, true),
        Some(&q),
        Some(Pool::Claude),
        &SPRING_NIGHT,
    );
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].name, "Antigravity Gemini");
    assert_eq!(
        rows[0].words,
        format!("16.0 % week used · 19 % 5h used · {resets} · {read_hm}")
    );
    assert_eq!(rows[0].colour, SPRING_NIGHT.muted);
}

#[test]
fn pool_card_paces_the_pool() {
    use egui_kittest::kittest::Queryable;
    let now = Timestamp::now();
    let refill = Timestamp::from_second(now.as_second() + 3 * 24 * 3600)
        .unwrap()
        .to_string();
    let quota = Quota {
        at: now.as_second(),
        limits: vec![prw_dev::reader::quota::Limit {
            family: "Gemini".into(),
            span: Span::Week,
            left: Some(40.0),
            refill,
        }],
        error: None,
    };
    let line = Line {
        window: Some(45.0),
        week: 80.0,
        week_used: Some(80.0),
        week_resets: "Mon 14 07:00".into(),
        ..Line::default()
    };
    let mut usage = Usage {
        line: Ok(line),
        ..Usage::default()
    };
    let mut settings = pool_order(&[GEMINI_POOL, Step::Subscription]);
    settings.held.week_full = true;
    hold(&mut settings, &mut usage, GEMINI_POOL);
    let mut read = serde_json::json!({
        "settings": settings,
        "usage": usage,
        "quota": quota,
        "quota_history": [],
    });
    Chart::fill_in(&mut read, &TimeZone::system());
    assert!(
        read["pace"]["chart"]["week_line"].is_array(),
        "{}",
        read["pace"]["chart"]
    );
    let mut board = Board::new(read);
    let mut harness =
        prw_ui::kit_harness::builder(&prw_ui::theme::SPRING_NIGHT, prw_dev::fonts::Fonts::install)
            .with_size(vec2(900.0, 900.0))
            .with_pixels_per_point(2.0)
            .build_ui(move |ui| UsageCard::body(ui, &mut board));
    harness.run_ok();
    assert!(harness.query_by_label("Builds may use").is_some());
    assert!(harness
        .query_by_label("Paces every weekly subscription source.")
        .is_some());
    assert!(harness
        .query_by_label("Waits for room until Fri 17:02")
        .is_some());
    assert!(harness.query_by_label("Claude subscription").is_none());
    assert!(harness.query_by_label("Claude").is_some());
}

#[test]
fn claude_in_use_keeps_existing_card_layout() {
    use egui_kittest::kittest::Queryable;
    let settings = Settings {
        on: Masters::two(false, false),
        ..Settings::default()
    };
    let line = Line {
        plan: "Max 5x".into(),
        window: Some(45.0),
        week: 80.0,
        week_used: Some(80.0),
        calendar: Some(76.9),
        week_resets: "Mon 14 07:00".into(),
        ..Line::default()
    };
    let usage = Usage {
        line: Ok(line),
        ..Usage::default()
    };
    let read = serde_json::json!({
        "settings": settings,
        "usage": usage,
    });
    let mut board = Board::new(read);
    let mut harness =
        prw_ui::kit_harness::builder(&prw_ui::theme::SPRING_NIGHT, prw_dev::fonts::Fonts::install)
            .with_size(vec2(900.0, 700.0))
            .with_pixels_per_point(2.0)
            .build_ui(move |ui| UsageCard::usage(ui, &mut board));
    harness.run_ok();
    assert!(harness.query_by_label("Max 5x").is_some());
    assert!(harness.query_by_label("Claude subscription").is_none());
}

#[test]
fn narrow_card_keeps_left_axis_tag_inside_card() {
    use prw_ui::weekchart::{AxisTag, WeekChart as SharedWeekChart, WeekPlot};
    use std::cell::RefCell;
    use std::rc::Rc;

    let captured = Rc::new(RefCell::new(
        None::<(f32, eframe::egui::Rect, Vec<eframe::egui::Rect>)>,
    ));
    let out = Rc::clone(&captured);
    let mut h =
        prw_ui::kit_harness::builder(&prw_ui::theme::SPRING_NIGHT, prw_dev::fonts::Fonts::install)
            .with_size(vec2(300.0, 260.0))
            .with_pixels_per_point(2.0)
            .build_ui(move |ui| {
                let plot = WeekPlot {
                    id: "narrow-axis-tag",
                    top: 100.0,
                    week_colour: SPRING_NIGHT.muted,
                    day_marks: vec![(10.1, "Tue"), (52.9, "Fri")],
                    lit_day: None,
                    staircase: vec![],
                    daily_ladder: vec![],
                    week_line: vec![[50.0, 50.0], [100.0, 40.0]],
                    quiet_from: None,
                    pause_line: vec![],
                    go_on_line: vec![],
                    spend: None,
                    ring: None,
                    extra: vec![],
                    extra_label: None,
                    allowed: None,
                    prwatch: vec![],
                    builds: vec![],
                    used: vec![[0.0, 0.0], [50.0, 50.0]],
                    ahead: vec![],
                    run_out: None,
                    five_h_limit: None,
                    lit_line: None,
                    tags: vec![AxisTag {
                        words: "7.7 % until 07:00".into(),
                        colour: SPRING_NIGHT.red,
                        y: 40.0,
                    }],
                };
                let card_left = ui.max_rect().left();
                let outcome = SharedWeekChart::show(ui, &plot);
                *out.borrow_mut() = Some((card_left, outcome.response.rect, outcome.tag_rects));
            });
    h.run_steps(2);
    let (card_left, rect, tag_rects) = captured.borrow().clone().unwrap();
    assert_eq!(tag_rects.len(), 1);
    assert!(
        tag_rects[0].min.x >= card_left,
        "tag {:?} escaped the card's left edge {card_left}",
        tag_rects[0],
    );
    assert!(
        tag_rects[0].max.x <= rect.left(),
        "tag {:?} runs into the plot at {}, over the pace line",
        tag_rects[0],
        rect.left()
    );
}

const CLAUDE_POOL: Step = Step::Agy(Pool::Claude, Way::Subscription);
const GEMINI_POOL: Step = Step::Agy(Pool::Gemini, Way::Subscription);

fn pool_order(order: &[Step]) -> Settings {
    let mut s = Settings {
        on: Masters::two(false, true),
        ..Settings::default()
    };
    s.orders.build = order.to_vec();
    s.orders.plan = s.orders.build.clone();
    s
}

fn hold(s: &mut Settings, usage: &mut Usage, pool: Step) {
    s.held.pools.push(prw_dev::reader::settings::HeldPool {
        step: pool,
        goes_on: None,
    });
    usage.pools.insert(
        pool.word().into(),
        GatePause {
            until: "Fri 17:02".into(),
            next_look: String::new(),
        },
    );
}

fn rest(s: &mut Settings, pool: Step) {
    s.rests.insert(
        pool.word().into(),
        prw_dev::reader::settings::Rest {
            until: Ok(Some(Timestamp::now().as_second() + 24 * 3600)),
            why: String::new(),
        },
    );
}

fn pool_card_read(settings: &Settings, usage: Usage) -> serde_json::Value {
    let now = Timestamp::now();
    let refill = Timestamp::from_second(now.as_second() + 3 * 24 * 3600)
        .unwrap()
        .to_string();
    let limit = |family: &str, left| prw_dev::reader::quota::Limit {
        family: family.into(),
        span: Span::Week,
        left: Some(left),
        refill: refill.clone(),
    };
    let quota = Quota {
        at: now.as_second(),
        limits: vec![limit("Claude", 40.0), limit("Gemini", 40.0)],
        error: None,
    };
    let usage = Usage {
        line: Ok(Line {
            plan: "Max 5x".into(),
            window: Some(45.0),
            week: 80.0,
            week_used: Some(80.0),
            week_resets: "Mon 14 07:00".into(),
            ..Line::default()
        }),
        ..usage
    };
    let mut read = serde_json::json!({
        "settings": settings,
        "usage": usage,
        "quota": quota,
        "quota_history": [],
    });
    Chart::fill_in(&mut read, &TimeZone::system());
    read
}

fn card_harness(read: serde_json::Value) -> egui_kittest::Harness<'static> {
    let mut board = Board::new(read);
    let mut harness =
        prw_ui::kit_harness::builder(&prw_ui::theme::SPRING_NIGHT, prw_dev::fonts::Fonts::install)
            .with_size(vec2(900.0, 900.0))
            .with_pixels_per_point(2.0)
            .build_ui(move |ui| UsageCard::usage(ui, &mut board));
    harness.run_ok();
    harness
}

#[test]
fn ready_pool_is_in_use_with_no_waits_pill() {
    use egui_kittest::kittest::Queryable;
    let settings = pool_order(&[CLAUDE_POOL, Step::Subscription]);
    let read = pool_card_read(&settings, Usage::default());
    let harness = card_harness(read);
    assert!(harness.query_by_label("Antigravity Claude").is_some());
    assert!(harness.query_by_label("in use").is_some());
    assert!(harness
        .query_by_label("Waits for room until Fri 17:02")
        .is_none());
    assert!(harness.query_by_label("Max 5x").is_none());
}

#[test]
fn resting_pool_hands_the_card_to_the_next_step() {
    use egui_kittest::kittest::Queryable;
    let mut settings = pool_order(&[CLAUDE_POOL, Step::Subscription]);
    rest(&mut settings, CLAUDE_POOL);
    let mut read = pool_card_read(&settings, Usage::default());
    read["quota"]["limits"][0]["left"] = serde_json::json!(0);
    let harness = card_harness(read);
    assert!(harness.query_by_label("Max 5x").is_some());
    assert!(harness.query_by_label("in use").is_none());
    assert!(harness
        .query_by_label_contains("100.0 % week used · back")
        .is_some());
}

#[test]
fn held_pool_hands_the_card_to_the_next_step() {
    use egui_kittest::kittest::Queryable;
    let mut settings = pool_order(&[CLAUDE_POOL, Step::Subscription]);
    settings.orders.gate_fallback = true;
    let mut usage = Usage::default();
    hold(&mut settings, &mut usage, CLAUDE_POOL);
    let harness = card_harness(pool_card_read(&settings, usage));
    assert!(harness.query_by_label("Max 5x").is_some());
    assert!(harness.query_by_label("in use").is_none());
    assert!(harness
        .query_by_label("Waits for room until Fri 17:02")
        .is_none());
}

#[test]
fn every_step_waiting_names_the_first_and_shows_its_wait() {
    use egui_kittest::kittest::Queryable;
    let mut settings = pool_order(&[CLAUDE_POOL, Step::Subscription]);
    settings.held.week_full = true;
    let mut usage = Usage::default();
    hold(&mut settings, &mut usage, CLAUDE_POOL);
    let mut read = pool_card_read(&settings, usage);
    read["usage"]["line"]["Ok"]["week"] = serde_json::json!(100.0);
    read["usage"]["line"]["Ok"]["week_used"] = serde_json::json!(100.0);
    let harness = card_harness(read);
    assert!(harness.query_by_label("Antigravity Claude").is_some());
    assert!(harness.query_by_label("in use").is_some());
    assert!(harness
        .query_by_label_contains("100.0 % week used")
        .is_some());
    assert!(harness
        .query_by_label("Waits for room until Fri 17:02")
        .is_some());
}

#[test]
fn pool_card_shows_week_day_toggle_and_renders_day_view() {
    use egui_kittest::kittest::Queryable;
    let now = Timestamp::now();
    let refill = Timestamp::from_second(now.as_second() + 3 * 24 * 3600)
        .unwrap()
        .to_string();
    let quota = Quota {
        at: now.as_second(),
        limits: vec![prw_dev::reader::quota::Limit {
            family: "Gemini".into(),
            span: Span::Week,
            left: Some(60.0),
            refill,
        }],
        error: None,
    };
    let settings = pool_order(&[GEMINI_POOL, Step::Subscription]);
    let mut read = serde_json::json!({
        "settings": settings,
        "usage": Usage::default(),
        "quota": quota,
        "quota_history": [],
        "agy_series": {
            "points": [[0.0, 0.0], [50.0, 40.0]],
            "builds": [[0.0, 0.0], [50.0, 20.0]],
            "prwatch": [[0.0, 0.0], [50.0, 10.0]],
        },
    });
    Chart::fill_in(&mut read, &TimeZone::system());
    let mut board = Board::new(read.clone());
    let mut week =
        prw_ui::kit_harness::builder(&prw_ui::theme::SPRING_NIGHT, prw_dev::fonts::Fonts::install)
            .with_size(vec2(900.0, 900.0))
            .with_pixels_per_point(2.0)
            .build_ui(move |ui| UsageCard::body(ui, &mut board));
    week.run_ok();
    assert!(week.query_by_label("Week").is_some());
    assert!(week.query_by_label("Day").is_some());
    week.get_by_label("Day").click();
    week.run();
    assert!(week.query_by_label("Back to the week").is_some());

    let mut day_board = Board::new(read);
    day_board.picks.insert("chart".into(), "Day".into());
    let mut day =
        prw_ui::kit_harness::builder(&prw_ui::theme::SPRING_NIGHT, prw_dev::fonts::Fonts::install)
            .with_size(vec2(900.0, 900.0))
            .with_pixels_per_point(2.0)
            .build_ui(move |ui| UsageCard::body(ui, &mut day_board));
    day.run_ok();
    assert!(day.query_by_label("Back to the week").is_some());
    assert!(day.query_all_by_label("Builds").count() >= 2);
    assert!(day.query_all_by_label("PR Watch").count() >= 2);
    assert!(day.query_all_by_label("Your sessions").count() >= 2);
}

#[test]
fn agy_transcripts_split_pool_series_and_day_table_by_caller() {
    use prw_dev::reader::series::{agy_split, read_agy_rows, AgyWindow};
    use prw_dev::reader::Kept;
    let dir = std::env::temp_dir().join(format!(
        "prw-agy-split-{}-{}",
        std::process::id(),
        Timestamp::now().as_nanosecond()
    ));
    let tools = dir.join("tools");
    let dev_home = prw_dev::cmds::devhome::DevHome::of(&tools);
    let sessions_dir = dev_home.join("sessions");
    let brain = dir.join("brain");
    std::fs::create_dir_all(&sessions_dir).unwrap();
    std::fs::create_dir_all(&brain).unwrap();

    let tz = TimeZone::system();
    let now_ts = Timestamp::now().as_second();
    let end = now_ts + 3 * 24 * 3600 - 4 * 3600;
    let start = end - 7 * 24 * 3600;
    let t1 = now_ts - 3600;
    let t2 = now_ts - 1800;
    let t3 = now_ts - 900;

    let sid_stamp = Timestamp::from_second(t1)
        .unwrap()
        .to_zoned(tz.clone())
        .strftime("%Y%m%d-%H%M%S")
        .to_string();
    std::fs::write(
        sessions_dir.join(format!("{sid_stamp}-build.txt.sid")),
        "sid-build\n",
    )
    .unwrap();

    let db_path = dir.join("pr-watch.db");
    {
        let db = prw_store::store::open(&db_path).unwrap();
        db.write(|tx| {
            tx.exec(
                "INSERT INTO sessions (id, kind, key, pr, job, host, claude, since, state) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
                ("s1", "review", "k1", "org/repo#1", "j1", "github.com", "sid-prw", t1, "done"),
            )?;
            Ok::<_, anyhow::Error>(())
        })
        .unwrap();
    }

    let write_log = |sid: &str, at: i64, input: u64, output: u64| {
        let log_dir = brain.join(sid).join(".system_generated/logs");
        std::fs::create_dir_all(&log_dir).unwrap();
        let ts = Timestamp::from_second(at).unwrap().to_string();
        let line = serde_json::json!({
            "step_index": 1,
            "created_at": ts,
            "type": "PLANNER_RESPONSE",
            "model": "gemini-2.5-pro",
            "input_tokens": input,
            "output_tokens": output,
            "content": "ok"
        });
        std::fs::write(log_dir.join("transcript_full.jsonl"), format!("{line}\n")).unwrap();
    };
    write_log("sid-build", t1, 500, 100);
    write_log("sid-prw", t2, 200, 100);
    write_log("sid-user", t3, 100, 0);

    let mut kept = Kept::default();
    let rows = read_agy_rows(
        &mut kept,
        &tools,
        &brain,
        &db_path,
        AgyWindow {
            pool: Pool::Gemini,
            start,
            end,
        },
        &tz,
    );
    assert_eq!(rows.len(), 3);

    let raw = vec![(now_ts, 40.0)];
    let split = agy_split(&raw, &rows, start, end).unwrap();
    assert_eq!(split.points.last().unwrap()[1], 40.0);
    assert!(split.builds.last().unwrap()[1] > 0.0);
    assert!(split.prwatch.last().unwrap()[1] > 0.0);

    let refill = Timestamp::from_second(end).unwrap().to_string();
    let quota = Quota {
        at: now_ts,
        limits: vec![prw_dev::reader::quota::Limit {
            family: "Gemini".into(),
            span: Span::Week,
            left: Some(60.0),
            refill,
        }],
        error: None,
    };
    let now_zoned = Timestamp::from_second(now_ts).unwrap().to_zoned(tz.clone());
    let u = PaceView::pool_with_split(
        &Usage::default(),
        Pool::Gemini,
        Some(&quota),
        &[],
        Some(split),
        &now_zoned,
    );
    let series = u.series().unwrap();
    assert!(series.builds.last().unwrap()[1] > 0.0);
    assert!(series.prwatch.last().unwrap()[1] > 0.0);

    let chart = Chart::of(&serde_json::json!({}), &u, &tz);
    let days = chart["days"].as_array().unwrap();
    let today = days
        .iter()
        .find(|d| d["today"].as_bool() == Some(true))
        .unwrap();
    let total = &today["who"]["total"];
    assert!(total["builds"].as_f64().unwrap() > 0.0, "{total}");
    assert!(total["prwatch"].as_f64().unwrap() > 0.0, "{total}");
    assert!(total["sessions"].as_f64().unwrap() > 0.0, "{total}");
    assert!(today["who"]["bands"]["builds"].as_array().unwrap().len() >= 2);
    assert!(today["who"]["bands"]["prwatch"].as_array().unwrap().len() >= 2);
    assert!(today["who"]["bands"]["all"].as_array().unwrap().len() >= 2);

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn pool_day_name_matches_day_start_for_offset_reset_minutes() {
    use prw_dev::weekchart::WeekChart;
    let tz = TimeZone::system();

    let check = |year: i16,
                 month: i8,
                 day: i8,
                 hour: i8,
                 minute: i8,
                 expected_first: &str,
                 expected_second: &str| {
        let end_z = jiff::civil::date(year, month, day)
            .at(hour, minute, 0, 0)
            .to_zoned(tz.clone())
            .unwrap();
        let end = end_z.timestamp().as_second();
        let start = end - 7 * 24 * 3600;
        let now_ts = start + 2 * 24 * 3600 + 3600;
        let now_z = Timestamp::from_second(now_ts).unwrap().to_zoned(tz.clone());
        let refill = end_z.timestamp().to_string();
        let history = vec![prw_dev::reader::quota::QuotaReading {
            at: start + 3600,
            limits: vec![prw_dev::reader::quota::Limit {
                family: "Gemini".into(),
                span: Span::Week,
                left: Some(90.0),
                refill: refill.clone(),
            }],
        }];
        let quota = Quota {
            at: now_ts,
            limits: vec![prw_dev::reader::quota::Limit {
                family: "Gemini".into(),
                span: Span::Week,
                left: Some(60.0),
                refill,
            }],
            error: None,
        };
        let u = PaceView::pool(
            &Usage::default(),
            Pool::Gemini,
            Some(&quota),
            &history,
            &now_z,
        );
        let chart = Chart::of(&serde_json::json!({}), &u, &tz);
        let days = chart["days"].as_array().unwrap();
        assert_eq!(WeekChart::day_name(&u, &days[0]), expected_first);
        assert_eq!(WeekChart::day_name(&u, &days[1]), expected_second);
    };

    check(2026, 12, 14, 10, 6, "Mon 7 Dec", "Tue 8 Dec");
    check(2026, 12, 14, 23, 45, "Mon 7 Dec", "Tue 8 Dec");

    let fallback_usage = Usage {
        pace_line: Some(prw_dev::reader::usage::PaceLine {
            from: "2026-12-07T07:00:00+02:00".into(),
            to: "2026-12-14T07:00:00+02:00".into(),
            now: "2026-12-09T07:00:00+02:00".into(),
        }),
        ..Usage::default()
    };
    assert_eq!(
        WeekChart::day_name(&fallback_usage, &serde_json::json!({"from": 0.0})),
        "Mon 7 Dec"
    );
}

#[test]
fn agy_split_keeps_rows_across_flat_polls_and_ignores_jitter() {
    use prw_dev::reader::series::{agy_split, AgyRow, Caller};
    let start = 0;
    let end = 7 * 24 * 3600;
    let raw = vec![
        (300, 10.0),
        (600, 10.0),
        (900, 10.0),
        (1200, 10.0),
        (1500, 11.0),
        (1800, 10.0),
        (2100, 11.0),
        (2400, 12.0),
    ];
    let rows = vec![
        AgyRow {
            at: 100,
            units: 100.0,
            pool: Pool::Gemini,
            caller: Caller::Builds,
        },
        AgyRow {
            at: 700,
            units: 300.0,
            pool: Pool::Gemini,
            caller: Caller::Builds,
        },
        AgyRow {
            at: 1000,
            units: 100.0,
            pool: Pool::Gemini,
            caller: Caller::PrWatch,
        },
        AgyRow {
            at: 2000,
            units: 100.0,
            pool: Pool::Gemini,
            caller: Caller::Builds,
        },
    ];
    let split = agy_split(&raw, &rows, start, end).unwrap();
    assert_eq!(split.points.last().unwrap()[1], 12.0);
    assert_eq!(split.builds.last().unwrap()[1], 11.75);
    assert_eq!(split.prwatch.last().unwrap()[1], 0.25);
}

#[test]
fn read_agy_rows_prunes_stale_and_removed_cache_entries() {
    use prw_dev::reader::series::{read_agy_rows, AgyWindow};
    use prw_dev::reader::Kept;
    let dir = std::env::temp_dir().join(format!(
        "prw-agy-prune-{}-{}",
        std::process::id(),
        Timestamp::now().as_nanosecond()
    ));
    let tools = dir.join("tools");
    let dev_home = prw_dev::cmds::devhome::DevHome::of(&tools);
    let brain = dir.join("brain");
    let db_path = dir.join("missing.db");
    std::fs::create_dir_all(&brain).unwrap();

    let tz = TimeZone::system();
    let now_ts = Timestamp::now().as_second();
    let write_log = |sid: &str, at: i64| {
        let log_dir = brain.join(sid).join(".system_generated/logs");
        std::fs::create_dir_all(&log_dir).unwrap();
        let ts = Timestamp::from_second(at).unwrap().to_string();
        let line = serde_json::json!({
            "step_index": 1,
            "created_at": ts,
            "type": "PLANNER_RESPONSE",
            "model": "gemini-2.5-pro",
            "input_tokens": 100,
            "output_tokens": 50,
            "content": "ok"
        });
        std::fs::write(log_dir.join("transcript_full.jsonl"), format!("{line}\n")).unwrap();
    };
    write_log("sid-keep", now_ts - 60);
    write_log("sid-removed", now_ts - 60);

    let cache_file = dev_home.join("usage/agy-usage-cache.json");
    let read_keys = || -> Vec<String> {
        let text = std::fs::read_to_string(&cache_file).unwrap();
        let map: serde_json::Map<String, serde_json::Value> = serde_json::from_str(&text).unwrap();
        map.keys().cloned().collect()
    };

    let mut kept = Kept::default();
    let window = AgyWindow {
        pool: Pool::Gemini,
        start: now_ts - 3600,
        end: now_ts + 3600,
    };
    let rows = read_agy_rows(&mut kept, &tools, &brain, &db_path, window, &tz);
    assert_eq!(rows.len(), 2);
    assert_eq!(read_keys(), vec!["sid-keep", "sid-removed"]);

    std::fs::remove_dir_all(brain.join("sid-removed")).unwrap();
    let rows = read_agy_rows(&mut kept, &tools, &brain, &db_path, window, &tz);
    assert_eq!(rows.len(), 1);
    assert_eq!(read_keys(), vec!["sid-keep"]);

    let future = AgyWindow {
        pool: Pool::Gemini,
        start: now_ts + 3600,
        end: now_ts + 7200,
    };
    let rows = read_agy_rows(&mut kept, &tools, &brain, &db_path, future, &tz);
    assert_eq!(rows, vec![]);
    assert_eq!(read_keys(), Vec::<String>::new());

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn api_source_shows_api_figures_hides_extra_credit_and_off_rows() {
    use egui_kittest::kittest::Queryable;

    let mut settings = Settings {
        on: Masters::SUBSCRIPTION.with(Step::Api, true),
        ..Settings::default()
    };
    settings.orders.build = vec![Step::Api];
    settings.orders.plan = vec![Step::Api];
    let usage = Usage {
        line: Ok(Line {
            plan: "Max 5x".into(),
            window: Some(45.0),
            week: 80.0,
            week_used: Some(80.0),
            extra_used: Some(12.4),
            extra_limit: Some(50.0),
            ..Line::default()
        }),
        credit: Ok(Some(prw_dev::reader::credit::Credit {
            week: 1.5,
            spent: 42.0,
        })),
        ..Usage::default()
    };
    let quota = Quota {
        at: Timestamp::now().as_second(),
        limits: vec![prw_dev::reader::quota::Limit {
            family: "Gemini".into(),
            span: Span::Week,
            left: Some(60.0),
            refill: "2026-12-12T22:06:00Z".into(),
        }],
        error: None,
    };
    let read = serde_json::json!({
        "settings": settings,
        "usage": usage,
        "quota": quota,
    });
    assert!(!prw_dev::runners::show_shares(
        &prw_dev::snapshot::Snapshot::of(&read)
    ));

    let facts = UsageCard::head_facts(&usage, Step::Api, Some(&quota));
    assert_eq!(facts[0].value, "Claude API credit");
    assert_eq!(facts[0].what, "in use");

    let mut board = Board::new(read.clone());
    let harness =
        prw_ui::kit_harness::builder(&prw_ui::theme::SPRING_NIGHT, prw_dev::fonts::Fonts::install)
            .with_size(vec2(900.0, 500.0))
            .with_pixels_per_point(2.0)
            .build_ui(move |ui| {
                prw_dev::header::Header::show(ui, &mut board);
                UsageCard::body(ui, &mut board);
            });
    let mut h = harness;
    h.run_ok();
    assert!(h.query_by_label("$1.50").is_some());
    assert!(h.query_by_label("$42").is_some());
    assert!(h.query_by_label("Builds may use").is_none());
    assert!(h.query_by_label("Extra usage").is_none());
    assert!(h.query_by_label("Antigravity Gemini").is_none());
    assert!(h.query_by_label("Claude").is_some());
}

#[test]
fn day_split_and_day_view_render_without_three_caller_zeros_when_who_null() {
    use egui_kittest::kittest::Queryable;

    let day = serde_json::json!({
        "start": 1_700_000_000_000.0,
        "from": 0.0,
        "to": 14.0,
        "base": 10.0,
        "floor": 10.0,
        "high": 30.0,
        "today": true,
        "used": [[0.0, 10.0], [7.0, 18.0]],
        "calendar": [[0.0, 10.0], [14.0, 24.0]],
        "allowed": [[0.0, 10.0], [14.0, 26.0]],
        "who": null,
    });
    let u = Usage {
        line: Ok(Line {
            week: 18.0,
            week_used: Some(18.0),
            week_resets: "Mon 07:00".into(),
            ..Line::default()
        }),
        chart: serde_json::json!({ "days": [day.clone()] }),
        ..Usage::default()
    };
    let read = serde_json::json!({ "usage": u });
    let mut board = Board::new(read);
    let mut h =
        prw_ui::kit_harness::builder(&prw_ui::theme::SPRING_NIGHT, prw_dev::fonts::Fonts::install)
            .with_size(vec2(900.0, 700.0))
            .with_pixels_per_point(2.0)
            .build_ui(move |ui| {
                prw_dev::weekchart::WeekChart::day_split(ui, &u, &day);
                prw_dev::dayview::DayView::day(ui, &mut board, &u);
            });
    h.run_ok();
    assert!(h.query_by_label("Builds").is_none());
    assert!(h.query_by_label("PR Watch").is_none());
    assert!(h.query_by_label("Your sessions").is_none());
    assert!(h.query_by_label_contains("The week allowed").is_some());
}

#[test]
fn board_reading_refills_pace_view_on_settings_change() {
    let now = Timestamp::now();
    let refill = Timestamp::from_second(now.as_second() + 3 * 24 * 3600)
        .unwrap()
        .to_string();
    let quota = Quota {
        at: now.as_second(),
        limits: vec![prw_dev::reader::quota::Limit {
            family: "Gemini".into(),
            span: Span::Week,
            left: Some(60.0),
            refill,
        }],
        error: None,
    };
    let initial = serde_json::json!({
        "settings": Settings::default(),
        "usage": Usage {
            line: Ok(Line {
                week: 10.0,
                week_used: Some(10.0),
                ..Line::default()
            }),
            ..Usage::default()
        },
        "quota": quota,
        "quota_history": [],
    });
    let mut board = Board::new(initial.clone());
    let next_settings = pool_order(&[GEMINI_POOL, Step::Subscription]);
    let mut updated = initial;
    updated["settings"] = serde_json::json!(next_settings);
    board.reading(Ok(std::sync::Arc::new(prw_dev::snapshot::Snapshot::of(
        &updated,
    ))));
    assert_eq!(board.snap.pace_usage().pool, Some(Pool::Gemini));
}

#[test]
fn spend_lane_eta_uses_agy_pool_quota_pct() {
    use prw_dev::reader::estimate::{CostUnit, Estimate};
    use prw_dev::reader::queue::QueueRow;

    let now = Timestamp::now().as_second();
    let tz = TimeZone::system();
    let u = Usage {
        pool: Some(Pool::Gemini),
        pace_line: Some(prw_dev::reader::usage::PaceLine {
            from: Timestamp::from_second(now - 3600)
                .unwrap()
                .to_zoned(tz.clone())
                .strftime("%Y-%m-%dT%H:%M:%S")
                .to_string(),
            to: Timestamp::from_second(now + 6 * 24 * 3600)
                .unwrap()
                .to_zoned(tz.clone())
                .strftime("%Y-%m-%dT%H:%M:%S")
                .to_string(),
            now: Timestamp::from_second(now)
                .unwrap()
                .to_zoned(tz.clone())
                .strftime("%Y-%m-%dT%H:%M:%S")
                .to_string(),
        }),
        series: Ok(Some(WeekSeries {
            points: vec![[0.0, 0.0], [1.0, 2.0]],
            ..WeekSeries::default()
        })),
        ..Usage::default()
    };
    let row = QueueRow {
        source: Some(GEMINI_POOL),
        estimate: Some(Estimate {
            source: GEMINI_POOL,
            unit: CostUnit::QuotaPct,
            value: Some(4.0),
            has_fallback: false,
        }),
        ..QueueRow::default()
    };
    let read = serde_json::json!({
        "queues": {
            "tools": { "rows": [row] }
        }
    });
    let (count, eta) = prw_dev::spend::lane_eta(&read, &u, "tools", &tz);
    assert_eq!(count, 1);
    assert!(eta.is_some());
}

#[test]
fn body_names_the_active_source_for_claude_and_antigravity_pools() {
    use egui_kittest::kittest::Queryable;

    let cases = [
        (
            Settings {
                on: Masters::two(false, false),
                ..Settings::default()
            },
            "Claude subscription · in use",
        ),
        (
            pool_order(&[GEMINI_POOL, Step::Subscription]),
            "Antigravity Gemini · in use",
        ),
        (
            pool_order(&[CLAUDE_POOL, Step::Subscription]),
            "Antigravity Claude · in use",
        ),
    ];

    for (settings, expected) in cases {
        assert_eq!(
            UsageCard::source_heading(Sources::in_use(&settings)),
            expected
        );
        let read = pool_card_read(&settings, Usage::default());
        let mut board = Board::new(read);
        let mut harness = prw_ui::kit_harness::builder(
            &prw_ui::theme::SPRING_NIGHT,
            prw_dev::fonts::Fonts::install,
        )
        .with_size(vec2(900.0, 900.0))
        .with_pixels_per_point(2.0)
        .build_ui(move |ui| UsageCard::body(ui, &mut board));
        harness.run_ok();
        assert_eq!(
            harness
                .get_by_label("Build usage source")
                .value()
                .as_deref(),
            Some(Sources::AUTO_OPTION),
            "missing Use picker for {expected:?}"
        );
    }
}

#[test]
fn agy_split_ignores_downward_jitter_without_cliff() {
    use prw_dev::reader::series::{agy_split, AgyRow, Caller};
    let start = 0;
    let end = 7 * 24 * 3600;
    let raw = vec![(300, 23.0), (600, 22.5), (900, 22.8), (1200, 24.0)];
    let rows = vec![
        AgyRow {
            at: 100,
            units: 300.0,
            pool: Pool::Gemini,
            caller: Caller::Builds,
        },
        AgyRow {
            at: 200,
            units: 100.0,
            pool: Pool::Gemini,
            caller: Caller::PrWatch,
        },
        AgyRow {
            at: 1000,
            units: 100.0,
            pool: Pool::Gemini,
            caller: Caller::Builds,
        },
    ];
    let split = agy_split(&raw, &rows, start, end).unwrap();
    for pair in split.points.windows(2) {
        assert!(
            pair[1][1] >= pair[0][1],
            "non-monotonic points: {:?}",
            split.points
        );
    }
    assert_eq!(split.points.last().unwrap()[1], 24.0);
    assert_eq!(split.builds.last().unwrap()[1], 18.25);
    assert_eq!(split.prwatch.last().unwrap()[1], 5.75);
    assert!(split.falls.is_empty(), "falls={:?}", split.falls);
}

#[test]
fn agy_split_records_mid_week_refill_vertical_drop_and_scales_callers() {
    use prw_dev::reader::series::{agy_split, AgyRow, Caller, Fall};
    let start = 0;
    let end = 7 * 24 * 3600;
    let week = f64::from(7 * 24 * 3600);
    let x_of = |t: i32| f64::from(t) / week * 100.0;

    let raw = vec![(1000, 67.0), (2000, 67.0), (5000, 0.0), (6000, 5.3)];
    let rows = vec![
        AgyRow {
            at: 500,
            units: 300.0,
            pool: Pool::Gemini,
            caller: Caller::Builds,
        },
        AgyRow {
            at: 700,
            units: 200.0,
            pool: Pool::Gemini,
            caller: Caller::PrWatch,
        },
        AgyRow {
            at: 5500,
            units: 300.0,
            pool: Pool::Gemini,
            caller: Caller::Builds,
        },
        AgyRow {
            at: 5700,
            units: 200.0,
            pool: Pool::Gemini,
            caller: Caller::PrWatch,
        },
    ];
    let split = agy_split(&raw, &rows, start, end).unwrap();
    let drop_x = x_of(5000);
    let drop_idx = split
        .points
        .windows(2)
        .position(|w| {
            (w[0][0] - drop_x).abs() < 1e-9
                && (w[1][0] - drop_x).abs() < 1e-9
                && (w[0][1] - 67.0).abs() < 1e-9
                && w[1][1].abs() < 1e-9
        })
        .expect("vertical drop [x, 67.0] -> [x, 0.0]");
    assert_eq!(split.builds[drop_idx][1], 40.2);
    assert_eq!(split.builds[drop_idx + 1][1], 0.0);
    assert_eq!(split.prwatch[drop_idx][1], 26.8);
    assert_eq!(split.prwatch[drop_idx + 1][1], 0.0);
    assert_eq!(split.points.last().unwrap()[1], 5.3);
    assert_eq!(split.builds.last().unwrap()[1], 3.18);
    assert_eq!(split.prwatch.last().unwrap()[1], 2.12);
    assert_eq!(
        split.falls,
        vec![Fall {
            x: drop_x,
            before: 67.0,
            after: 0.0,
            estimate: false,
        }]
    );

    let partial_raw = vec![(1000, 60.0), (3000, 30.0), (4000, 40.0)];
    let partial_rows = vec![
        AgyRow {
            at: 400,
            units: 200.0,
            pool: Pool::Gemini,
            caller: Caller::Builds,
        },
        AgyRow {
            at: 500,
            units: 100.0,
            pool: Pool::Gemini,
            caller: Caller::PrWatch,
        },
        AgyRow {
            at: 600,
            units: 100.0,
            pool: Pool::Gemini,
            caller: Caller::Sessions,
        },
        AgyRow {
            at: 3500,
            units: 100.0,
            pool: Pool::Gemini,
            caller: Caller::Builds,
        },
    ];
    let partial = agy_split(&partial_raw, &partial_rows, start, end).unwrap();
    let p_drop_x = x_of(3000);
    let p_idx = partial
        .points
        .windows(2)
        .position(|w| {
            (w[0][0] - p_drop_x).abs() < 1e-9
                && (w[1][0] - p_drop_x).abs() < 1e-9
                && (w[0][1] - 60.0).abs() < 1e-9
                && (w[1][1] - 30.0).abs() < 1e-9
        })
        .expect("partial vertical drop [x, 60.0] -> [x, 30.0]");
    assert_eq!(partial.builds[p_idx][1], 30.0);
    assert_eq!(partial.builds[p_idx + 1][1], 15.0);
    assert_eq!(partial.prwatch[p_idx][1], 15.0);
    assert_eq!(partial.prwatch[p_idx + 1][1], 7.5);
    assert_eq!(partial.points.last().unwrap()[1], 40.0);
    assert_eq!(partial.builds.last().unwrap()[1], 25.0);
    assert_eq!(partial.prwatch.last().unwrap()[1], 7.5);
    assert_eq!(
        partial.falls,
        vec![Fall {
            x: p_drop_x,
            before: 60.0,
            after: 30.0,
            estimate: false,
        }]
    );
}

#[test]
fn pace_view_pool_with_split_forwards_falls_and_post_refill_day_bars() {
    use prw_dev::reader::series::{agy_split, AgyRow, Caller};
    use prw_types::usagesums::UsageSums;

    let tz = TimeZone::UTC;
    let start = 1_700_000_000_i64;
    let end = start + 7 * 24 * 3600;
    let day = start + 5 * 24 * 3600;
    let refill_at = day + 2 * 3600;
    let now_ts = day + 4 * 3600;
    let raw = vec![(day + 1800, 67.0), (refill_at, 0.0), (now_ts, 5.3)];
    let rows = vec![
        AgyRow {
            at: day + 900,
            units: 100.0,
            pool: Pool::Gemini,
            caller: Caller::Builds,
        },
        AgyRow {
            at: day + 3 * 3600 + 1800,
            units: 100.0,
            pool: Pool::Gemini,
            caller: Caller::Builds,
        },
    ];
    let split = agy_split(&raw, &rows, start, end).unwrap();
    let refill = Timestamp::from_second(end).unwrap().to_string();
    let quota = Quota {
        at: now_ts,
        limits: vec![prw_dev::reader::quota::Limit {
            family: "Gemini".into(),
            span: Span::Week,
            left: Some(94.7),
            refill,
        }],
        error: None,
    };
    let now_z = Timestamp::from_second(now_ts).unwrap().to_zoned(tz.clone());
    let u = PaceView::pool_with_split(
        &Usage::default(),
        Pool::Gemini,
        Some(&quota),
        &[],
        Some(split),
        &now_z,
    );
    let line = u.line().unwrap();
    assert!((line.week - 5.3).abs() < 1e-9, "week={}", line.week);
    assert_eq!(line.week_used, Some(5.3));

    let series = u.series().unwrap();
    assert_eq!(series.falls.len(), 1, "falls={:?}", series.falls);
    assert_eq!(series.falls[0].before, 67.0);
    assert_eq!(series.falls[0].after, 0.0);
    assert!(!series.falls[0].estimate);
    assert!((UsageSums::gave_back(&series.points, 0.0, 100.0) - 67.0).abs() < 1e-6);
    assert!((UsageSums::climb(&series.points, series.falls[0].x, 100.0) - 5.3).abs() < 1e-6);

    let chart = Chart::of(&serde_json::json!({}), &u, &tz);
    let today = chart["days"]
        .as_array()
        .unwrap()
        .iter()
        .find(|d| d["today"].as_bool() == Some(true))
        .unwrap();
    let who = &today["who"];
    assert!(
        (who["gave_back"].as_f64().unwrap() - 67.0).abs() < 1e-6,
        "{who}"
    );
    let post_hour = who["hours"][3]["all"].as_f64().unwrap();
    assert!((post_hour - 5.3).abs() < 1e-6, "hours={}", who["hours"]);
}

#[test]
fn raw_week_points_excludes_prior_refill_window() {
    use prw_dev::paceview::raw_week_points;
    use prw_dev::reader::quota::{Limit, Quota, QuotaReading, Span};

    let start = 1_700_000_000;
    let end = start + 7 * 24 * 3600;
    let ts = |s: i64| Timestamp::from_second(s).unwrap().to_string();
    let limit = |left: f64, refill: String| Limit {
        family: "Gemini".into(),
        span: Span::Week,
        left: Some(left),
        refill,
    };
    let history = vec![
        QuotaReading {
            at: start + 100,
            limits: vec![limit(40.0, ts(end - 120))],
        },
        QuotaReading {
            at: start + 200,
            limits: vec![limit(90.0, ts(end + 30))],
        },
        QuotaReading {
            at: start + 300,
            limits: vec![limit(85.0, String::new())],
        },
    ];
    let stale_quota = Quota {
        at: start + 400,
        limits: vec![limit(50.0, ts(end - 3600))],
        error: None,
    };
    let got = raw_week_points(Pool::Gemini, Some(&stale_quota), &history, start, end);
    assert_eq!(got, vec![(start + 200, 10.0), (start + 300, 15.0)]);
}

#[test]
fn week_legend_and_limit_marks_use_violet_for_pause() {
    use prw_dev::limitmarks::LimitMarks;
    use prw_dev::weekchart::WeekChart;
    use prw_ui::theme::SPRING_NIGHT;

    let u = Usage {
        series: Ok(Some(prw_dev::reader::series::WeekSeries {
            points: vec![[50.0, 30.0]],
            opens: 0.0,
            days: vec![],
            start: String::new(),
            builds: vec![],
            prwatch: vec![],
            extra: vec![],
            extra_cap: None,
            falls: vec![],
        })),
        chart: serde_json::json!({
            "limits": {
                "pause": [[0.0, 10.0], [100.0, 60.0]]
            }
        }),
        ..Usage::default()
    };
    let legend = WeekChart::legend(&u, &SPRING_NIGHT);
    let pause_swatch = legend
        .iter()
        .find(|s| s.name == "Pause")
        .expect("Pause swatch in legend");
    assert_eq!(pause_swatch.colour, SPRING_NIGHT.violet);

    let tags = LimitMarks::tags(&u, &SPRING_NIGHT);
    assert_eq!(tags[0].colour, SPRING_NIGHT.violet);
    assert_eq!(tags[0].words, "Pause 35 %");

    let rows = WeekChart::limit_rows(&u, 50.0, &SPRING_NIGHT);
    let (_, _, pause_row_colour) = rows
        .iter()
        .find(|(name, _, _)| *name == "Pause")
        .expect("Pause row in limit_rows");
    assert_eq!(*pause_row_colour, SPRING_NIGHT.violet);
}

#[test]
fn limit_marks_tags_name_each_line_and_fit_left_of_plot() {
    use eframe::egui;
    use prw_dev::limitmarks::LimitMarks;
    use prw_ui::theme::SPRING_NIGHT;
    use prw_ui::weekchart::{WeekChart as SharedWeekChart, WeekPlot};
    use std::cell::RefCell;
    use std::rc::Rc;

    let u = Usage {
        series: Ok(Some(prw_dev::reader::series::WeekSeries {
            points: vec![[50.0, 30.0]],
            opens: 0.0,
            days: vec![],
            start: String::new(),
            builds: vec![],
            prwatch: vec![],
            extra: vec![],
            extra_cap: None,
            falls: vec![],
        })),
        chart: serde_json::json!({
            "limits": {
                "pause": [[0.0, 82.5], [100.0, 82.5]],
                "go_on": [[0.0, 79.5], [100.0, 79.5]]
            },
            "steps": [
                {"from": 0.0, "to": 100.0, "y": 7.7}
            ],
            "week_room": {
                "y": 4.9,
                "words": "4.9 % until 00:06"
            }
        }),
        ..Usage::default()
    };
    let tags = LimitMarks::tags(&u, &SPRING_NIGHT);
    assert_eq!(
        tags.iter().map(|t| t.words.as_str()).collect::<Vec<_>>(),
        [
            "Pause 82.5 %",
            "Builds go on 79.5 %",
            "Builds stop 7.7 %",
            "4.9 % until 00:06",
        ]
    );
    assert_eq!(tags[0].colour, SPRING_NIGHT.violet);
    assert_eq!(tags[1].colour, SPRING_NIGHT.green);
    assert_eq!(tags[2].colour, SPRING_NIGHT.red);

    let seen = Rc::new(RefCell::new(None::<(egui::Rect, Vec<egui::Rect>)>));
    let out = Rc::clone(&seen);
    let mut h = egui_kittest::Harness::builder()
        .with_size(egui::vec2(520.0, 260.0))
        .with_pixels_per_point(2.0)
        .build_ui(move |ui| {
            prw_ui::theme::install(ui.ctx(), &SPRING_NIGHT);
            prw_dev::fonts::Fonts::install(ui.ctx());
            let plot = WeekPlot {
                id: "limit-tags-fit",
                top: 104.0,
                week_colour: SPRING_NIGHT.amber,
                day_marks: vec![],
                lit_day: None,
                staircase: vec![],
                daily_ladder: vec![],
                week_line: vec![],
                quiet_from: None,
                pause_line: vec![],
                go_on_line: vec![],
                spend: None,
                ring: None,
                extra: vec![],
                extra_label: None,
                allowed: None,
                prwatch: vec![],
                builds: vec![],
                used: vec![[0.0, 0.0], [50.0, 30.0]],
                ahead: vec![],
                run_out: None,
                five_h_limit: None,
                lit_line: None,
                tags: tags.clone(),
            };
            let shown = SharedWeekChart::show(ui, &plot);
            *out.borrow_mut() = Some((shown.response.rect, shown.tag_rects));
        });
    h.run_steps(2);
    let (plot, rects) = seen.borrow().clone().expect("week chart drawn");
    assert_eq!(rects.len(), 4);
    assert!(
        rects.iter().all(|r| r.max.x <= plot.left()),
        "tags {rects:?} overlap plot {plot:?}"
    );
}

#[test]
fn week_tone_uses_traffic_light_green_amber_red() {
    for (used, cal, want) in [
        (40.0, 50.0, Tone::Green),
        (50.0, 50.0, Tone::Green),
        (53.0, 50.0, Tone::Amber),
        (55.0, 50.0, Tone::Amber),
        (55.1, 50.0, Tone::Red),
        (100.0, 100.0, Tone::Red),
    ] {
        let mut u = Usage {
            line: Ok(Line {
                week_used: Some(used),
                calendar: Some(cal),
                ..Line::default()
            }),
            ..Usage::default()
        };
        u.gate.points = 5.0;
        assert_eq!(UsageCard::week_tone(&u), want, "used={used} cal={cal}");
    }
    assert_eq!(UsageCard::week_tone(&Usage::default()), Tone::Muted);
}

#[test]
fn light_week_legend_uses_mark_colours_guide_and_matching_estimate() {
    use prw_ui::themes::LIGHT;

    for (used, want_week) in [
        (40.0, LIGHT.green_mark),
        (52.0, LIGHT.amber_mark),
        (60.0, LIGHT.red_mark),
    ] {
        let mut u = Usage {
            line: Ok(Line {
                week_used: Some(used),
                calendar: Some(50.0),
                ..Line::default()
            }),
            series: Ok(Some(WeekSeries {
                points: vec![[0.0, 0.0], [50.0, used]],
                builds: vec![[0.0, 0.0], [50.0, 10.0]],
                prwatch: vec![[0.0, 0.0], [50.0, 5.0]],
                extra: vec![[90.0, 100.0], [100.0, 110.0]],
                ..WeekSeries::default()
            })),
            chart: serde_json::json!({
                "week_line": [[50.0, used], [100.0, 100.0]],
                "zig": [[50.0, used], [100.0, 95.0]],
                "limits": {
                    "pause": [[0.0, 5.0], [100.0, 100.0]],
                    "go_on": [[0.0, 0.0], [100.0, 95.0]],
                    "spend": {"base": [], "top": [], "label": "+5 %"},
                    "ring": [60.0, 60.0],
                },
            }),
            ..Usage::default()
        };
        u.gate.points = 5.0;
        let swatches = prw_dev::weekchart::WeekChart::legend(&u, &LIGHT);
        let colour = |name: &str| {
            swatches
                .iter()
                .find(|s| s.name == name)
                .map_or_else(|| panic!("missing swatch {name}"), |s| s.colour)
        };
        assert_eq!(colour("Week used"), want_week, "used={used}");
        assert_eq!(colour("Estimated usage"), want_week, "used={used}");
        assert_eq!(colour("Builds"), LIGHT.blue_mark);
        assert_eq!(colour("PR Watch"), LIGHT.prwatch_mark);
        assert_eq!(colour("Calendar"), LIGHT.guide);
        assert_eq!(colour("Daily budget"), LIGHT.amber_mark);
        assert_eq!(colour("Pace to reset"), LIGHT.blue_mark);
        assert_eq!(colour("Builds stop"), LIGHT.red_mark);
        assert_eq!(colour("Pause"), LIGHT.violet_mark);
        assert_eq!(colour("Go on"), LIGHT.green_mark);
        assert_eq!(colour("Spend now"), LIGHT.amber_mark);
        assert_eq!(colour("Builds go on"), LIGHT.green_mark);
    }
}
