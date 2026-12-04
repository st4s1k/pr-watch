use super::*;

const FROM: i64 = 1_800_000_000;
const WEEK: i64 = 7 * 24 * 3600;

fn points() -> Vec<[f64; 2]> {
    (0..=100)
        .map(|i| [f64::from(i), f64::from(i) * 0.4])
        .collect()
}

#[test]
fn the_anchor_is_the_same_all_day_and_new_at_the_next_day_start() {
    let tz = TimeZone::UTC;
    let to = FROM + WEEK;
    let early = anchor((FROM, to, FROM + 3 * 24 * 3600 + 3600), &tz, &points()).unwrap();
    let late = anchor((FROM, to, FROM + 3 * 24 * 3600 + 20 * 3600), &tz, &points()).unwrap();
    assert_eq!(early, late);
    let next = anchor((FROM, to, FROM + 4 * 24 * 3600 + 3600), &tz, &points()).unwrap();
    assert!(
        next[0] > early[0] && next[1] > early[1],
        "{early:?} {next:?}"
    );
    assert!((next[1] - next[0] * 0.4).abs() < 0.5);
}
