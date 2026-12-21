use eframe::egui::vec2;
use egui_kittest::kittest::Queryable;
use jiff::tz::TimeZone;
use jiff::Timestamp;
use prw_dev::chart::Chart;
use prw_dev::cmds::usage::figures::Figures as Line;
use prw_dev::reader::quota::{Limit, Quota, Span};
use prw_dev::reader::series::WeekSeries;
use prw_dev::reader::settings::Settings;
use prw_dev::reader::sources::{Pool, Step, Way};
use prw_dev::reader::usage::{PaceLine, Usage};
use prw_dev::session::masters::Masters;
use prw_dev::usage::UsageCard;
use prw_dev::Board;
use prw_ui::theme::{Palette, SPRING_NIGHT};
use prw_ui::themes::LIGHT;
use serde_json::json;

fn agy_gemini_read(with_5h: bool) -> serde_json::Value {
    let tz = TimeZone::get("UTC").unwrap();
    let now: Timestamp = "2026-12-10T20:30:00Z".parse().unwrap();
    let reset_5h = "2026-12-10T22:19:00Z";
    let reset_week = "2026-12-12T07:00:00Z";
    let mut limits = vec![Limit {
        family: "Gemini".into(),
        span: Span::Week,
        left: Some(38.0),
        refill: reset_week.into(),
    }];
    if with_5h {
        limits.push(Limit {
            family: "Gemini".into(),
            span: Span::FiveHours,
            left: Some(80.0),
            refill: reset_5h.into(),
        });
    }
    let quota = Quota {
        at: now.as_second(),
        limits,
        error: None,
    };
    let mut settings = Settings {
        on: Masters::two(false, true),
        ..Settings::default()
    };
    settings.orders.build = vec![
        Step::Agy(Pool::Gemini, Way::Subscription),
        Step::Subscription,
    ];
    settings.orders.plan = settings.orders.build.clone();
    let mut read = json!({
        "settings": settings,
        "usage": Usage::default(),
        "quota": quota,
        "quota_history": [],
        "agy_series": {
            "points": [[0.0, 0.0], [70.0, 42.0], [77.0, 48.0], [79.5, 62.0]],
            "builds": [[0.0, 0.0], [70.0, 20.0], [77.0, 23.0], [79.5, 31.0]],
            "prwatch": [[0.0, 0.0], [70.0, 10.0], [77.0, 11.0], [79.5, 14.0]],
        },
    });
    Chart::fill_in(&mut read, &tz);
    read
}

fn claude_read(with_5h: bool) -> serde_json::Value {
    let tz = TimeZone::get("UTC").unwrap();
    let reset_5h: Timestamp = "2026-12-10T22:19:00Z".parse().unwrap();
    let line = Line {
        plan: "Max 5x".into(),
        window: with_5h.then_some(20.0),
        window_resets: if with_5h {
            "22:19".into()
        } else {
            String::new()
        },
        window_reset_at: with_5h.then(|| reset_5h.as_millisecond()),
        week: 62.0,
        week_used: Some(62.0),
        week_resets: "Sat 12 07:00".into(),
        calendar: Some(79.5),
        pace: "17.5 % to spare".into(),
        no_window: !with_5h,
        ..Line::default()
    };
    let series = WeekSeries {
        start: "2026-12-05T07:00:00+00:00".into(),
        points: vec![[0.0, 0.0], [70.0, 42.0], [77.0, 48.0], [79.5, 62.0]],
        builds: vec![[0.0, 0.0], [70.0, 20.0], [77.0, 23.0], [79.5, 31.0]],
        prwatch: vec![[0.0, 0.0], [70.0, 10.0], [77.0, 11.0], [79.5, 14.0]],
        opens: 92.8,
        days: vec!["Sat", "Sun", "Mon", "Tue", "Wed", "Thu", "Fri"]
            .into_iter()
            .map(String::from)
            .collect(),
        ..WeekSeries::default()
    };
    let usage = Usage {
        line: Ok(line),
        series: Ok(Some(series)),
        pace_line: Some(PaceLine {
            from: "2026-12-05T07:00:00".into(),
            to: "2026-12-12T07:00:00".into(),
            now: "2026-12-10T20:30:00".into(),
        }),
        ..Usage::default()
    };
    let settings = Settings {
        on: Masters::two(false, false),
        ..Settings::default()
    };
    let mut read = json!({
        "settings": settings,
        "usage": usage,
    });
    Chart::fill_in(&mut read, &tz);
    read
}

fn harness(
    read: serde_json::Value,
    palette: &'static Palette,
    chart: &str,
) -> egui_kittest::Harness<'static> {
    let mut board = Board::new(read);
    board.picks.insert("chart".into(), chart.into());
    let mut h = prw_ui::kit_harness::builder(palette, prw_dev::fonts::Fonts::install)
        .with_size(vec2(900.0, 900.0))
        .with_pixels_per_point(2.0)
        .build_ui(move |ui| UsageCard::body(ui, &mut board));
    h.run_ok();
    h
}

