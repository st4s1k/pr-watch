use super::*;

#[test]
fn a_line_is_cut_to_the_day_s_height() {
    // the calendar from under 0 (the week ahead of it at the day's start) up past the top
    let cut = DayScale::runs(&[[0.0, -2.0], [2.0, 2.0], [4.0, 6.0]], 0.0, 4.0);
    assert_eq!(cut, vec![vec![[1.0, 0.0], [2.0, 2.0], [3.0, 4.0]]]);
    assert!(DayScale::runs(&[[0.0, -2.0], [1.0, -1.0]], 0.0, 4.0).is_empty());
}

#[test]
fn the_height_steps_in_round_numbers() {
    assert_eq!(DayScale::step(95.0), 20.0);
    assert_eq!(DayScale::step(80.0), 10.0);
    assert_eq!(DayScale::step(54.0), 10.0);
    assert_eq!(DayScale::step(18.1), 5.0);
    assert_eq!(DayScale::step(13.9), 2.0);
    assert_eq!(DayScale::step(4.0), 1.0);
    assert_eq!(DayScale::step(1.0), 0.5);
}

fn marks(base: f64, high: f64) -> Vec<String> {
    DayScale::y_marks(base, 0.0, high)
        .into_iter()
        .map(|(_, l)| l)
        .collect()
}

#[test]
fn a_day_ending_at_the_week_s_end_reads_its_real_week_percent() {
    // the bottom is the week at the day's start, 98 is too near it, 99 stays, the red line is 100
    assert_eq!(marks(97.58, 2.42), ["97.6 %", "99 %", "100 %"]);
    assert!(DayScale::hundred(97.58, 2.42).is_some());
}

#[test]
fn a_whole_number_keeps_all_its_digits() {
    assert_eq!(DayScale::plain(30.0, 0), "30");
    assert_eq!(DayScale::plain(100.0, 0), "100");
    assert_eq!(DayScale::plain(97.60, 2), "97.6");
    assert_eq!(DayScale::plain(99.0, 1), "99");
}

#[test]
fn a_day_from_22_to_45_reads_30_and_40() {
    let m = marks(22.0, 23.0);
    assert!(
        m.contains(&"30 %".to_string()) && m.contains(&"40 %".to_string()),
        "{m:?}"
    );
}

#[test]
fn a_day_with_a_fall_has_a_whole_ten_floor() {
    // Thu 12 Nov: starts at 30.01 %, falls to 2 %, ends at 20 %
    let f = DayScale::floor(30.01, 2.0 - 30.01);
    assert!((30.01 + f).abs() < 1e-9, "the floor is 0 %: {f}");
    let m = DayScale::y_marks(30.01, f, 20.0 - f);
    assert_eq!(m[0].1, "0 %");
    assert!(!m.iter().any(|(_, l)| l == "30.01 %"));
    assert!((m[0].0 - f).abs() < 1e-9);
    // a day with no fall keeps its floor at its start level
    assert_eq!(DayScale::floor(30.0, 0.0), 0.0);
    assert_eq!(DayScale::floor(30.0, 5.0), 0.0);
    // a lowest of 25 % rounds down to 20 %
    assert!((30.0 + DayScale::floor(30.0, -5.0) - 20.0).abs() < 1e-9);
}

#[test]
fn a_day_far_from_100_has_no_100_line() {
    assert_eq!(
        marks(30.0, 5.0),
        ["30 %", "31 %", "32 %", "33 %", "34 %", "35 %"]
    );
    assert_eq!(DayScale::hundred(30.0, 5.0), None);
}

#[test]
fn a_mark_too_near_the_bottom_is_dropped_and_the_bottom_keeps_its_decimals() {
    assert_eq!(marks(97.95, 2.05), ["97.95 %", "99 %", "100 %"]);
}

#[test]
fn a_day_from_zero_reads_0_1_2() {
    assert_eq!(marks(0.0, 2.42), ["0 %", "1 %", "2 %"]);
}

#[test]
fn the_marks_sit_at_their_heights() {
    let m = DayScale::y_marks(97.58, 0.0, 2.42);
    assert!((m[0].0).abs() < 1e-9 && (m[1].0 - 1.42).abs() < 1e-9 && (m[2].0 - 2.42).abs() < 1e-9);
}

#[test]
fn a_day_past_100_has_no_week_percent_marks_above_it() {
    // above the line the height is extra usage, not week %: no "105 %"
    let m = marks(97.58, 22.42);
    assert!(m.iter().any(|l| l == "100 %"), "{m:?}");
    assert!(!m.iter().any(|l| l == "105 %" || l == "120 %"), "{m:?}");
}
