use std::path::PathBuf;
use std::time::{Duration, UNIX_EPOCH};

use crate::awakeclock::AwakeClock;
use crate::clock::{self, DAY};

use super::{awake, covered, is_paused, keep_in, paused, read_from, reset, since, tick_at};

const MINUTE: i64 = 60;
const HOUR: i64 = 3600;
const T0: i64 = 1_700_000_000;

struct SpansFile(PathBuf);

impl SpansFile {
    fn new(name: &str) -> Self {
        let file = std::env::temp_dir().join(format!(
            "prw-sleep-spans-{}-{name}.json",
            std::process::id()
        ));
        let _ = std::fs::remove_file(&file);
        Self(file)
    }

    fn app_starts(&self, now: i64) -> std::io::Result<()> {
        clock::fix(&clock::stamp(now));
        keep_in(self.0.clone())
    }

    fn command_starts(&self, now: i64) -> std::io::Result<()> {
        clock::fix(&clock::stamp(now));
        read_from(&self.0)
    }

    fn app_looks_until(&self, from: i64, to: i64) {
        self.app_starts(from).unwrap();
        let running = AwakeClock::now();
        for now in (from..=to).step_by(5) {
            tick_at(
                now,
                running + Duration::from_secs((now - from).cast_unsigned()),
            );
        }
    }
}

impl Drop for SpansFile {
    fn drop(&mut self) {
        reset();
        let _ = std::fs::remove_file(&self.0);
    }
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
fn a_pause_stands_from_its_start_to_its_end() {
    reset();
    assert!(!is_paused());
    paused(true, 1000);
    assert!(is_paused());
    paused(false, 1060);
    assert!(!is_paused());
    reset();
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
    let file = SpansFile::new("restart");
    let woke = T0 + 8 * HOUR;
    file.app_starts(T0).unwrap();
    tick_at(T0, Duration::ZERO);
    tick_at(woke, Duration::ZERO);
    assert_eq!(since(T0, woke), 8 * HOUR);

    file.app_starts(woke).unwrap();
    assert_eq!(since(T0, woke), 8 * HOUR);
    assert_eq!(awake(T0, woke), 0);

    let after_a_day = woke + DAY + 1;
    file.app_starts(after_a_day).unwrap();
    assert_eq!(since(T0, woke), 0);
}

#[test]
fn the_time_the_app_was_off_is_not_counted() {
    let file = SpansFile::new("off");
    let quit = T0 + 10 * MINUTE;
    let back = quit + 3 * HOUR;
    file.app_looks_until(T0, quit);
    file.app_starts(back).unwrap();
    assert_eq!(awake(T0, back), 10 * MINUTE);
}

#[test]
fn an_app_off_for_days_counts_none_of_them() {
    let file = SpansFile::new("days");
    let back = T0 + 3 * DAY;
    file.app_looks_until(T0, T0);
    file.app_starts(back).unwrap();
    assert_eq!(awake(T0, back), 0);
}

#[test]
fn a_restart_right_away_counts_as_running_on() {
    let file = SpansFile::new("quick");
    let quit = T0 + 10 * MINUTE;
    let back = quit + 20;
    file.app_looks_until(T0, quit);
    file.app_starts(back).unwrap();
    assert_eq!(since(T0, back), 0);
}

#[test]
fn a_clock_set_back_while_the_app_was_off_counts_nothing() {
    let file = SpansFile::new("back");
    file.app_looks_until(T0, T0 + HOUR);
    file.app_starts(T0 + MINUTE).unwrap();
    assert_eq!(since(T0, T0 + HOUR), 0);
}

#[test]
fn a_command_reads_the_time_the_app_was_off_and_leaves_the_file_to_the_app() {
    let file = SpansFile::new("command");
    let (asked, back) = (T0 + HOUR, T0 + 2 * HOUR);
    file.app_looks_until(T0, T0);
    let written = std::fs::read(&file.0).unwrap();

    file.command_starts(asked).unwrap();
    tick_at(asked, AwakeClock::now());
    tick_at(asked + HOUR, AwakeClock::now());
    assert_eq!(awake(T0, asked), 0);
    assert_eq!(std::fs::read(&file.0).unwrap(), written);

    file.app_starts(back).unwrap();
    assert_eq!(awake(T0, back), 0);
}

#[test]
fn a_file_of_an_older_version_keeps_its_spans() {
    let file = SpansFile::new("older");
    std::fs::write(&file.0, format!("[[{T0},{}]]", T0 + HOUR)).unwrap();
    file.app_starts(T0 + 2 * HOUR).unwrap();
    assert_eq!(since(T0, T0 + 2 * HOUR), HOUR);
}

#[test]
fn a_file_that_does_not_read_is_an_error_and_the_app_writes_a_good_one() {
    let file = SpansFile::new("broken");
    std::fs::write(&file.0, "{").unwrap();
    assert!(file.command_starts(T0).is_err());
    assert!(file.app_starts(T0).is_err());
    tick_at(T0, AwakeClock::now());
    file.app_starts(T0 + HOUR).unwrap();
    assert_eq!(awake(T0, T0 + HOUR), 0);
}

#[test]
fn a_file_that_does_not_read_still_tells_the_last_look_by_when_it_was_written() {
    let file = SpansFile::new("written");
    let back = T0 + 3 * HOUR;
    std::fs::write(&file.0, "{").unwrap();
    std::fs::File::options()
        .write(true)
        .open(&file.0)
        .unwrap()
        .set_modified(UNIX_EPOCH + Duration::from_secs(T0.cast_unsigned()))
        .unwrap();
    let waiting_since = T0 - 10 * MINUTE;

    assert!(file.command_starts(back).is_err());
    assert_eq!(awake(waiting_since, back), 10 * MINUTE);
    assert!(file.app_starts(back).is_err());
    assert_eq!(awake(waiting_since, back), 10 * MINUTE);
}

#[test]
fn a_start_with_the_clock_far_ahead_leaves_out_no_wait_once_the_clock_is_right() {
    let file = SpansFile::new("ahead");
    let right = T0 + HOUR;
    file.app_looks_until(T0, T0);
    file.app_starts(T0 + 30 * DAY).unwrap();
    tick_at(right, AwakeClock::now());
    assert_eq!(awake(T0, right), 0);
    assert_eq!(awake(T0, right + HOUR), HOUR);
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
