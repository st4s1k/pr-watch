use super::*;

#[test]
fn a_point_is_kept_when_the_last_is_a_quarter_hour_old() {
    let points = vec![(1000, 1.0), (1900, 2.0)];
    assert_eq!(Series(points.clone()).of_week(0, 2799), None, "14 min 59 s");
    assert_eq!(
        Series(points).of_week(0, 2800).map(|kept| kept.len()),
        Some(2)
    );
    assert_eq!(Series(vec![]).of_week(0, 5).map(|kept| kept.len()), Some(0));
}

#[test]
fn the_points_of_a_week_gone_are_dropped() {
    let points = vec![(100, 9.0), (999, 9.5), (1000, 0.1), (1500, 0.4)];
    let kept = Series(points).of_week(1000, 5000).unwrap();
    assert_eq!(*kept, [(1000, 0.1), (1500, 0.4)]);
}
