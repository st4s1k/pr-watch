use prw_core::config::Settings;
use prw_core::githost::{GitHost, Wrote};
use std::collections::HashSet;

use prw_core::log;
use prw_core::table::Who;
use prw_pr::engine::{Ctx, PR};
use prw_pr::picture::Picture;
use prw_pr::pr::Pr;
use prw_pr::readat::ReadAt;
use prw_pr::refusal::Refusal;
use prw_pr::request::PullRequest;
use prw_store::door::MoveRow;
use prw_store::keep::Keep;
use prw_store::shell::{Shell, ShellError};
use prw_types::failure::{refused, Failure};
use prw_types::prkey::PrKey;
use prw_types::GitLogin;

use crate::rules::merge::{
    MergeAction, MergeOutcomeAction, MergeOutcomeSnap, MergeReadiness, MergeRule, MergeSnap,
};

enum Turn {
    Merged,
    Refused,
    Waits,
    NotDue,
    PressedBehind,
}

pub(crate) struct MergeRun {
    pub merged: Vec<String>,
    pub left_behind: Vec<String>,
}

pub struct Merge<'a> {
    host: &'a dyn GitHost,
    cut_prs: &'a [PrKey],
}

impl<'a> Merge<'a> {
    pub(crate) fn of(host: &'a dyn GitHost) -> Merge<'a> {
        Merge { host, cut_prs: &[] }
    }

    pub(crate) fn with_cut(self, cut_prs: &'a [PrKey]) -> Merge<'a> {
        Merge { cut_prs, ..self }
    }

    pub fn run(&self, ctx: &mut Ctx, unread: &[String]) -> Result<Vec<String>, Failure> {
        Ok(self.run_round(ctx, unread)?.left_behind)
    }

    pub(crate) fn run_round(&self, ctx: &mut Ctx, unread: &[String]) -> Result<MergeRun, Failure> {
        let working = Settings::of(ctx.state_dir).working_at(ctx.now);
        let mut over: HashSet<String> = unread.iter().cloned().collect();
        let mut merged: HashSet<String> = HashSet::new();
        let mut merged_keys = Vec::new();
        let mut left_behind = Vec::new();
        let keys = PullRequest::free_keys(ctx)?;
        PullRequest::each(ctx, &keys, |ctx, key| {
            let pr_key: PrKey = key.parse()?;
            let name = pr_key.repo();
            let turn = self.turn(ctx, key, working, over.contains(name));
            match turn {
                Ok(Turn::Refused | Turn::NotDue) => {}
                Ok(Turn::PressedBehind) => {
                    if merged.contains(name) {
                        left_behind.push(key.to_string());
                    }
                }
                Ok(Turn::Merged) => {
                    merged.insert(name.to_string());
                    merged_keys.push(key.to_string());
                    over.insert(name.to_string());
                }
                Ok(Turn::Waits) | Err(_) => {
                    over.insert(name.to_string());
                }
            }
            turn.map(|_| ()).map_err(|why| Failure {
                line: format!(
                    "{}; the later PRs of {name} wait for the next check",
                    why.line
                ),
                ..why
            })
        })?;
        Ok(MergeRun {
            merged: merged_keys,
            left_behind,
        })
    }

    fn turn(
        &self,
        ctx: &mut Ctx,
        key: &str,
        working: bool,
        repo_over: bool,
    ) -> Result<Turn, Failure> {
        let merging = PullRequest::read(ctx, key)?.is_some_and(|pr| pr.is_merging());
        if !merging {
            return Ok(Turn::NotDue);
        }
        let pressed = Self::pressed(ctx, key)?;
        if repo_over && pressed {
            return Ok(Turn::PressedBehind);
        }
        if repo_over || !(working || pressed) {
            return Ok(Turn::NotDue);
        }
        self.one(ctx, key)
    }

    fn pressed(ctx: &Ctx, key: &str) -> Result<bool, Failure> {
        Ok(MoveRow::last(ctx.conn, PR, key)?
            .is_some_and(|moved| moved.to == Pr::Merging.id() && moved.by == Who::You.word()))
    }

    fn pressed_after_its_read(ctx: &Ctx, key: &str, since: i64) -> Result<bool, Failure> {
        let read_at = Keep::on(ctx.conn).picture_at(PR, key)?;
        Ok(read_at.is_none_or(|at| since > at) && Self::pressed(ctx, key)?)
    }

    pub fn again(ctx: &mut Ctx, key: &str) -> (bool, String) {
        let toast = key
            .parse::<PrKey>()
            .map_or(key.to_string(), |pr| pr.shown());
        let moved = PullRequest::load(ctx, key).and_then(|pr| {
            let decision = MergeRule::decide_again(key, pr.state(), pr.version(), ctx.table()?);
            if decision.changes.is_empty() {
                return Ok(false);
            }
            Shell {
                reg: ctx.reg,
                now: ctx.now,
            }
            .commit(ctx.conn, &decision.changes)
            .map_err(ShellError::into_failure)
        });
        match moved {
            Ok(true) => (true, format!("{toast}: tries the merge again")),
            Ok(false) => (false, format!("{toast}: no refused merge waits for you")),
            Err(why) => (false, format!("{toast}: {}", why.line)),
        }
    }

    fn one(&self, ctx: &mut Ctx, key: &str) -> Result<Turn, Failure> {
        ctx.conn.end_read();
        let Some(fresh) =
            PullRequest::read(ctx, key)?.filter(|pr| pr.is_merging() && !pr.kept().parked)
        else {
            return Ok(Turn::Waits);
        };
        let pr_key: PrKey = key.parse()?;
        let cut = self.cut_prs.contains(&pr_key);
        if !cut && Self::pressed_after_its_read(ctx, key, fresh.kept().since)? {
            log::action(&format!(
                "{key}: not merged at this check: it was read before your press"
            ));
            return Ok(Turn::NotDue);
        }
        let version = fresh.version();
        let job = fresh.into_kept().job;
        let (name, number) = (pr_key.repo(), pr_key.number());
        let settings = Settings::of(ctx.state_dir);
        let repo = pr_key
            .repo_name()
            .and_then(|repo| settings.repo_with_login(&repo, Some(self.host)))
            .ok_or_else(|| refused(format!("{name} is not a watched repo")))?;
        let login_confirmed = prw_errors::Login {
            state_dir: ctx.state_dir,
            repo: &repo,
            account: self.host,
        }
        .confirmed();
        let method = settings.merge_method();
        let picture = ctx.fresh_picture(key)?;
        let ready = if cut {
            MergeReadiness::NotReadWhole
        } else if picture.merge_flags.hold || !picture.ready_to_merge() {
            MergeReadiness::Hold
        } else {
            MergeReadiness::Ready
        };
        let Some(read) = ReadAt::of(
            picture.head.clone(),
            version,
            MergeSnap {
                key: key.to_string(),
                ready,
                login_confirmed,
            },
        ) else {
            log::action(&format!("{key}: not merged: empty head SHA"));
            return Ok(Turn::Refused);
        };
        let decision = MergeRule::decide(&read);
        let Some(MergeAction::MergeOnHost { head }) = decision.actions.first() else {
            if let Some(MergeAction::LogHold(line)) = decision.actions.first() {
                log::action(line);
            }
            return Ok(Turn::Waits);
        };
        let wrote = self.host.merge(&repo, number, method, head);
        let prior = Refusal::of(ctx.conn, key)?;
        let outcome_read = ReadAt::of(
            Some(head.clone()),
            version,
            MergeOutcomeSnap {
                key: key.to_string(),
                job,
            },
        )
        .ok_or_else(|| refused(format!("{key}: empty head SHA")))?;
        let outcome = MergeRule::decide_outcome(&outcome_read, &wrote, prior.as_ref())?;
        Shell {
            reg: ctx.reg,
            now: ctx.now,
        }
        .apply_changes(ctx.conn, &outcome.changes)
        .map_err(ShellError::into_failure)?;
        match outcome.actions.into_iter().next() {
            Some(MergeOutcomeAction::FoldNotesAndDone { job }) => {
                log::action(&format!("{key}: merged #{number} · {}", method.word()));
                if let Err(why) = self.host.fold_notes_after_merge(&repo, number) {
                    log::action(&format!("{key}: old notes not hidden: {why}"));
                }
                Picture::merged(ctx, key, repo.me.as_ref().map_or("", GitLogin::as_str))?;
                PullRequest::done(ctx, key, "merged", &job)?;
                Ok(Turn::Merged)
            }
            Some(MergeOutcomeAction::DoneRefused { job }) => {
                if let Wrote::Refused(why) = &wrote {
                    log::action(&format!("{key}: not merged: {why}"));
                }
                PullRequest::done(ctx, key, "refused", &job)?;
                Ok(Turn::Refused)
            }
            None => Ok(Turn::Waits),
        }
    }
}

#[cfg(test)]
#[path = "tests/merge.rs"]
mod tests;