#[test]
fn agy_gemini_shows_5h_view_and_day_span_in_dark_and_light() {
    for palette in [&SPRING_NIGHT, &LIGHT] {
        let mut h = harness(agy_gemini_read(true), palette, "Week");
        assert!(h.query_by_label("Week").is_some());
        assert!(h.query_by_label("Day").is_some());
        assert!(h.query_by_label("5h").is_some());

        h.get_by_label("5h").click();
        h.run_ok();
        assert!(h.query_by_label("5h used").is_some());
        assert!(h.query_by_label("5h pace").is_some());
        assert!(h.query_by_label_contains("of 5h window used").is_some());
        assert!(h.query_all_by_label_contains("Resets 22:19").count() >= 2);

        h.get_by_label("Day").click();
        h.run_ok();
        assert!(h.query_by_label("Active 5h").is_some());
        assert!(h
            .query_by_label_contains("Active 5h window (17:19")
            .is_some());
        assert!(h.query_all_by_label_contains("Resets 22:19").count() >= 2);
    }
}

#[test]
fn claude_with_5h_limit_shows_5h_tab_view_and_day_span() {
    for palette in [&SPRING_NIGHT, &LIGHT] {
        let mut h = harness(claude_read(true), palette, "5h");
        assert!(h.query_by_label("5h").is_some());
        assert!(h.query_by_label("5h used").is_some());
        assert!(h.query_by_label("5h pace").is_some());
        assert!(h
            .query_by_label_contains("20 % of 5h window used")
            .is_some());
        assert!(h.query_by_label_contains("44 % under 5h pace").is_some());
        assert!(h.query_all_by_label_contains("Resets 22:19").count() >= 2);

        h.get_by_label("Day").click();
        h.run_ok();
        assert!(h.query_by_label("Active 5h").is_some());
        assert!(h
            .query_by_label_contains("Active 5h window (17:19")
            .is_some());
    }
}

#[test]
fn source_without_5h_limit_hides_5h_tab_and_falls_back_to_week() {
    for read in [claude_read(false), agy_gemini_read(false)] {
        let mut h = harness(read, &SPRING_NIGHT, "5h");
        assert!(h.query_by_label("Week").is_some());
        assert!(h.query_by_label("Day").is_some());
        assert!(h.query_by_label("5h").is_none());
        assert!(h.query_by_label("Week used").is_some());

        h.get_by_label("Day").click();
        h.run_ok();
        assert!(h.query_by_label("Active 5h").is_none());
        assert!(h.query_by_label_contains("Active 5h window").is_none());
    }
}

#[test]
fn day_clip_clips_window_straddling_day_boundary() {
    let tz = TimeZone::get("UTC").unwrap();
    let reset_5h: Timestamp = "2026-12-10T10:00:00Z".parse().unwrap();
    let line = Line {
        window: Some(30.0),
        window_resets: "10:00".into(),
        window_reset_at: Some(reset_5h.as_millisecond()),
        ..Line::default()
    };
    let u = Usage {
        line: Ok(line),
        ..Usage::default()
    };
    let fh = prw_dev::fivehour::FiveHour::of(&u, &tz).expect("5h");
    let yesterday_start: Timestamp = "2026-12-09T07:00:00Z".parse().unwrap();
    let today_start: Timestamp = "2026-12-10T07:00:00Z".parse().unwrap();
    let earlier_start: Timestamp = "2026-12-08T07:00:00Z".parse().unwrap();

    let clip_y = fh
        .day_clip(yesterday_start.as_millisecond(), 0.0, 24.0)
        .expect("overlaps yesterday");
    assert!(clip_y.left_in && !clip_y.right_in);
    assert!((clip_y.x0 - 22.0).abs() < 1e-6);
    assert!((clip_y.x1 - 24.0).abs() < 1e-6);

    let clip_t = fh
        .day_clip(today_start.as_millisecond(), 24.0, 48.0)
        .expect("overlaps today");
    assert!(!clip_t.left_in && clip_t.right_in);
    assert!((clip_t.x0 - 24.0).abs() < 1e-6);
    assert!((clip_t.x1 - 27.0).abs() < 1e-6);

    assert!(fh
        .day_clip(earlier_start.as_millisecond(), 0.0, 24.0)
        .is_none());
}

