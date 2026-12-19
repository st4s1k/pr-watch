use prw_core::githost::GitHost;
use prw_core::githost::{ReviewEvent, Standing, Wrote};
use prw_store::store::Db;
use prw_types::commitsha::CommitSha;
use prw_types::prkey::PrKey;
use prw_types::settings::Repo;
use prw_types::statedir::StateDir;

use crate::approvalback::{ApprovalBack, Tried};
use crate::lock::{Lock, Off, OFF};
use crate::runs::Runs;
use crate::Error;

pub(crate) struct LockPost<'a> {
    state_dir: &'a StateDir,
    host: &'a dyn GitHost,
}

impl<'a> LockPost<'a> {
    pub(crate) fn new(state_dir: &'a StateDir, host: &'a dyn GitHost) -> Self {
        Self { state_dir, host }
    }

    pub(crate) fn put_up(
        &self,
        conn: &mut Db,
        repo: &Repo,
        pr: &PrKey,
        session: &str,
        head: &CommitSha,
        now: i64,
    ) -> Result<Lock, Error> {
        let key = &pr.to_string();
        let mut lock = Lock {
            session: session.into(),
            head: head.to_string(),
            step: 2,
            began: now,
            at: now,
            ..Lock::default()
        };
        let body = lock.running(conn, key, now, self.state_dir)?;
        lock.put(conn, key)?;
        let wrote = self.host.review(
            repo,
            pr.number(),
            ReviewEvent::RequestChanges,
            head,
            &body,
            &[],
        );
        if matches!(wrote, Wrote::Unreached(_) | Wrote::Refused(_)) {
            Lock::del(conn, key)?;
        }
        lock.id = wrote.landed()?;
        lock.put(conn, key)?;
        Ok(lock)
    }

    fn adopt(
        &self,
        lock: &mut Lock,
        conn: &mut Db,
        repo: &Repo,
        pr: &PrKey,
    ) -> Result<bool, Error> {
        let reviews = self.host.reviews(repo, pr.number())?;
        let found = reviews
            .iter()
            .filter(|one| {
                repo.me
                    .as_ref()
                    .is_some_and(|me| one.by.as_deref() == Some(me.as_str()))
                    && one.state == "CHANGES_REQUESTED"
                    && one.commit == lock.head.as_str()
                    && prw_pr::lockline::of(&one.body).is_some()
            })
            .map(|one| one.id)
            .max();
        let Some(id) = found else {
            return Ok(false);
        };
        lock.id = id.to_string();
        lock.put(conn, &pr.to_string())?;
        Ok(true)
    }

    fn dismissed_by_hand(&self, lock: &Lock, repo: &Repo, pr: &PrKey) -> bool {
        matches!(
            self.host.standing(repo, pr.number(), &lock.id),
            Ok(Standing::Dismissed | Standing::Gone)
        )
    }

    pub(crate) fn refresh(
        &self,
        lock: &mut Lock,
        conn: &mut Db,
        repo: &Repo,
        pr: &PrKey,
        now: i64,
    ) -> Result<(), Error> {
        let key = &pr.to_string();
        if !lock.id.is_empty() && !self.dismissed_by_hand(lock, repo, pr) {
            let body = lock.running(conn, key, now, self.state_dir)?;
            self.host
                .edit_review(repo, pr.number(), &lock.id, &body)
                .landed()?;
        }
        lock.at = now;
        Ok(lock.put(conn, key)?)
    }

    pub(crate) fn take_off(
        &self,
        lock: &Lock,
        conn: &mut Db,
        repo: &Repo,
        pr: &PrKey,
        now: i64,
        off: &Off,
    ) -> Result<Tried, Error> {
        let key = &pr.to_string();
        let mut found;
        let lock = if lock.id.is_empty() {
            found = lock.clone();
            if !self.adopt(&mut found, conn, repo, pr)? {
                prw_core::log::action(&format!(
                    "{key}: no review of the lock was posted: record dropped"
                ));
                Lock::del(conn, key)?;
                return Ok(Tried::Nothing);
            }
            &found
        } else {
            lock
        };
        if self.host.review_off(repo, pr.number(), &lock.id) {
            prw_core::log::action(&format!("{key}: the lock was off already: record dropped"));
            Lock::del(conn, key)?;
            return Ok(self.approval(conn, repo, pr));
        }
        let body = lock.finished(conn, key, now, self.state_dir, off)?;
        self.host
            .edit_review(repo, pr.number(), &lock.id, &body)
            .landed()?;
        ApprovalBack::of(lock, off, Runs::posted(conn, key)?).keep(conn, key)?;
        self.host
            .dismiss(repo, pr.number(), &lock.id, OFF)
            .landed()?;
        Lock::del(conn, key)?;
        Ok(self.approval(conn, repo, pr))
    }

    fn approval(&self, conn: &mut Db, repo: &Repo, pr: &PrKey) -> Tried {
        ApprovalBack::settle(conn, self.state_dir, self.host, repo, pr)
    }
}

#[cfg(test)]
#[path = "tests/lockpost.rs"]
mod tests;
