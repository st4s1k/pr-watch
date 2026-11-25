// A pool's refusal wait (state/antigravity-until for Claude and GPT models, antigravity-gemini-until for Gemini Models) goes
// when a live quota read shows that pool at 1 % or more left and the wait is still ahead. A pool at 0 % keeps its wait.
mod common;
use common::Tools;
use prw_dev::reader::quota::{parse, Quota};
use prw_dev::stalewait::StaleWait;
use std::fs::File;
use std::time::{Duration, UNIX_EPOCH};

fn secs(stamp: &str) -> i64 {
    stamp.parse::<jiff::Timestamp>().unwrap().as_second()
}

/// A wait file with the seconds in it, written at `written`
fn wait(t: &Tools, name: &str, until: &str, written: &str) {
    t.file(&format!("state/{name}"), &format!("{}\n", secs(until)));
    let file = File::options()
        .write(true)
        .open(t.path().join("state").join(name))
        .unwrap();
    file.set_modified(UNIX_EPOCH + Duration::from_secs(secs(written) as u64))
        .unwrap();
}

fn read(out: &str, at: &str) -> Quota {
    Quota {
        at: secs(at),
        limits: parse(out),
    }
}

const GEMINI: &str = "Gemini Models\tWeekly Limit Remaining\t100%\t2026-11-14T00:54:15Z\n";
const CLAUDE_SPENT: &str = "Claude and GPT models\tWeekly Limit Remaining\t0%\t2026-11-13T16:41:42Z\n\
                            Claude and GPT models\tFive Hour Limit Remaining\t0%\t2026-11-07T05:10:22Z\n";

fn has(t: &Tools, name: &str) -> bool {
    t.path().join("state").join(name).exists()
}

#[test]
fn gemini_at_100_percent_clears_its_wait_until_wed_11_nov() {
    let t = Tools::new("stale-gemini");
    wait(
        &t,
        "antigravity-gemini-until",
        "2026-11-11T02:17:00Z",
        "2026-11-06T13:36:00Z",
    );
    StaleWait::clear(
        &t.path().join("state"),
        &read(GEMINI, "2026-11-07T02:49:00Z"),
    );
    assert!(!has(&t, "antigravity-gemini-until"));
}

#[test]
fn a_pool_at_0_percent_keeps_its_wait_and_the_other_pool_is_not_touched() {
    let t = Tools::new("stale-spent");
    wait(
        &t,
        "antigravity-until",
        "2026-11-13T00:00:00Z",
        "2026-11-06T13:36:00Z",
    );
    wait(
        &t,
        "antigravity-gemini-until",
        "2026-11-11T02:17:00Z",
        "2026-11-06T13:36:00Z",
    );
    StaleWait::clear(
        &t.path().join("state"),
        &read(&format!("{CLAUDE_SPENT}{GEMINI}"), "2026-11-07T02:49:00Z"),
    );
    assert!(
        has(&t, "antigravity-until"),
        "Claude models at 0 % keep the wait"
    );
    assert!(
        !has(&t, "antigravity-gemini-until"),
        "Gemini at 100 % loses its own"
    );
}

#[test]
fn a_wait_written_after_the_read_stays() {
    let t = Tools::new("stale-after");
    wait(
        &t,
        "antigravity-gemini-until",
        "2026-11-07T07:00:00Z",
        "2026-11-07T02:50:00Z",
    );
    StaleWait::clear(
        &t.path().join("state"),
        &read(GEMINI, "2026-11-07T02:49:00Z"),
    );
    assert!(
        has(&t, "antigravity-gemini-until"),
        "the refusal is newer than the read"
    );
}

#[test]
fn a_wait_already_over_and_a_pool_not_read_are_left_alone() {
    let t = Tools::new("stale-over");
    wait(
        &t,
        "antigravity-gemini-until",
        "2026-11-07T01:00:00Z",
        "2026-11-06T13:36:00Z",
    );
    wait(
        &t,
        "antigravity-until",
        "2026-11-13T00:00:00Z",
        "2026-11-06T13:36:00Z",
    );
    StaleWait::clear(
        &t.path().join("state"),
        &read(GEMINI, "2026-11-07T02:49:00Z"),
    );
    assert!(
        has(&t, "antigravity-gemini-until"),
        "a wait in the past is the runner's to ignore"
    );
    assert!(
        has(&t, "antigravity-until"),
        "no Claude line in the read: its wait stays"
    );
}

#[test]
fn a_pool_with_1_percent_left_loses_its_wait_and_one_at_0_percent_keeps_it() {
    let one = "Gemini Models\tWeekly Limit Remaining\t1%\t2026-11-14T00:54:15Z\n";
    let zero = "Gemini Models\tWeekly Limit Remaining\t0%\t2026-11-14T00:54:15Z\n";
    let t = Tools::new("stale-one");
    wait(
        &t,
        "antigravity-gemini-until",
        "2026-11-11T02:17:00Z",
        "2026-11-06T13:36:00Z",
    );
    StaleWait::clear(&t.path().join("state"), &read(zero, "2026-11-07T02:49:00Z"));
    assert!(
        has(&t, "antigravity-gemini-until"),
        "0 % left keeps the wait"
    );
    StaleWait::clear(&t.path().join("state"), &read(one, "2026-11-07T02:49:00Z"));
    assert!(!has(&t, "antigravity-gemini-until"), "1 % left ends it");
}
