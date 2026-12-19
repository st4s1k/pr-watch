use prw_core::githost::{GitHost, HostReview, Thread, Wrote};
use prw_core::log::{self, OrLog};
use prw_errors::Report;
use prw_store::keep;
use prw_store::store::Db;
use prw_types::commitsha::CommitSha;
use prw_types::failure::Failure;
use prw_types::prkey::PrKey;
use prw_types::settings::Repo;
use prw_types::statedir::StateDir;
use serde::{Deserialize, Serialize};

use crate::claim::Claim;
use crate::endpass::EndPass;
use crate::lock::{Lock, Off};
use crate::lockbody::LockBody;
use crate::note::Note;

const DUE: &str = "review-approval-due";

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Tried {
    Back,
    Kept,
    Nothing,
    Due(String),
    Refused(String),
}

impl Tried {
    pub(crate) const NOTHING: &'static str = "lock off";

    pub(crate) fn word(&self) -> &'static str {
        match self {
            Tried::Back => "approval back",
            Tried::Kept => "approval kept",
            Tried::Nothing => Self::NOTHING,
            Tried::Due(_) | Tried::Refused(_) => "approval due",
        }
    }
}

#[derive(Clone, Default, Deserialize, Serialize)]
#[serde(default)]
pub(crate) struct ApprovalBack {
    pub(crate) lock: String,
    pub(crate) head: String,
    pub(crate) posted: usize,
    pub(crate) verdict: String,
    pub(crate) note: Option<String>,
}

impl ApprovalBack {
    pub(crate) fn of(lock: &Lock, off: &Off, posted: usize) -> Self {
        let (verdict, note) = match off {
            Off::Early(_) => (String::new(), None),
            Off::Reviewed { ask, .. } => (ask.verdict.clone(), ask.note.clone()),
        };
        Self {
            lock: lock.id.clone(),
            head: lock.head.clone(),
            posted,
            verdict,
            note,
        }
    }

    fn due(conn: &Db, key: &str) -> Result<Option<Self>, Failure> {
        Note::read(conn, DUE, key)
    }

    pub(crate) fn keys(conn: &Db) -> Vec<String> {
        keep::Keep::on(conn)
            .notes(DUE)
            .unwrap_or_default()
            .into_iter()
            .map(|(key, _)| key)
            .collect()
    }

    pub(crate) fn keep(&self, conn: &mut Db, key: &str) -> Result<(), Failure> {
        let early = self.verdict.is_empty();
        if early && Self::due(conn, key)?.is_some_and(|old| old.lock == self.lock) {
            return Ok(());
        }
        Note::write(conn, DUE, key, self)
    }

    fn gone(conn: &mut Db, state_dir: &StateDir, key: &str) -> Result<(), Failure> {
        keep::Keep::on(conn).note_del(DUE, key)?;
        prw_errors::Record::recovered(state_dir, &Self::source(key));
        Ok(())
    }

    pub(crate) fn settle(
        conn: &mut Db,
        state_dir: &StateDir,
        host: &dyn GitHost,
        repo: &Repo,
        pr: &PrKey,
    ) -> Tried {
        let key = &pr.to_string();
        let due = match Self::due(conn, key) {
            Ok(Some(due)) => due,
            Ok(None) => return Tried::Nothing,
            Err(why) => return Tried::Due(why.line),
        };
        let tried = due.tried(conn, host, repo, pr);
        let kept = match &tried {
            Tried::Back => {
                Claim::drop_approval(conn, key, None).and_then(|()| Claim::offer(conn, key, None))
            }
            Tried::Kept => Claim::drop_approval(conn, key, Some(&due.head)),
            Tried::Nothing => Ok(()),
            Tried::Due(why) | Tried::Refused(why) => {
                log::action(&format!("{key}: approval not put back yet: {why}"));
                return tried;
            }
        };
        kept.and_then(|()| Self::gone(conn, state_dir, key))
            .or_log("settle the dropped approval");
        tried
    }

    fn tried(&self, conn: &Db, host: &dyn GitHost, repo: &Repo, pr: &PrKey) -> Tried {
        let head = match self.ruled(conn, host, repo, pr) {
            Ok(head) => head,
            Err(tried) => return tried,
        };
        match host.approve(repo, pr.number(), &head) {
            Wrote::Done(_) | Wrote::Already => {
                log::action(&format!(
                    "{pr}: your approval at {} put back: dismissing the lock had dropped it",
                    &self.head[..self.head.len().min(7)]
                ));
                Tried::Back
            }
            Wrote::Unreached(why) => Tried::Due(why.0),
            Wrote::Unsure(why) | Wrote::Refused(why) => Tried::Refused(why.0),
        }
    }

