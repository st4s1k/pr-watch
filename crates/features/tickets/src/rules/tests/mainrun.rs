use serde_json::{json, Value};

use super::MainRun;

const MERGE: &str = "6cb88fb0123456";
const LATER: &str = "b168def0123456";
const MERGED_AT: &str = "2026-11-16T14:00:00Z";

fn note(state: &str, commit: &str, read_at: &str) -> Value {
    json!({"state": state, "commit": commit, "readAt": read_at})
}

fn run(state: &str, commit: &str, read_at: &str) -> MainRun {
    MainRun::of(Some(&note(state, commit, read_at)), MERGE, MERGED_AT)
}

#[test]
fn the_merge_commit_itself_green_counts_at_once() {
    assert_eq!(
        run("green", MERGE, "2026-11-16T14:00:05Z"),
        MainRun::SameGreen
    );
}

#[test]
fn a_later_commit_green_counts_from_a_minute_after_the_merge() {
    assert_eq!(
        run("green", LATER, "2026-11-16T14:02:00Z"),
        MainRun::LaterGreen
    );
    assert_eq!(
        run("green", LATER, "2026-11-16T14:01:00Z"),
        MainRun::LaterGreen
    );
    assert_eq!(
        run("green", LATER, "2026-11-16T14:00:59Z"),
        MainRun::NoFact,
        "main's read may be from before the merge"
    );
}

#[test]
fn the_merge_commit_red_or_running_waits() {
    for state in ["red", "running"] {
        assert_eq!(
            run(state, MERGE, "2026-11-16T14:02:00Z"),
            MainRun::SameWaits,
            "{state}"
        );
    }
}

#[test]
fn a_later_commit_not_green_says_nothing_of_the_merge() {
    for state in ["red", "running", "none", "unknown"] {
        assert_eq!(
            run(state, LATER, "2026-11-16T14:02:00Z"),
            MainRun::NoFact,
            "{state}"
        );
    }
}

#[test]
fn no_note_or_a_missing_time_says_nothing_of_the_merge() {
    assert_eq!(MainRun::of(None, MERGE, MERGED_AT), MainRun::NoFact);
    let unread = json!({"state": "green", "commit": LATER, "readAt": null});
    assert_eq!(
        MainRun::of(Some(&unread), MERGE, MERGED_AT),
        MainRun::NoFact
    );
    let green = note("green", LATER, "2026-11-16T14:02:00Z");
    assert_eq!(MainRun::of(Some(&green), MERGE, ""), MainRun::NoFact);
}
