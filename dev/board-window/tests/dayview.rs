use eframe::egui;
use prw_dev::dayview::DayView;
use prw_dev::reader::usage::Usage;
use prw_dev::snapshot::Snapshot;
use prw_dev::Board;
use std::cell::{Cell, RefCell};
use std::rc::Rc;

#[test]
fn the_day_chart_grows_with_the_day() {
    let day = |high: f64| serde_json::json!({"from": 0.0, "to": 24.0, "high": high, "start": 1, "base": 0.0});
    let d = Rc::new(RefCell::new(day(1.9)));
    let top = Rc::new(Cell::new(0.0));
    let (seen, shown) = (Rc::clone(&d), Rc::clone(&top));
    let mut h =
        prw_ui::kit_harness::builder(&prw_ui::theme::SPRING_NIGHT, prw_dev::fonts::Fonts::install)
            .with_size(egui::vec2(600.0, 400.0))
            .build_ui(move |ui| {
                let out = DayView::draw_chart(
                    ui,
                    &Usage::default(),
                    &seen.borrow(),
                    None,
                    None,
                    None,
                    None,
                );
                shown.set(out.y_max);
            });
    h.run_ok();
    assert!(
        top.get() >= 1.9,
        "the first draw shows the day: top {}",
        top.get()
    );
    *d.borrow_mut() = day(3.5);
    h.run_ok();
    assert!(
        top.get() >= 3.5,
        "the day grew to 3.5 % and the top stayed at {}",
        top.get()
    );
}

#[test]
fn day_view_and_week_chart_follow_the_charts_timezone() {
    use egui_kittest::kittest::Queryable;
    use jiff::tz::TimeZone;
    use serde_json::json;

    let tokyo = TimeZone::get("Asia/Tokyo").expect("tokyo");
    let u = Usage {
        series: Ok(Some(prw_dev::reader::series::WeekSeries {
            start: "2026-10-25T22:00:00+00:00".into(),
            points: vec![[0.0, 0.0], [10.0, 12.0]],
            builds: vec![[0.0, 0.0], [10.0, 4.0]],
            prwatch: vec![[0.0, 0.0], [10.0, 2.0]],
            ..Default::default()
        })),
        ..Usage::default()
    };
    let chart = prw_dev::chart::Chart::of(&json!({}), &u, &tokyo);
    let u = Usage { chart, ..u };
    let mut b = Board::new(json!({ "usage": u }));
    b.picks.insert("chart".into(), "Day".into());
    let day = b.snap.usage.chart["days"][0].clone();
    assert_eq!(
        prw_dev::weekchart::WeekChart::day_name(&u, &day),
        "Mon 26 Oct"
    );

    let mut h =
        prw_ui::kit_harness::builder(&prw_ui::theme::SPRING_NIGHT, prw_dev::fonts::Fonts::install)
            .with_size(egui::vec2(900.0, 600.0))
            .build_ui(move |ui| {
                let usage = b.snap.usage.as_ref().clone();
                DayView::day(ui, &mut b, &usage);
            });
    h.run_ok();
    assert!(
        h.query_by_label("Mon 26 Oct, 07:00 to Tue 07:00").is_some(),
        "DayView did not use chart timezone"
    );
}

#[test]
fn mid_hour_reset_keeps_exact_bounds_heading_and_pace_without_clock() {
    use egui_kittest::kittest::Queryable;
    use jiff::tz::TimeZone;
    use serde_json::json;

    let tz = TimeZone::get("UTC").expect("utc");
    let u = Usage {
        series: Ok(Some(prw_dev::reader::series::WeekSeries {
            start: "2026-12-20T00:06:00+00:00".into(),
            points: vec![[0.0, 0.0], [0.5, 1.0]],
            builds: vec![[0.0, 0.0], [0.5, 0.4]],
            prwatch: vec![[0.0, 0.0], [0.5, 0.2]],
            ..Default::default()
        })),
        ..Usage::default()
    };
    let chart = prw_dev::chart::Chart::of(&json!({}), &u, &tz);
    let day0 = &chart["days"][0];
    let from = Snapshot::num(day0, "from");
    let to = Snapshot::num(day0, "to");
    assert!(
        from.abs() < 1e-9 && (to - 100.0 / 7.0).abs() < 1e-6,
        "day 0 bounds should be exact 24h from reset: {from}..{to}"
    );
    let u = Usage { chart, ..u };
    let mut b = Board::new(json!({ "usage": u }));
    b.picks.insert("chart".into(), "Day".into());
    let mut h =
        prw_ui::kit_harness::builder(&prw_ui::theme::SPRING_NIGHT, prw_dev::fonts::Fonts::install)
            .with_size(egui::vec2(900.0, 600.0))
            .build_ui(move |ui| {
                let usage = b.snap.usage.as_ref().clone();
                DayView::day(ui, &mut b, &usage);
            });
    h.run_ok();
    assert!(
        h.query_by_label("Sun 20 Dec, 00:06 to Mon 00:06").is_some(),
        "heading should show exact reset minute"
    );
    assert!(
        h.query_by_label("At this week's pace, the week lasts past this day.")
            .is_some(),
        "pace line should have no clock"
    );
}

#[test]
fn the_last_day_of_the_week_has_one_day_left() {
    use egui_kittest::kittest::Queryable;

    let week = 100.0 / 7.0;
    let day = serde_json::json!({
        "from": 6.0 * week, "to": 100.0, "start": 1, "base": 60.0, "allowed": [[0.0, 0.0], [100.0, 40.0]]
    });
    let mut h =
        prw_ui::kit_harness::builder(&prw_ui::theme::SPRING_NIGHT, prw_dev::fonts::Fonts::install)
            .with_size(egui::vec2(600.0, 200.0))
            .build_ui(move |ui| DayView::table(ui, &day));
    h.run_ok();
    h.get_by_label_contains("left over 1 day.");
}
