//! The lock of a pass: a change request on the PR, "Reviewing · step N of 6", that holds the merge while the review
//! runs, refreshed about every minute. At the end it gets its final body and is dismissed; it stays shown as the
//! record of what the pass did.

use prw_core::github::{Github, Standing, Wrote};
use prw_core::keep;
use prw_core::prkey::PrKey;
use prw_core::settings::Repo;
use prw_core::statedir::StateDir;
use prw_core::store::Connection;
use prw_core::wire::Failure;
use serde::{Deserialize, Serialize};

use crate::lockbody::{Ended, LockBody, Running};
use crate::lockqa::{Plan, Source};
use crate::note::Note;
use crate::passsteps::{Ending, Pass};
use crate::plan::PlanLimit;
use crate::runs::Runs;
use crate::Error;

/// The six steps of a review.
pub const STEPS: [&str; 6] = prw_pr::lockline::STEPS;
/// How often the body is refreshed.
pub const REFRESH: i64 = 60;
pub(crate) const OFF: &str = "Lock off: this review no longer holds the merge.";
const LOCK: &str = "review-lock";

/// How a pass's lock comes off: the pass ended early, or it was reviewed (and the reason its level gives no approval).
#[derive(Clone, Copy)]
pub enum Off {
    Early,
    Reviewed(Option<&'static str>),
}

impl Off {
    fn early(self) -> bool {
        matches!(self, Self::Early)
    }
}

/// The lock a pass put up: a change request that holds the merge while it runs.
#[derive(Clone, Default, Deserialize, Serialize)]
#[serde(default)]
pub struct Lock {
    pub id: String,
    pub session: String,
    pub head: String,
    pub step: u32,
    pub detail: String,
    /// What the pass waits for, if it does.
    pub waiting: String,
    /// The steps it skips from its start, each with why in a few words.
    pub skips: Vec<(usize, String)>,
    pub began: i64,
    pub at: i64,
}

impl Lock {
    pub fn get(conn: &Connection, key: &str) -> Result<Option<Lock>, Failure> {
        Note::read(conn, LOCK, key)
    }

    pub fn all(conn: &Connection) -> Result<Vec<(String, Lock)>, Failure> {
        Ok(keep::Keep::on(conn)
            .notes(LOCK)?
            .into_iter()
            .filter_map(|(key, value)| Some((key, serde_json::from_str(&value).ok()?)))
            .collect())
    }

    pub fn put(&self, conn: &mut Connection, key: &str) -> Result<(), Failure> {
        Note::write(conn, LOCK, key, self)
    }

    pub fn del(conn: &mut Connection, key: &str) -> Result<(), Failure> {
        keep::Keep::on(conn).note_del(LOCK, key)
    }

    /// The lock while the pass runs, with the questions it has asked so far.
    fn running(
        &self,
        conn: &Connection,
        key: &str,
        now: i64,
        state_dir: &StateDir,
    ) -> Result<String, Error> {
        let plan = Plan::load(conn, key)?;
        let pass = Running {
            step: self.step.clamp(1, 6) as usize,
            detail: &self.detail,
            waiting: &self.waiting,
            skips: &self.skips,
            minutes: (now - self.began) / 60,
        };
        Ok(LockBody::running(
            &pass,
            &plan,
            &Source::all(state_dir),
            now,
        ))
    }

    /// The steps a finished pass skipped, each with why: its own skips and the steps it never entered.
    fn finished_skips(
        &self,
        moves: &[(usize, i64)],
        comments: Option<usize>,
    ) -> Vec<(usize, String)> {
        let why: Vec<(usize, &str)> = self
            .skips
            .iter()
            .map(|(step, short)| (*step, short.as_str()))
            .collect();
        let pass = Pass { moves, skips: &why };
        let ending = Ending::Finished {
            last: STEPS.len(),
            comments: comments.unwrap_or_default(),
        };
        pass.steps(&[], &ending)
            .iter()
            .enumerate()
            .filter(|(_, step)| step["state"] == "skipped")
            .map(|(at, step)| (at + 1, step["why"].as_str().unwrap_or_default().to_string()))
            .collect()
    }

    /// The lock once the pass is over: what it did, what it skipped and what it checked.
    fn finished(
        &self,
        conn: &Connection,
        key: &str,
        now: i64,
        state_dir: &StateDir,
        off: Off,
    ) -> Result<String, Error> {
        let plan = Plan::load(conn, key)?;
        let comments = Runs::counted(conn, key)?;
        // A pass that ended early has only its own skips: the steps after where it stopped are to come, not skipped.
        let early = off.early();
        let skipped = if early {
            self.skips.clone()
        } else {
            let moves = Runs::moves(conn, key)?;
            self.finished_skips(&moves, comments)
        };
        let ended = Ended {
            head: &self.head,
            comments,
            skipped: &skipped,
            at: now,
            goes_on: PlanLimit::stopped_until(conn, key).filter(|_| early),
            no_approval: match off {
                Off::Reviewed(why) => why,
                Off::Early => None,
            },
        };
        let repos = Source::all(state_dir);
        Ok(if early {
            LockBody::stopped(self.step.clamp(1, 6) as usize, &ended, &plan, &repos)
        } else {
            LockBody::finished(&ended, &plan, &repos)
        })
    }