    fn ruled(
        &self,
        conn: &Db,
        host: &dyn GitHost,
        repo: &Repo,
        pr: &PrKey,
    ) -> Result<CommitSha, Tried> {
        if self.verdict == "approve" {
            return Err(Tried::Nothing);
        }
        let Some(me) = repo.me.as_ref().map(prw_types::GitLogin::as_str) else {
            return Err(Tried::Due("your login is not known".into()));
        };
        let not_read =
            |what: &str, why: &dyn std::fmt::Display| Tried::Due(format!("{what} not read: {why}"));
        let facts = host
            .facts(repo, pr.number())
            .map_err(|why| not_read("the PR", &why))?;
        if !facts.open || facts.head.as_str() != self.head {
            return Err(Tried::Nothing);
        }
        let reviews = host
            .reviews(repo, pr.number())
            .map_err(|why| not_read("the reviews", &why))?;
        self.walk(&reviews, me)?;
        if self.findings_stand(conn, host, repo, pr, me)? {
            return Err(Tried::Kept);
        }
        if Lock::get(conn, &pr.to_string())
            .map_err(|why| not_read("the lock", &why.line))?
            .is_some()
        {
            return Err(Tried::Due("a review is running on it".into()));
        }
        Ok(facts.head)
    }

    fn walk(&self, reviews: &[HostReview], me: &str) -> Result<(), Tried> {
        let mut mine: Vec<&HostReview> = reviews
            .iter()
            .filter(|one| {
                one.by.as_deref() == Some(me)
                    && matches!(
                        one.state.as_str(),
                        "APPROVED" | "CHANGES_REQUESTED" | "DISMISSED"
                    )
            })
            .collect();
        mine.sort_by_key(|one| one.id);
        if !mine.iter().any(|one| one.id.to_string() == self.lock) {
            return Err(Tried::Due(format!(
                "the lock {} is not in the reviews read",
                self.lock
            )));
        }
        let mut over = 0;
        for one in mine.iter().rev() {
            if LockBody::ours(&one.body) {
                if one.state == "CHANGES_REQUESTED" {
                    return Err(Tried::Due("a lock of yours is still on".into()));
                }
                over += 1;
                continue;
            }
            return match (one.state == "APPROVED" && one.commit == self.head, over) {
                (false, _) => Err(Tried::Nothing),
                (true, 0) => Err(Tried::Back),
                (true, _) => Ok(()),
            };
        }
        Err(Tried::Nothing)
    }

    fn findings_stand(
        &self,
        conn: &Db,
        host: &dyn GitHost,
        repo: &Repo,
        pr: &PrKey,
        me: &str,
    ) -> Result<bool, Tried> {
        if self.verdict == "request" {
            return Ok(true);
        }
        let finished = self.verdict == "comment";
        let dropped = Claim::dropped(conn, &pr.to_string()).map_err(|why| Tried::Due(why.line))?;
        if !finished && dropped.as_deref() == Some(self.head.as_str()) {
            return Ok(true);
        }
        if self.note.is_none() && self.posted == 0 {
            return Ok(false);
        }
        let threads = host
            .threads(repo, pr.number())
            .map_err(|why| Tried::Due(format!("the threads not read: {why}")))?;
        if EndPass::holds_approval(self.note.as_deref(), &threads) {
            return Ok(true);
        }
        if self.posted == 0 {
            return Ok(false);
        }
        let existing = Thread::only_existing(&threads, me);
        Ok(if finished {
            Thread::any_open(&threads, me) && !existing
        } else {
            !existing
        })
    }

    fn source(key: &str) -> String {
        format!("end-pass:{key}:approval")
    }

    pub(crate) fn not_back(state_dir: &StateDir, repo: &Repo, pr: &PrKey, why: &str) {
        let number = pr.number();
        let link = format!("https://{}/{}/pull/{number}", repo.host, repo.repo);
        let mut error = Report::new(
            &Self::source(&pr.to_string()),
            "warning",
            &format!("{} PR {number}: approval not put back: {why}", repo.name),
        );
        error.fix_hint = Some(
            "Your approval from before the review no longer counts: approve the PR again (the link)."
                .into(),
        );
        error.link = Some(link);
        error.repo = Some(repo.name.to_string());
        error.pr = i64::try_from(number.get()).ok();
        error.send(state_dir);
    }
}

#[cfg(test)]
#[path = "tests/approvalback.rs"]
mod tests;
