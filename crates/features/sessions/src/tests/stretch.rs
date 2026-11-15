use super::*;

const M: i64 = 60;

#[test]
fn a_wait_of_more_than_a_quarter_hour_is_cut() {
    // 10:00, 10:05, 10:30, 10:40: 5 + 10 minutes; the 25 minute gap is a wait
    let times = [0, 5 * M, 30 * M, 40 * M];
    let got = Stretch::of(&times, 0).unwrap();
    assert_eq!((got.seconds, got.first, got.last), (15 * M, 0, 40 * M));
}

#[test]
fn a_gap_of_exactly_a_quarter_hour_counts() {
    assert_eq!(Stretch::of(&[0, 15 * M], 0).unwrap().seconds, 15 * M);
    assert_eq!(Stretch::of(&[0, 15 * M + 1], 0).unwrap().seconds, 0);
}

#[test]
fn one_entry_is_no_time_and_none_after_the_mark_is_nothing() {
    assert_eq!(Stretch::of(&[100], 0).unwrap().seconds, 0);
    assert_eq!(Stretch::of(&[100], 101), None);
    assert_eq!(Stretch::of(&[], 0), None);
}

#[test]
fn a_rerun_counts_from_the_mark_and_the_entries_come_in_any_order() {
    let got = Stretch::of(&[40 * M, 0, 46 * M, 5 * M], 40 * M).unwrap();
    assert_eq!((got.seconds, got.first), (6 * M, 40 * M));
}
