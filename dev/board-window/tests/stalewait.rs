// A pool's refusal wait (state/antigravity-until for the Claude models, antigravity-gemini-until for Gemini 4 Argon) goes
// when a live quota read shows that pool at 10 % or more left and the wait is still ahead (2026-11-07: a wait until Wed 11 Nov
// 02:17, written Fri 6 Nov 13:36, kept builds off Argon at 100 % left). A pool under 10 % keeps its wait.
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
    let file = File::options().write(true).open(t.path().join("state").join(name)).unwrap();
    file.set_modified(UNIX_EPOCH + Duration::from_secs(secs(written) as u64)).unwrap();
}

fn read(out: &str, at: &str) -> Quota {
    Quota { at: secs(at), limits: parse(out) }
}

const ARGON: &str = "Gemini 4 Argon\tGemini 4 Argon Weekly Limit\t100%\t2026-11-14T00:54:15Z\n";
const CLAUDE_SPENT: &str = "Claude and GPT models\tWeekly Limit Remaining\t0%\t2026-11-13T16:41:42Z\n\
                            Claude and GPT models\tFive Hour Limit Remaining\t0%\t2026-11-07T05:10:22Z\n";

fn has(t: &Tools, name: &str) -> bool {
    t.path().join("state").join(name).exists()
}

#[test]
fn argon_at_100_percent_clears_its_wait_until_wed_11_nov() {
    let t = Tools::new("stale-argon");
    wait(&t, "antigravity-gemini-until", "2026-11-11T02:17:00Z", "2026-11-06T13:36:00Z");
    StaleWait::clear(&t.path().join("state"), &read(ARGON, "2026-11-07T02:49:00Z"));
    assert!(!has(&t, "antigravity-gemini-until"));
}

#[test]
fn a_pool_at_0_percent_keeps_its_wait_and_the_other_pool_is_not_touched() {
    let t = Tools::new("stale-spent");
    wait(&t, "antigravity-until", "2026-11-13T00:00:00Z", "2026-11-06T13:36:00Z");
    wait(&t, "antigravity-gemini-until", "2026-11-11T02:17:00Z", "2026-11-06T13:36:00Z");
    StaleWait::clear(&t.path().join("state"), &read(&format!("{CLAUDE_SPENT}{ARGON}"), "2026-11-07T02:49:00Z"));
    assert!(has(&t, "antigravity-until"), "Claude models at 0 % keep the wait");
    assert!(!has(&t, "antigravity-gemini-until"), "Argon at 100 % loses its own");
}

#[test]
fn a_wait_written_after_the_read_stays() {
    let t = Tools::new("stale-after");
    wait(&t, "antigravity-gemini-until", "2026-11-07T07:00:00Z", "2026-11-07T02:50:00Z");
    StaleWait::clear(&t.path().join("state"), &read(ARGON, "2026-11-07T02:49:00Z"));
    assert!(has(&t, "antigravity-gemini-until"), "the refusal is newer than the read");
}

#[test]
fn a_wait_already_over_and_a_pool_not_read_are_left_alone() {
    let t = Tools::new("stale-over");
    wait(&t, "antigravity-gemini-until", "2026-11-07T01:00:00Z", "2026-11-06T13:36:00Z");
    wait(&t, "antigravity-until", "2026-11-13T00:00:00Z", "2026-11-06T13:36:00Z");
    StaleWait::clear(&t.path().join("state"), &read(ARGON, "2026-11-07T02:49:00Z"));
    assert!(has(&t, "antigravity-gemini-until"), "a wait in the past is the runner's to ignore");
    assert!(has(&t, "antigravity-until"), "no Claude line in the read: its wait stays");
}

#[test]
fn flash_has_its_own_wait_read_against_the_gemini_models_line() {
    let t = Tools::new("stale-flash");
    wait(&t, "antigravity-flash-until", "2026-11-11T02:17:00Z", "2026-11-06T13:36:00Z");
    wait(&t, "antigravity-gemini-until", "2026-11-11T02:17:00Z", "2026-11-06T13:36:00Z");
    let out = "Gemini Models\tWeekly Limit Remaining\t98%\t2026-11-14T01:33:11Z\nGemini 4 Argon\tGemini 4 Argon Weekly Limit\t0%\t2026-11-14T00:55:02Z\n";
    StaleWait::clear(&t.path().join("state"), &read(out, "2026-11-07T02:49:00Z"));
    assert!(!has(&t, "antigravity-flash-until"), "Flash at 98 % loses its own");
    assert!(has(&t, "antigravity-gemini-until"), "Argon at 0 % keeps its wait");
}