#[test]
fn board_restores_5h_chart_selection() {
    #[derive(Default)]
    struct Mem(std::collections::HashMap<String, String>);
    impl eframe::Storage for Mem {
        fn get_string(&self, key: &str) -> Option<String> {
            self.0.get(key).cloned()
        }
        fn set_string(&mut self, key: &str, value: String) {
            self.0.insert(key.into(), value);
        }
        fn remove_string(&mut self, key: &str) {
            self.0.remove(key);
        }
        fn flush(&mut self) {}
    }
    let mut store = Mem::default();
    eframe::Storage::set_string(&mut store, "chart", "5h".into());
    let mut b = Board::new(json!({}));
    b.restore(&store);
    assert_eq!(b.picks.get("chart").map(String::as_str), Some("5h"));
}

#[test]
fn cap_5h_and_ladder_math_step_every_5h_and_clamp_at_100() {
    let tz = TimeZone::get("UTC").unwrap();
    let base_usage = |with_5h: bool, week_unit: Option<f64>, window_unit: Option<f64>| {
        let mut u: Usage = serde_json::from_value(claude_read(with_5h)["usage"].clone()).unwrap();
        u.week_unit = week_unit;
        u.window_unit = window_unit;
        u
    };

    assert_eq!(
        prw_dev::fivehour::FiveHour::cap_5h(&base_usage(true, None, Some(20.0))),
        None
    );
    assert_eq!(
        prw_dev::fivehour::FiveHour::cap_5h(&base_usage(true, Some(100.0), None)),
        None
    );
    assert_eq!(
        prw_dev::fivehour::FiveHour::cap_5h(&base_usage(true, Some(0.0), Some(20.0))),
        None
    );
    assert_eq!(
        prw_dev::fivehour::FiveHour::cap_5h(&base_usage(true, Some(100.0), Some(0.0))),
        None
    );
    assert_eq!(
        prw_dev::fivehour::FiveHour::cap_5h(&base_usage(false, Some(100.0), Some(20.0))),
        None
    );

    let u = base_usage(true, Some(100.0), Some(20.0));
    let cap = prw_dev::fivehour::FiveHour::cap_5h(&u).expect("cap_5h");
    assert!((cap - 20.0).abs() < 1e-9);

    let fh = prw_dev::fivehour::FiveHour::of(&u, &tz).expect("5h");
    let lim = fh.week_limit(&u, &tz).expect("week_limit");
    let day_start: Timestamp = "2026-12-10T07:00:00Z".parse().unwrap();
    let ladder = fh
        .day_ladder(&u, &tz, day_start.as_millisecond(), 71.4, 85.7, 42.0)
        .expect("day_ladder");
    assert_eq!(ladder.label, lim.label);
    let y0_week = lim.y;
    assert!((ladder.points[0][1] - (y0_week - 42.0)).abs() < 1e-6);
    assert_eq!(ladder.points[0][1], ladder.points[1][1]);
    assert!(
        ladder.points.len() >= 6,
        "multiple 5h rungs: {:?}",
        ladder.points
    );
    assert!(
        (ladder.points[2][1] - ((y0_week + 20.0).min(100.0) - 42.0)).abs() < 1e-6,
        "second rung steps by +cap: {:?}",
        ladder.points
    );
    let last_y = ladder.points.last().unwrap()[1];
    assert!(
        last_y <= 100.0 - 42.0 + 1e-6,
        "ladder clamps at 100 % weekly: {last_y}"
    );
    assert!(
        (last_y - (100.0 - 42.0)).abs() < 1e-6,
        "final rung clamps at 100 %: {:?}",
        ladder.points
    );
}

#[test]
fn week_and_day_render_5h_limit_in_dark_and_light_and_hide_without_units() {
    let tz = TimeZone::get("UTC").unwrap();
    let with_units = |base: serde_json::Value| {
        let mut r = base;
        r["usage"]["week_unit"] = json!(100.0);
        r["usage"]["window_unit"] = json!(18.0);
        Chart::fill_in(&mut r, &tz);
        r
    };

    for palette in [&SPRING_NIGHT, &LIGHT] {
        let mut h = harness(with_units(claude_read(true)), palette, "Week");
        assert!(h.query_by_label("5h limit").is_some());
        assert!(h.query_by_label_contains("5h limit · ").is_some());

        h.get_by_label("Day").click();
        h.run_ok();
        assert!(h.query_by_label("5h limit").is_some());
        assert!(h.query_by_label_contains("5h limit · ").is_some());
        assert!(h.query_by_label("Active 5h · 20 %").is_some());
    }

    let mut no_units = harness(claude_read(true), &SPRING_NIGHT, "Week");
    assert!(no_units.query_by_label("5h limit").is_none());
    assert!(no_units.query_by_label_contains("5h limit · ").is_none());

    no_units.get_by_label("Day").click();
    no_units.run_ok();
    assert!(no_units.query_by_label("5h limit").is_none());
    assert!(no_units.query_by_label_contains("5h limit · ").is_none());
}
