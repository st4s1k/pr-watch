//! The lock of a pass: a change request on the PR, "Reviewing · step N of 6", that holds the merge while the review
//! runs, refreshed about every minute. At the end it gets its final body and is dismissed; it stays shown as the
//! record of what the pass did.
use prw_core::clock;
use prw_core::settings::Repo;
use prw_core::store::Connection;
use prw_core::wire::Failure;

use crate::claim::{self, Lock};
use crate::github;

/// The six steps of a review.
pub const STEPS: [&str; 6] = ["Lock", "Ticket", "Code", "Find", "Comments", "Verdict"];
/// How often the body is refreshed.
pub const REFRESH: i64 = 60;
const OFF: &str = "Lock off: this review no longer holds the merge.";
const FOLD: &str = "<details><summary>How this review works</summary>\n\nThe review reads the PR, its ticket and the code around it, then leaves comments the author can act on. This message holds the merge while the review runs and comes off when it is done. If a comment is wrong, resolve its thread: the review will not raise it again.\n\n</details>";

fn utc(secs: i64) -> String {
    format!("{} UTC", &clock::stamp(secs)[11..16])
}

fn short(head: &str) -> &str {
    &head[..head.len().min(7)]
}

/// The lock while the pass runs.
pub fn running(lock: &Lock, now: i64) -> String {
    let step = lock.step.clamp(1, 6);
    let what = if lock.detail.is_empty() {
        STEPS[step as usize - 1]
    } else {
        &lock.detail
    };
    let minutes = (now - lock.began) / 60;
    let took = if minutes > 0 {
        format!(" · {minutes} min")
    } else {
        String::new()
    };
    format!(
        "Reviewing · step {step} of 6 · {what}{took}\n\n{FOLD}\n\nUpdated {}.",
        utc(now)
    )
}

/// The lock once the pass is over.
pub fn finished(head: &str, now: i64) -> String {
    format!("Reviewed {} · finished {}\n\n{FOLD}", short(head), utc(now))
}

/// Put the lock up for `session`. Err: why GitHub did not take it.
pub fn put_up(
    conn: &mut Connection,
    (repo, number, key): (&Repo, u64, &str),
    session: &str,
    head: &str,
    now: i64,
) -> Result<Lock, String> {
    let mut lock = Lock {
        session: session.into(),
        head: head.into(),
        step: 1,
        began: now,
        at: now,
        ..Lock::default()
    };
    lock.id = github::review(
        repo,
        number,
        "REQUEST_CHANGES",
        head,
        &running(&lock, now),
        &[],
    )?;
    claim::put_lock(conn, key, &lock).map_err(|why: Failure| why.line)?;
    Ok(lock)
}

/// The running body again, with the step and the detail it is at.
pub fn refresh(
    conn: &mut Connection,
    (repo, number, key): (&Repo, u64, &str),
    lock: &mut Lock,
    now: i64,
) -> Result<(), String> {
    github::edit(repo, number, &lock.id, &running(lock, now))?;
    lock.at = now;
    claim::put_lock(conn, key, lock).map_err(|why: Failure| why.line)
}

/// The final body, then the dismissal; the lock's record goes only when both were taken.
pub fn take_off(
    conn: &mut Connection,
    (repo, number, key): (&Repo, u64, &str),
    lock: &Lock,
    now: i64,
) -> Result<(), String> {
    github::edit(repo, number, &lock.id, &finished(&lock.head, now))?;
    github::dismiss(repo, number, &lock.id, OFF)?;
    claim::drop_lock(conn, key).map_err(|why: Failure| why.line)
}
