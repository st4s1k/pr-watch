use std::time::Duration;

use crate::awakeclock::AwakeClock;
use crate::clock::DAY;

use super::{awake, covered, reset, since, tick_at, use_file};

const HOUR: i64 = 3600;

fn drop_memory() {
    let Ok(mut spans) = super::SPANS.lock() else {
        return;
    };
    spans.last = None;
    spans.paused_from = None;
    spans.done.clear();
    spans.loaded = false;
}

#[test]
fn a_span_counts_only_where_the_pass_ran() {
    let spans = [(0, 50), (90, 200)];
    assert_eq!(covered(spans.into_iter(), 40, 100), 10 + 10);
    assert_eq!(covered(spans.into_iter(), 60, 80), 0);
}

#[test]
fn a_sleep_inside_a_pause_counts_once() {
    let spans = [(100, 400), (200, 300), (350, 500)];
    assert_eq!(covered(spans.into_iter(), 0, 1000), 400);
}

#[test]
fn tick_at_records_eight_hours_of_sleep_and_ignores_awake_or_small_gaps() {
    reset();
    let t0 = 1_700_000_000;
    tick_at(t0, Duration::from_secs(10));
    tick_at(t0 + 8 * HOUR, Duration::from_secs(10));
    assert_eq!(since(t0, t0 + 8 * HOUR), 8 * HOUR);
    assert_eq!(awake(t0, t0 + 8 * HOUR), 0);

    reset();
    tick_at(t0, Duration::from_secs(10));
    tick_at(
        t0 + 8 * HOUR,
        Duration::from_secs(10 + (8 * HOUR).cast_unsigned()),
    );
    assert_eq!(since(t0, t0 + 8 * HOUR), 0);

    reset();
    tick_at(t0, Duration::from_secs(10));
    tick_at(t0 + 25, Duration::from_secs(10));
    assert_eq!(since(t0, t0 + 25), 0);
    reset();
}

#[test]
fn sleep_spans_survive_a_restart_and_forget_after_a_day() {
    reset();
    let file = std::env::temp_dir().join(format!("prw-sleep-spans-{}.json", std::process::id()));
    let _ = std::fs::remove_file(&file);
    use_file(file.clone());

    let t0 = 1_700_000_000;
    tick_at(t0, Duration::from_secs(0));
    tick_at(t0 + 8 * HOUR, Duration::from_secs(0));
    assert_eq!(since(t0, t0 + 8 * HOUR), 8 * HOUR);

    drop_memory();
    assert_eq!(since(t0, t0 + 8 * HOUR), 8 * HOUR);
    assert_eq!(awake(t0, t0 + 8 * HOUR), 0);

    drop_memory();
    let after_a_day = t0 + 8 * HOUR + DAY + 1;
    assert_eq!(since(t0, after_a_day), 0);

    reset();
    let _ = std::fs::remove_file(&file);
}

#[test]
fn windows_100ns_ticks_convert_to_duration() {
    assert_eq!(AwakeClock::from_100ns(0), Duration::ZERO);
    assert_eq!(AwakeClock::from_100ns(10_000_000), Duration::from_secs(1));
    assert_eq!(
        AwakeClock::from_100ns(12_345_678),
        Duration::new(1, 234_567_800)
    );
    assert_eq!(
        AwakeClock::from_100ns(8 * 3600 * 10_000_000),
        Duration::from_hours(8)
    );
}
