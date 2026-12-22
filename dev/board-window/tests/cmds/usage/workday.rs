use jiff::tz::TimeZone;
use num_traits::ToPrimitive;
use prw_dev::clock::Clock;
use prw_dev::cmds::usage::workday::Reserve;
use prw_dev::cmds::usage::{DAY, HOUR, WEEK};
use prw_dev::whole::Whole;

const RESET: i64 = 20_000 * WEEK;

fn at(days_left: f64) -> i64 {
    RESET - Whole::of(days_left * DAY.to_f64().unwrap_or_default())
}

fn kept(own: f64, days_left: f64) -> f64 {
    Reserve::of(own, at(days_left), RESET, 8.0, 18.0, &TimeZone::UTC).kept
}

#[test]
fn the_reserve_is_own_rate_times_days_left() {
    let r = Reserve::of(23.0, at(4.7), RESET, 8.0, 18.0, &TimeZone::UTC);
    assert!((r.per_day - 10.0).abs() < 1e-9, "{}", r.per_day);
    assert!((r.days_left - 4.7).abs() < 1e-9, "{}", r.days_left);
    assert!((r.kept - 47.0).abs() < 1e-9, "{}", r.kept);
    assert!((100.0 - r.kept - 53.0).abs() < 1e-9);
    assert!(r.measured);
    assert_eq!(
        r.words(),
        "own sessions 10 % a day, 4.7 days left, 47 % kept"
    );
}

#[test]
fn a_quiet_day_raises_the_limit_and_a_busy_day_lowers_it() {
    let before = kept(23.0, 4.7);
    let quiet = kept(23.0, 3.7);
    let busy = kept(23.0 + 30.0, 3.7);
    assert!(100.0 - quiet > 100.0 - before, "{quiet} {before}");
    assert!(100.0 - busy < 100.0 - before, "{busy} {before}");
}

#[test]
fn the_first_day_counts_as_a_whole_day_and_the_reserve_stays_in_0_to_100() {
    let early = Reserve::of(5.0, RESET - WEEK + HOUR, RESET, 8.0, 18.0, &TimeZone::UTC);
    assert!((early.per_day - 5.0).abs() < 1e-9, "{}", early.per_day);
    assert_eq!(kept(400.0, 6.0), 100.0);
}

#[test]
fn no_own_use_keeps_the_monday_step() {
    let now = at(4.7);
    for own in [0.0, -3.0] {
        let r = Reserve::of(own, now, RESET, 8.0, 18.0, &TimeZone::UTC);
        let step = Clock::kept_left(now, RESET, 18.0, 8.0, None, 100.0, &TimeZone::UTC);
        assert_eq!((Some(r.kept), r.measured), (step, false), "{own}");
        assert_eq!(r.words(), "no own use yet this week, 8 % a work day kept");
    }
}

#[test]
fn a_pool_keeps_keep_day_for_each_workday_left() {
    let r = Reserve::pool(at(2.0), RESET, 8.0, 18.0, &TimeZone::UTC);
    assert_eq!((r.kept, r.measured), (16.0, false));
    assert_eq!(r.words(), "2 work days left, 16 % kept");
    let step = Clock::kept_left(at(4.7), RESET, 18.0, 8.0, None, 100.0, &TimeZone::UTC);
    assert_eq!(
        Some(Reserve::pool(at(4.7), RESET, 8.0, 18.0, &TimeZone::UTC).kept),
        step
    );
}
