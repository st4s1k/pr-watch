//! The lock of a pass: a change request on the PR, "Reviewing · step N of 6", that holds the merge while the review
//! runs, refreshed about every minute. At the end it gets its final body and is dismissed; it stays shown as the
//! record of what the pass did.

use prw_core::github::{Github, Standing};
use prw_core::prkey::PrKey;
use prw_core::settings::Repo;
use prw_core::statedir::StateDir;
use prw_core::store::Connection;
use prw_core::wire::Failure;

use crate::claim::{self, Lock};
use crate::lockbody::{self, Ended, Running};
use crate::passsteps::{self, Ending, Pass};
use crate::{lockqa, plan, runs};

/// The six steps of a review.
pub const STEPS: [&str; 6] = prw_pr::lockline::STEPS;
/// How often the body is refreshed.
pub const REFRESH: i64 = 60;
pub(crate) const OFF: &str = "Lock off: this review no longer holds the merge.";

fn line(why: Failure) -> String {
    why.line
}

/// The lock while the pass runs, with the questions it has asked so far.
fn running(
    conn: &Connection,
    key: &str,
    lock: &Lock,
    now: i64,
    state_dir: &StateDir,
) -> Result<String, String> {
    let plan = lockqa::load(conn, key).map_err(line)?;
    let pass = Running {
        step: lock.step.clamp(1, 6) as usize,
        detail: &lock.detail,
        waiting: &lock.waiting,
        skips: &lock.skips,
        minutes: (now - lock.began) / 60,
    };
    Ok(lockbody::running(
        &pass,
        &plan,
        &lockqa::sources(state_dir),
        now,
    ))
}

/// The steps a finished pass skipped, each with why: its own skips and the steps it never entered.
fn finished_skips(
    lock: &Lock,
    moves: &[(usize, i64)],
    comments: Option<usize>,
) -> Vec<(usize, String)> {
    let why: Vec<(usize, &str)> = lock
        .skips
        .iter()
        .map(|(step, short)| (*step, short.as_str()))
        .collect();
    let pass = Pass { moves, skips: &why };
    let ending = Ending::Finished {
        last: STEPS.len(),
        comments: comments.unwrap_or_default(),
    };
    passsteps::steps(&pass, &[], &ending)
        .iter()
        .enumerate()
        .filter(|(_, step)| step["state"] == "skipped")
        .map(|(at, step)| (at + 1, step["why"].as_str().unwrap_or_default().to_string()))
        .collect()
}

/// The lock once the pass is over: what it did, what it skipped and what it checked.
fn finished(
    conn: &Connection,
    key: &str,
    lock: &Lock,
    now: i64,
    (state_dir, early): (&StateDir, bool),
) -> Result<String, String> {
    let plan = lockqa::load(conn, key).map_err(line)?;
    let comments = runs::counted(conn, key).map_err(line)?;
    // A pass that ended early has only its own skips: the steps after where it stopped are to come, not skipped.
    let skipped = if early {
        lock.skips.clone()
    } else {
        let moves = runs::moves(conn, key).map_err(line)?;
        finished_skips(lock, &moves, comments)
    };
    let ended = Ended {
        head: &lock.head,
        comments,
        skipped: &skipped,
        at: now,
        goes_on: plan::stopped_until(conn, key).filter(|_| early),
    };
    let repos = lockqa::sources(state_dir);
    Ok(if early {
        lockbody::stopped(lock.step.clamp(1, 6) as usize, &ended, &plan, &repos)
    } else {
        lockbody::finished(&ended, &plan, &repos)
    })
}

/// Put the lock up for `session`. Err: why GitHub did not take it.
pub fn put_up(
    conn: &mut Connection,
    (repo, pr): (&Repo, &PrKey),
    (session, head): (&str, &str),
    (now, state_dir): (i64, &StateDir),
) -> Result<Lock, String> {
    let key = &pr.to_string();
    let mut lock = Lock {
        session: session.into(),
        head: head.into(),
        step: 1,
        began: now,
        at: now,
        ..Lock::default()
    };
    let body = running(conn, key, &lock, now, state_dir)?;
    lock.id = Github::find()
        .map_err(|e| e.to_string())?
        .pr(repo, pr.number())
        .review("REQUEST_CHANGES", head, &body, &[])
        .landed()
        .map_err(|e| e.to_string())?;
    claim::put_lock(conn, key, &lock).map_err(line)?;
    Ok(lock)
}

/// The lock's review as someone left it by hand: dismissed or gone. Never written on again.
fn dismissed_by_hand(repo: &Repo, pr: &PrKey, lock: &Lock) -> bool {
    matches!(
        Github::find().and_then(|github| github.pr(repo, pr.number()).standing(&lock.id)),
        Ok(Standing::Dismissed | Standing::Gone)
    )
}

/// The running body again, with the step and the detail it is at; a lock GitHub shows dismissed is left as it is.
pub fn refresh(
    conn: &mut Connection,
    (repo, pr): (&Repo, &PrKey),
    lock: &mut Lock,
    (now, state_dir): (i64, &StateDir),
) -> Result<(), String> {
    let key = &pr.to_string();
    if !dismissed_by_hand(repo, pr, lock) {
        let body = running(conn, key, lock, now, state_dir)?;
        Github::find()
            .map_err(|e| e.to_string())?
            .pr(repo, pr.number())
            .edit_review(&lock.id, &body)
            .landed()
            .map_err(|e| e.to_string())?;
    }
    lock.at = now;
    claim::put_lock(conn, key, lock).map_err(line)
}

/// The lock is off already: its review is dismissed or gone, or its PR is no longer open.
fn off_already(repo: &Repo, pr: &PrKey, lock: &Lock) -> bool {
    Github::find().is_ok_and(|github| github.pr(repo, pr.number()).review_off(&lock.id))
}

/// The final body, then the dismissal; the lock's record goes only when both were taken. A lock that is off already
/// (dismissed by hand, gone, or on a PR that ended) is only dropped from the record. `early`: the pass ended
/// before its end, so the body says where it stopped, never "Reviewed".
pub fn take_off(
    conn: &mut Connection,
    (repo, pr): (&Repo, &PrKey),
    lock: &Lock,
    (now, state_dir): (i64, &StateDir),
    early: bool,
) -> Result<(), String> {
    let key = &pr.to_string();
    if off_already(repo, pr, lock) {
        prw_core::log::action(&format!("{key}: the lock was off already: record dropped"));
        return claim::drop_lock(conn, key).map_err(line);
    }
    let body = finished(conn, key, lock, now, (state_dir, early))?;
    let github = Github::find().map_err(|e| e.to_string())?;
    let on_github = github.pr(repo, pr.number());
    on_github
        .edit_review(&lock.id, &body)
        .landed()
        .map_err(|e| e.to_string())?;
    on_github
        .dismiss(&lock.id, OFF)
        .landed()
        .map_err(|e| e.to_string())?;
    claim::drop_lock(conn, key).map_err(line)
}
