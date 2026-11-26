use super::*;
use crate::cmds::usage::figures::Figures as Line;
use crate::reader::gateheld::GatePause;
use crate::reader::series::WeekSeries;
use crate::theme::{regular, BODY, RED, TEXT2, VIOLET};
use eframe::egui::vec2;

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
            (58.8, Tone::Bad),
            (55.1, Tone::Bad),
            (55.0, Tone::Warn), // at the points: not above them
            (53.0, Tone::Warn),
            (50.0, Tone::Plain), // level
            (40.0, Tone::Plain), // behind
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
        Tone::Plain,
        "no line: no claim"
    );
}

/// The figures alone in a box `width` wide: where each name and its value stand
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
    let mut h = egui_kittest::Harness::builder()
        .with_size(vec2(width, 400.0))
        .with_pixels_per_point(2.0)
        .with_context_setup(crate::fonts::Fonts::install)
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

/// The maintainer, 2026-11-09: a Max plan's three figures at 550 pt stood in a column with room for a row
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

/// The maintainer, 2026-11-13: "no need to spread out stuff": at a wide width the cells stay packed to the left,
/// each name above its value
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
        credit: Ok(Some(crate::reader::credit::Credit {
            week,
            spent: 137.24,
        })),
        ..Usage::default()
    }
}

#[test]
fn the_credit_counts_this_weeks_sessions_only() {
    let c =
        crate::reader::credit::Credit::of(&credit_json("2026-11-22T10:00:00.000Z"), week_from())
            .unwrap();
    let u = Usage {
        credit: Ok(Some(c)),
        ..Usage::default()
    };
    let rows = UsageCard::source_rows(&u, true);
    assert_eq!(rows[0].words, "$0.30 this week · $137.24 since on");
}

#[test]
fn a_credit_file_with_a_bad_session_says_why() {
    let why = crate::reader::credit::Credit::of(&credit_json("x"), week_from()).unwrap_err();
    assert!(why.to_string().contains("state/api-credit.json"), "{why}");
    let rows = UsageCard::source_rows(
        &Usage {
            credit: Err(why.to_string()),
            ..Usage::default()
        },
        false,
    );
    assert_eq!((rows[0].name.as_str(), rows[0].colour), ("API credit", RED));
}

#[test]
fn the_credit_row_shows_while_on_or_spent_this_week() {
    assert!(UsageCard::source_rows(&with_credit(0.0), false).is_empty());
    assert_eq!(UsageCard::source_rows(&with_credit(0.3), false).len(), 1);
    assert_eq!(UsageCard::source_rows(&with_credit(0.0), true).len(), 1);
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
            false,
        )
    };
    let rows = of(Some(12.4), Some(50.0));
    assert_eq!(
        (rows[0].words.as_str(), rows[0].colour),
        ("$12.40 of $50 this month · 25 %", VIOLET)
    );
    assert_eq!(of(Some(12.4), None)[0].words, "$12.40 this month");
    assert!(of(None, None).is_empty());
    assert_eq!(of(Some(12.4), Some(0.0))[0].words, "$12.40 this month"); // a cap of 0 is no cap
}

#[test]
fn a_credit_file_that_cannot_be_read_is_red_not_missing() {
    let dir = std::env::temp_dir().join(format!("prw-credit-{}", std::process::id()));
    std::fs::create_dir_all(dir.join("api-credit.json")).unwrap(); // exists, but is no file
    let got = crate::reader::credit::read(&mut crate::reader::Kept::default(), &dir, 0);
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
            UsageCard::source_rows(&u, true)
        } else {
            vec![]
        };
        if rows {
            shown.extend(UsageCard::agy_rows(true));
        }
        let mut h = egui_kittest::Harness::builder()
            .with_size(vec2(600.0, 160.0))
            .with_pixels_per_point(2.0)
            .with_context_setup(crate::fonts::Fonts::install)
            .build_ui(move |ui| UsageCard::sources(ui, &shown));
        h.run_ok();
        assert_eq!(h.query_by_label("Extra usage").is_some(), rows);
        assert_eq!(h.query_by_label("API credit").is_some(), rows);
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
fn the_antigravity_row_shows_the_switch_only() {
    let rows = UsageCard::agy_rows(true);
    let said: Vec<_> = rows
        .iter()
        .map(|r| (r.name.as_str(), r.words.as_str(), r.colour))
        .collect();
    assert_eq!(said, [("Antigravity", "on", TEXT2)]);
    assert!(UsageCard::agy_rows(false).is_empty());
}
