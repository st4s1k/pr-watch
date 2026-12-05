use super::*;

#[test]
fn a_path_is_cut_to_a_window_with_the_points_where_it_crosses_it() {
    let at = |x, y| Point { x, y };
    let path = [at(0.0, 0.0), at(10.0, 10.0), at(20.0, 10.0)];
    assert_eq!(
        cut(&path, 5.0, 15.0),
        [at(5.0, 5.0), at(10.0, 10.0), at(15.0, 10.0)]
    );
    assert_eq!(cut(&path, 30.0, 40.0), []);
    assert_eq!(cut(&path[..1], 0.0, 100.0), [], "one point is no path");
}

#[test]
fn the_y_row_is_whole_steps_of_at_most_four() {
    assert_eq!(y_ticks(0.0, 20.0), (0, 20, 5));
    assert_eq!(y_ticks(0.66, 14.29), (0, 15, 5));
    assert_eq!(y_ticks(0.0, 3.5), (0, 4, 1));
    assert_eq!(y_ticks(0.0, 100.0), (0, 100, 50));
    assert_eq!(y_ticks(6.0, 14.0), (6, 14, 2));
}

fn facts<'a>(limits: &'a Limits, points: &'a [(i64, f64)]) -> Facts<'a> {
    Facts {
        limits,
        week_reset: 7 * 86_400,
        points,
        now: 3 * 86_400,
        used: 2.0,
        one: 0.5,
        minutes: None,
        running: 0.0,
        held: false,
    }
}

#[test]
fn there_is_no_chart_without_a_budget_two_points_or_a_week_ahead() {
    let on = Limits {
        week: Some(20.0),
        ..Limits::default()
    };
    let points = [(86_400 * 2, 1.0), (86_400 * 2 + 900, 1.5)];
    assert!(facts(&on, &points).chart().is_some());
    assert!(
        facts(&Limits::default(), &points).chart().is_none(),
        "no budget"
    );
    assert!(facts(&on, &points[..1]).chart().is_none(), "one point");
    let past = Facts {
        now: 8 * 86_400,
        ..facts(&on, &points)
    };
    assert!(past.chart().is_none(), "the week has reset");
}
