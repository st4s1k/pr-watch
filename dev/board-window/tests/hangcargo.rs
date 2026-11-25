// A ship that runs cargo, or waits in line for another runner's cargo tests, is not stuck in Push while that runner runs.
use jiff::Timestamp;
use prw_dev::reader::hang::{self, Step};

fn at(t: &str) -> Timestamp {
    let d: jiff::civil::DateTime = format!("2026-11-04T{t}:00").parse().unwrap();
    d.to_zoned(jiff::tz::TimeZone::system())
        .unwrap()
        .timestamp()
}

fn night() -> Vec<String> {
    ["04:14  216f2fa parses", "04:14  216f2fa runs cargo", "04:17  waits for the Refactor runner's cargo tests of 7966db8 (since 04:17), then runs cargo tests of 216f2fa"]
        .iter()
        .map(|l| format!("2026-11-04 {l}"))
        .collect()
}

#[test]
fn runs_cargo_is_the_check_and_a_line_for_the_cargo_lock_waits_while_its_holder_runs() {
    let lines = night();
    let u = hang::usuals(&lines, &lines);
    let r = hang::ship_stage(&lines, at("04:10"), &u).unwrap();
    assert_eq!(r.step, Step::Check);
    assert!(r.queued);
    let now = at("05:40");
    assert!(
        hang::stuck(now, r.since, None, r.usual, &[]),
        "past its time and quiet"
    );
    assert!(
        hang::waits(&r, false, false, true),
        "the holder runs: it waits on purpose"
    );
    assert!(
        !hang::waits(&r, false, false, false),
        "the holder is gone: stuck after the usual time"
    );
}

#[test]
fn a_line_for_the_release_suite_or_the_tools_runners_window_tests_waits_in_line() {
    for wait in [
        "waits for the runner's release suite of 3f14e1f",
        "waits for the tools runner's devboard window tests",
    ] {
        let mut lines = night();
        lines[2] =
            format!("2026-11-04 04:17  {wait} (since 04:17), then runs cargo tests of 216f2fa");
        let u = hang::usuals(&lines, &lines);
        let r = hang::ship_stage(&lines, at("04:10"), &u).unwrap();
        assert!(r.queued, "{wait}");
        assert!(hang::waits(&r, false, false, true), "{wait}");
    }
}

#[test]
fn a_lane_with_no_release_takes_the_usual_release_time_of_every_lane() {
    let all: Vec<String> = [
        "2026-11-06 11:34 [bugs]   pushed aaaaaaa to main",
        "2026-11-06 11:47 [bugs]   released v1.0.1",
        "2026-11-06 12:18 [refactor 2]   pushed bbbbbbb to main",
    ]
    .iter()
    .map(|l| l.to_string())
    .collect();
    let own = &all[2..];
    let u = hang::usuals(own, &all);
    assert_eq!(
        u.release, 13.0,
        "no release of its own: the bugs lane's 13 min"
    );
    let moved: Vec<String> = [
        "2026-11-06 11:47 [bugs]   pushed aaaaaaa to main",
        "2026-11-06 12:03 [bugs]   main moved during the cut: cut again at 5c34c61",
        "2026-11-06 12:16 [bugs]   released v1.0.2",
    ]
    .iter()
    .map(|l| l.to_string())
    .collect();
    assert_eq!(
        hang::usuals(&moved, &moved).release,
        14.0,
        "16 and 13 min cuts: the middle, rounded"
    );
}

#[test]
fn a_line_for_the_tests_job_run_waits_until_the_next_line_starts_the_clock_again() {
    let mut lines = night();
    lines[2] = "2026-11-04 04:17  waits for the runner's tests job run of 705b1fd (since 04:17), then runs cargo tests of 216f2fa".into();
    let u = hang::usuals(&lines, &lines);
    let r = hang::ship_stage(&lines, at("04:10"), &u).unwrap();
    assert!(
        r.job && hang::waits(&r, false, false, false),
        "the tests job runs: not stuck"
    );
    lines.push("2026-11-04 04:40  216f2fa runs cargo".into());
    let r = hang::ship_stage(&lines, at("04:10"), &u).unwrap();
    assert!(
        !r.job && !hang::waits(&r, false, false, false),
        "the next line: its own clock"
    );
}
