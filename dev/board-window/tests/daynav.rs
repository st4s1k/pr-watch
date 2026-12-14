use crate::common;
use common::{board, card, settle};
use egui_kittest::kittest::{NodeT, Queryable};

#[test]
fn day_nav_wraps_and_day_chart_fits_without_clipping() {
    let mut h = board(420.0);
    h.get_by_label("Day").click();
    settle(&mut h);
    let usage = card(&h, "USAGE").frame;
    let chart = prw_dev::drawn(&h.ctx)
        .into_iter()
        .find(|d| d.key == "DAY CHART")
        .expect("DAY CHART drawn")
        .frame;
    assert!(
        chart.max.x <= usage.max.x + 1.0,
        "DAY CHART clips right edge: chart {} > card {}",
        chart.max.x,
        usage.max.x
    );
    let date = h
        .query_all_by_label_contains("07:00 to 07:00")
        .next()
        .expect("day date label")
        .rect();
    assert!(
        date.max.x <= usage.max.x + 1.0,
        "day date clips right edge: date {} > card {}",
        date.max.x,
        usage.max.x
    );
}
