use super::*;
use std::cell::{Cell, RefCell};
use std::rc::Rc;

#[test]
fn the_day_chart_grows_with_the_day() {
    let day = |high: f64| serde_json::json!({"from": 0.0, "to": 24.0, "high": high, "start": 1, "base": 0.0});
    let d = Rc::new(RefCell::new(day(1.9)));
    let top = Rc::new(Cell::new(0.0));
    let (seen, shown) = (Rc::clone(&d), Rc::clone(&top));
    let mut h =
        prw_ui::kit_harness::builder(&prw_ui::theme::SPRING_NIGHT, crate::fonts::Fonts::install)
            .with_size(egui::vec2(600.0, 400.0))
            .build_ui(move |ui| {
                DayView::chart(ui, &Usage::default(), &seen.borrow());
                let id = egui::Id::unique(("day chart", 1i64));
                if let Some(m) = egui_plot::PlotMemory::load(ui.ctx(), id) {
                    shown.set(m.bounds().max()[1]);
                }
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
        series: Ok(Some(crate::reader::series::WeekSeries {
            start: "2026-10-25T22:00:00+00:00".into(),
            points: vec![[0.0, 0.0], [10.0, 12.0]],
            builds: vec![[0.0, 0.0], [10.0, 4.0]],
            prwatch: vec![[0.0, 0.0], [10.0, 2.0]],
            ..Default::default()
        })),
        ..Usage::default()
    };
    let chart = crate::chart::Chart::of(&json!({}), &u, &tokyo);
    let u = Usage { chart, ..u };
    let mut b = Board::new(json!({ "usage": u }));
    b.picks.insert("chart".into(), "Day".into());
    let day = b.read["usage"]["chart"]["days"][0].clone();
    assert_eq!(
        crate::weekchart::WeekChart::day_name(&u, &day),
        "Mon 26 Oct"
    );

    let mut h =
        prw_ui::kit_harness::builder(&prw_ui::theme::SPRING_NIGHT, crate::fonts::Fonts::install)
            .with_size(egui::vec2(900.0, 600.0))
            .build_ui(move |ui| {
                let usage = crate::read::usage(&b.read);
                DayView::day(ui, &mut b, &usage);
            });
    h.run_ok();
    assert!(
        h.query_by_label("Mon 26 Oct, 07:00 to 07:00").is_some(),
        "DayView did not use chart timezone"
    );
}
