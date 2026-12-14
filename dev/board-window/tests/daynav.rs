use crate::common;
use common::{board, card, picture, settle, WIDE};
use egui_kittest::kittest::Queryable;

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

#[test]
fn day_date_never_runs_under_back_to_the_week() {
    for (width, label) in [(517.0, "517"), (WIDE, "wide")] {
        let mut h = board(width);
        h.get_by_label("Day").click();
        settle(&mut h);
        let usage = card(&h, "USAGE").frame;
        let date = h
            .query_all_by_label_contains("07:00 to 07:00")
            .next()
            .expect("day date label")
            .rect();
        let back = h.get_by_label("Back to the week").rect();
        assert!(
            !date.intersects(back),
            "{label}: date {date:?} overlaps Back to the week {back:?}"
        );
        assert!(
            date.min.x >= usage.min.x - 1.0 && date.max.x <= usage.max.x + 1.0,
            "{label}: date {date:?} outside card {usage:?}"
        );
        assert!(
            back.min.x >= usage.min.x - 1.0 && back.max.x <= usage.max.x + 1.0,
            "{label}: Back to the week {back:?} outside card {usage:?}"
        );
        picture(&mut h, &format!("day-header-{label}"), Some(usage));
    }
}