    /// Put the lock up for `session`. Err: why GitHub did not take it.
    pub fn put_up(
        conn: &mut Connection,
        repo: &Repo,
        pr: &PrKey,
        session: &str,
        head: &str,
        now: i64,
        state_dir: &StateDir,
    ) -> Result<Lock, Error> {
        let key = &pr.to_string();
        let mut lock = Lock {
            session: session.into(),
            head: head.into(),
            step: 1,
            began: now,
            at: now,
            ..Lock::default()
        };
        let body = lock.running(conn, key, now, state_dir)?;
        // the record goes first, with no id: a post that times out but lands is found by the sweep (`adopt`)
        lock.put(conn, key)?;
        let wrote =
            Github::find()?
                .pr(repo, pr.number())
                .review("REQUEST_CHANGES", head, &body, &[]);
        if matches!(wrote, Wrote::Unreached(_) | Wrote::Refused(_)) {
            Self::del(conn, key)?;
        }
        lock.id = wrote.landed()?;
        lock.put(conn, key)?;
        Ok(lock)
    }

    /// A lock whose post is not answered has no id: find the change request of ours with the lock's marker line at its
    /// head, the newest, and keep its id. Whether there was one.
    fn adopt(&mut self, conn: &mut Connection, repo: &Repo, pr: &PrKey) -> Result<bool, Error> {
        let reviews = Github::find()?.pr(repo, pr.number()).reviews()?;
        let found = reviews
            .iter()
            .filter(|one| {
                one["user"]["login"] == repo.me.as_str()
                    && one["state"] == "CHANGES_REQUESTED"
                    && one["commit_id"] == self.head.as_str()
                    && prw_pr::lockline::of(one["body"].as_str().unwrap_or_default()).is_some()
            })
            .filter_map(|one| one["id"].as_i64())
            .max();
        let Some(id) = found else {
            return Ok(false);
        };
        self.id = id.to_string();
        self.put(conn, &pr.to_string())?;
        Ok(true)
    }

    /// The lock's review as someone left it by hand: dismissed or gone. Never written on again.
    fn dismissed_by_hand(&self, repo: &Repo, pr: &PrKey) -> bool {
        matches!(
            Github::find().and_then(|github| github.pr(repo, pr.number()).standing(&self.id)),
            Ok(Standing::Dismissed | Standing::Gone)
        )
    }

    /// The running body again, with the step and the detail it is at; a lock GitHub shows dismissed is left as it is.
    pub fn refresh(
        &mut self,
        conn: &mut Connection,
        repo: &Repo,
        pr: &PrKey,
        now: i64,
        state_dir: &StateDir,
    ) -> Result<(), Error> {
        let key = &pr.to_string();
        // a lock with no id is a post still on its way: nothing on GitHub to write yet
        if !self.id.is_empty() && !self.dismissed_by_hand(repo, pr) {
            let body = self.running(conn, key, now, state_dir)?;
            Github::find()?
                .pr(repo, pr.number())
                .edit_review(&self.id, &body)
                .landed()?;
        }
        self.at = now;
        Ok(self.put(conn, key)?)
    }

    /// The lock is off already: its review is dismissed or gone, or its PR is no longer open.
    fn off_already(&self, repo: &Repo, pr: &PrKey) -> bool {
        Github::find().is_ok_and(|github| github.pr(repo, pr.number()).review_off(&self.id))
    }

    /// The final body, then the dismissal (a lock with no id is adopted first: its post may have landed); the lock's record goes only when both were taken. A lock that is off already
    /// (dismissed by hand, gone, or on a PR that ended) is only dropped from the record. `Off::Early`: the pass ended
    /// before its end, so the body says where it stopped, never "Reviewed".
    pub fn take_off(
        &self,
        conn: &mut Connection,
        repo: &Repo,
        pr: &PrKey,
        now: i64,
        state_dir: &StateDir,
        off: Off,
    ) -> Result<(), Error> {
        let key = &pr.to_string();
        let mut found;
        let lock = if self.id.is_empty() {
            found = self.clone();
            if !found.adopt(conn, repo, pr)? {
                prw_core::log::action(&format!(
                    "{key}: no review of the lock was posted: record dropped"
                ));
                return Ok(Self::del(conn, key)?);
            }
            &found
        } else {
            self
        };
        if lock.off_already(repo, pr) {
            prw_core::log::action(&format!("{key}: the lock was off already: record dropped"));
            return Ok(Self::del(conn, key)?);
        }
        let body = lock.finished(conn, key, now, state_dir, off)?;
        let github = Github::find()?;
        let on_github = github.pr(repo, pr.number());
        on_github.edit_review(&lock.id, &body).landed()?;
        on_github.dismiss(&lock.id, OFF).landed()?;
        Ok(Self::del(conn, key)?)
    }
}
