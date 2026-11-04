// A ship that runs cargo, or waits in line for another runner's cargo tests, is not stuck in Push while that runner runs.
use jiff::Timestamp;
use prw_dev::reader::hang::{self, Step};

fn at(t: &str) -> Timestamp {
    let d: jiff::civil::DateTime = format!("2026-11-04T{t}:00").parse().unwrap();
    d.to_zoned(jiff::tz::TimeZone::system()).unwrap().timestamp()
}

fn night() -> Vec<String> {
    ["04:14  216f2fa parses", "04:14  216f2fa runs cargo", "04:17  waits for the Rust runner's cargo tests of 7966db8 (since 04:17), then runs cargo tests of 216f2fa"]
        .iter()
        .map(|l| format!("2026-11-04 {l}"))
        .collect()
}

#[test]
fn runs_cargo_is_the_check_and_a_line_for_the_cargo_lock_waits_while_its_holder_runs() {
    let lines = night();
    let u = hang::usuals(&lines);
    let r = hang::ship_stage(&lines, at("04:10"), &u).unwrap();
    assert_eq!(r.step, Step::Check);
    assert!(r.queued);
    let now = at("04:30");
    assert!(hang::stuck(now, r.since, None, r.usual, &[]), "past its time and quiet");
    assert!(hang::waits(&r, false, false, true), "the holder runs: it waits on purpose");
    assert!(!hang::waits(&r, false, false, false), "the holder is gone: stuck after the usual time");
}
