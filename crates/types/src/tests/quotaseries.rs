use super::*;

#[test]
fn whole_percent_stairs_smooth_linearly_across_each_step() {
    let raw = [
        (0, 1.0, 0.5),
        (900, 1.0, 0.5),
        (1800, 1.0, 0.5),
        (2700, 2.0, 1.0),
        (3600, 2.0, 1.0),
        (4500, 3.0, 1.5),
    ];
    let smoothed = QuotaSeries::smooth_split(&raw, QuotaSeries::GRID_STEP);
    assert_eq!(smoothed.len(), 6);
    let expected = [
        (0, 1.0, 0.5),
        (900, 4.0 / 3.0, 2.0 / 3.0),
        (1800, 5.0 / 3.0, 5.0 / 6.0),
        (2700, 2.0, 1.0),
        (3600, 2.5, 1.25),
        (4500, 3.0, 1.5),
    ];
    for (got, want) in smoothed.iter().zip(expected) {
        assert_eq!(got.0, want.0);
        assert!((got.1 - want.1).abs() < 1e-6, "total: {got:?} vs {want:?}");
        assert!(
            (got.2 - want.2).abs() < 1e-6,
            "prwatch: {got:?} vs {want:?}"
        );
    }
}

#[test]
fn trailing_flat_readings_stay_flat_without_inventing_usage() {
    let raw = [
        (0, 1.0, 0.2),
        (900, 2.0, 0.4),
        (1800, 3.0, 0.6),
        (2700, 3.0, 0.6),
        (3600, 3.0, 0.6),
    ];
    let smoothed = QuotaSeries::smooth_split(&raw, QuotaSeries::GRID_STEP);
    assert_eq!(smoothed.len(), 5);
    for &(at, total, prw) in &smoothed[2..] {
        assert_eq!(total, 3.0, "at={at}");
        assert!((prw - 0.6).abs() < 1e-6, "at={at}");
    }
}

#[test]
fn refill_drops_preserve_vertical_cliff_and_jitter_smooths_monotonically() {
    let full = QuotaSeries::smooth_split(
        &[(0, 60.0, 20.0), (900, 67.0, 22.0), (1800, 0.0, 0.0)],
        QuotaSeries::GRID_STEP,
    );
    assert_eq!(
        full,
        vec![
            (0, 60.0, 20.0),
            (900, 67.0, 22.0),
            (1800, 67.0, 22.0),
            (1800, 0.0, 0.0),
        ]
    );

    let partial = QuotaSeries::smooth_split(
        &[(0, 60.0, 20.0), (900, 15.0, 20.0)],
        QuotaSeries::GRID_STEP,
    );
    assert_eq!(
        partial,
        vec![(0, 60.0, 20.0), (900, 60.0, 20.0), (900, 15.0, 5.0)]
    );

    let jitter = QuotaSeries::smooth_split(
        &[(0, 23.0, 8.0), (900, 22.5, 8.0), (1800, 24.0, 9.0)],
        QuotaSeries::GRID_STEP,
    );
    assert_eq!(
        jitter,
        vec![(0, 23.0, 8.0), (900, 23.5, 8.5), (1800, 24.0, 9.0)]
    );
}

#[test]
fn steps_anchor_at_start_only_when_requested() {
    let quota = [(1800, 2.0), (3600, 4.0)];
    let with_anchor = QuotaSeries::steps(&quota, Some(0));
    assert_eq!(
        with_anchor,
        vec![
            QuotaStep::Span(QuotaSpan {
                from: 0,
                to: 1800,
                from_u: 0.0,
                to_u: 2.0,
            }),
            QuotaStep::Span(QuotaSpan {
                from: 1800,
                to: 3600,
                from_u: 2.0,
                to_u: 4.0,
            }),
        ]
    );

    let without_anchor = QuotaSeries::steps(&quota, None);
    assert_eq!(
        without_anchor,
        vec![QuotaStep::Span(QuotaSpan {
            from: 1800,
            to: 3600,
            from_u: 2.0,
            to_u: 4.0,
        })]
    );
}
