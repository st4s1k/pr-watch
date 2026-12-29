use prw_core::githost::GitHost;
use prw_core::githost::{ReviewEvent, Standing, Wrote};
use prw_sessions::lane::{Direct, Lane};
use prw_store::store::Db;
use prw_types::commitsha::CommitSha;
use prw_types::outward::Outward;
use prw_types::prkey::PrKey;
use prw_types::settings::Repo;
use prw_types::statedir::StateDir;

use crate::approvalback::{ApprovalBack, Tried};
use crate::lock::{Lock, Off, OFF};
use crate::lockqa::Plan;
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

    #[cfg(test)]
    pub(crate) fn put_up(
        &self,
        conn: &mut Db,
        repo: &Repo,
        pr: &PrKey,
        session: &str,
        head: &CommitSha,
        now: i64,
    ) -> Result<Lock, Error> {
        self.put_up_in(&Direct::on(conn), repo, pr, session, head, now)
    }

    pub(crate) fn put_up_in(
        &self,
        lane: &impl Lane,
        repo: &Repo,
        pr: &PrKey,
        session: &str,
        head: &CommitSha,
        now: i64,
    ) -> Result<Lock, Error> {
        let mut lock = Lock {
            session: session.into(),
            head: head.to_string(),
            step: 2,
            began: now,
            at: now,
            ..Lock::default()
        };
        let (key_s, lock_c, state_dir) = (pr.to_string(), lock.clone(), self.state_dir.clone());
        let body = lane.write(move |conn| -> Result<String, Error> {
            let body = lock_c.running(conn, &key_s, now, &state_dir)?;
            lock_c.put(conn, &key_s)?;
            Ok(body)
        })??;
        let wrote = self.host.review(
            repo,
            pr.number(),
            ReviewEvent::RequestChanges,
            head,
            &body,
            &[],
        );
        if matches!(wrote, Wrote::Unreached(_) | Wrote::Refused(_)) {
            let key_s = pr.to_string();
            lane.write(move |conn| Lock::del(conn, &key_s))??;
        }
        lock.id = wrote.landed()?;
        let (key_s, lock_c) = (pr.to_string(), lock.clone());
        lane.write(move |conn| lock_c.put(conn, &key_s))??;
        Ok(lock)
    }

    fn adopt_in(
        &self,
        lock: &mut Lock,
        lane: &impl Lane,
        repo: &Repo,
        pr: &PrKey,
    ) -> Result<bool, Error> {
        let reviews = self.host.reviews(repo, pr.number())?;
        let found = reviews
            .iter()
            .filter(|one| {
                repo.me
                    .as_ref()
                    .is_some_and(|me| one.by.as_deref().is_some_and(|by| me.is(by)))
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
        let (key_s, lock_c) = (pr.to_string(), lock.clone());
        lane.write(move |conn| lock_c.put(conn, &key_s))??;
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
        self.take_off_in(lock, &Direct::on(conn), repo, pr, now, off)
    }

    pub(crate) fn take_off_in(
        &self,
        lock: &Lock,
        lane: &impl Lane,
        repo: &Repo,
        pr: &PrKey,
        now: i64,
        off: &Off,
    ) -> Result<Tried, Error> {
        let key = pr.to_string();
        let mut found;
        let lock = if lock.id.is_empty() {
            found = lock.clone();
            if !self.adopt_in(&mut found, lane, repo, pr)? {
                prw_core::log::action(&format!(
                    "{key}: no review of the lock was posted: record dropped"
                ));
                let key_s = key.clone();
                lane.write(move |conn| Lock::del(conn, &key_s))??;
                return Ok(Tried::Nothing);
            }
            &found
        } else {
            lock
        };
        if self.host.review_off(repo, pr.number(), &lock.id) {
            prw_core::log::action(&format!("{key}: the lock was off already: record dropped"));
            let key_s = key.clone();
            lane.write(move |conn| Lock::del(conn, &key_s))??;
            return Ok(ApprovalBack::settle_in(
                lane,
                self.state_dir,
                self.host,
                repo,
                pr,
            ));
        }
        let (key_s, lock_c, state_dir, off_c, allows_outward) = (
            key.clone(),
            lock.clone(),
            self.state_dir.clone(),
            off.clone(),
            Outward::allows_repo(repo.repo.name()),
        );
        let (body, posted) = lane.read(|conn| -> Result<(Option<String>, usize), Error> {
            let body = lock_c.finished(conn, &key_s, now, &state_dir, &off_c)?;
            let body = if allows_outward || Outward::check(&body).is_ok() {
                Some(body)
            } else {
                let plain = lock_c.finished_with_plan(
                    conn,
                    &key_s,
                    now,
                    &state_dir,
                    &off_c,
                    &Plan::default(),
                )?;
                if Outward::check(&plain).is_ok() {
                    prw_core::log::action(&format!(
                        "{key_s}: omitted stored review plan with blocked tool names before dismissing lock"
                    ));
                    Some(plain)
                } else {
                    prw_core::log::action(&format!(
                        "{key_s}: skipped editing review lock before dismissing it because its text names blocked tools"
                    ));
                    None
                }
            };
            let posted = Runs::posted(conn, &key_s)?;
            Ok((body, posted))
        })??;
        if let Some(body) = body {
            self.host
                .edit_review(repo, pr.number(), &lock.id, &body)
                .landed()?;
        }
        let (key_s, lock_c, off_c) = (key.clone(), lock.clone(), off.clone());
        lane.write(move |conn| ApprovalBack::of(&lock_c, &off_c, posted).keep(conn, &key_s))??;
        self.host
            .dismiss(repo, pr.number(), &lock.id, OFF)
            .landed()?;
        let key_s = key;
        lane.write(move |conn| Lock::del(conn, &key_s))??;
        Ok(ApprovalBack::settle_in(
            lane,
            self.state_dir,
            self.host,
            repo,
            pr,
        ))
    }
}

#[cfg(test)]
#[path = "tests/lockpost.rs"]
mod tests;
