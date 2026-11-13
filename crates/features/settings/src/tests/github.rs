use prw_core::github::Unread;
use prw_core::process::{Failed, STOPPED};

use super::silent;

fn unread(failed: &Failed, why: &str) -> Unread {
    Unread {
        why: why.into(),
        reach: failed.reach(),
    }
}

#[test]
fn a_call_killed_at_its_limit_got_no_answer_and_one_stopped_with_its_check_was_never_asked() {
    assert!(silent(&unread(
        &Failed::TimedOut,
        "gh did not answer in time"
    )));
    let stopped = format!("gh {STOPPED}");
    assert!(!silent(&unread(&Failed::Said(stopped.clone()), &stopped)));
}
