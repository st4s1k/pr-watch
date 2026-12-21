use super::*;
use prw_types::clock;

#[test]
fn the_five_hour_window_marks_each_hour_by_its_clock_time() {
    std::env::set_var("PRW_ZONE_OFFSET_MINUTES", "0");
    let reset = clock::parse("2026-11-02T09:05:00Z").unwrap();
    let series = FiveHourBuilder::build_typed(Some(40.0), Some(reset), &[], reset - HOUR).unwrap();
    assert_eq!(
        series.ticks,
        ["04:05", "05:05", "06:05", "07:05", "08:05", "09:05"]
    );
    assert_eq!(series.start_hm, "04:05");
    assert_eq!(series.reset_hm, "09:05");
    assert!(
        series.summary.ends_with(" · Resets 09:05"),
        "{}",
        series.summary
    );
    std::env::remove_var("PRW_ZONE_OFFSET_MINUTES");
}
