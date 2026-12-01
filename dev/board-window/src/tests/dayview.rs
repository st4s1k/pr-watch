use super::*;
use serde_json::json;
use std::cell::{Cell, RefCell};
use std::rc::Rc;

fn thu_12_nov() -> Value {
    json!({
        "who": { "total": { "builds": 42.9 } },
        "builds": {
            "line": [[[0.0, 0.0], [3.03, 8.0], [3.03, -12.0], [11.03, -2.0], [11.03, -15.0], [24.0, -10.8]]],
            "used": [[0.0, 0.0], [3.03, 11.0], [3.03, -24.0], [24.0, -13.4]],
        },
    })
}

#[test]
fn a_reset_day_compares_the_builds_climbs_with_their_lines_climbs() {
    let (spent, own) = DayView::builds_against_line(&thu_12_nov()).unwrap();
    assert!((spent - 42.9).abs() < 1e-9, "{spent}");
    assert!((own - 22.2).abs() < 1e-9, "{own}");
}

#[test]
fn the_day_chart_grows_with_the_day() {
    let day = |high: f64| serde_json::json!({"from": 0.0, "to": 24.0, "high": high, "start": 1, "base": 0.0});
    let d = Rc::new(RefCell::new(day(1.9)));
    let top = Rc::new(Cell::new(0.0));
    let (seen, shown) = (Rc::clone(&d), Rc::clone(&top));
    let mut h = egui_kittest::Harness::builder()
        .with_size(egui::vec2(600.0, 400.0))
        .with_context_setup(crate::fonts::Fonts::install)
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
