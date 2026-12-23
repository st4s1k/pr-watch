use prw_core::git::{Failed, Git};
use prw_store::decision::Change;
use prw_store::keep;
use prw_store::shell::{Shell, ShellError};
use prw_types::prkey::PrKey;
use std::path::Path;

use prw_core::log;
use prw_pr::engine::Ctx;
use prw_pr::lane::{CtxLane, DirectCtx};
use prw_pr::request::PullRequest;
use prw_push::rebasedfrom::RebasedFrom;
use prw_types::failure::{refused, Failure};

use crate::guards::Skip;
use crate::rebase::Rebase;
use crate::rebases::Rebases;
use crate::result::Last;
use crate::rules::retarget::{MergedPr, RetargetRule};
use crate::told::Onto;

const NONE: &str = "squash-none";

pub struct Under {
    pub number: prw_types::PrNumber,
    pub head: prw_types::commitsha::CommitSha,
    pub stands_on: Option<String>,
    pub default: String,
    pub base_set: bool,
}

pub enum BaseNow {
    Stands,
    Merged(Under),
    Gone(Skip),
}

impl Under {
    pub(crate) fn base_gone(git: &dyn Git, folder: &Path, base: &str) -> Result<bool, Failed> {
        let default = git.default_branch(folder);
        Ok(RetargetRule::should_check_stranded(base, &default)
            && git.remote_head(folder, base)?.is_none())
    }

    pub fn stranded(ctx: &mut Ctx, rebase: &Rebase) -> Result<BaseNow, Failure> {
        Self::stranded_in(&DirectCtx::on(ctx), rebase, None)
    }

    fn stranded_merged_in(
        lane: &impl CtxLane,
        rebase: &Rebase,
        version: Option<i64>,
    ) -> Result<BaseNow, Failure> {
        let Rebase {
            rebases,
            repo,
            folder,
            picture,
            ..
        } = *rebase;
        let git = rebases.git;
        let gone = Self::base_gone(git, folder, &picture.base).map_err(|why| {
            refused(format!(
                "{}: no answer about {}: {}",
                picture.key,
                picture.base,
                prw_core::git::said(why)
            ))
        })?;
        if !gone {
            return Ok(BaseNow::Stands);
        }
        let default = git.default_branch(folder);
        let found = rebases
            .host
            .merged_under(repo, &picture.base, &default)
            .map_err(|why| {
                refused(format!(
                    "{}: no answer about {}: {why}",
                    picture.key, picture.base
                ))
            })?;
        if let Some(expected) = version {
            lane.read(|ctx| PullRequest::assert_version(ctx, &picture.key, expected))??;
        }
        let Some((number, last_head)) = found else {
            if repo.me.is_none() {
                return Err(refused(format!(
                    "{}: no answer about {}: GitHub did not say who you are",
                    picture.key, picture.base
                )));
            }
            return Ok(BaseNow::Gone(Skip::base_gone(&picture.base, &default)));
        };
        let pr_key: PrKey = picture.key.parse()?;
        let below = format!("{}#{number}", pr_key.repo());
        let old_heads = lane
            .read(|ctx| RebasedFrom::heads(ctx.conn, &below))?
            .map_err(|why| {
                refused(format!(
                    "{}: no answer about the old heads of #{number}: {}",
                    picture.key, why.line
                ))
            })?;
        let merged = MergedPr {
            number,
            last_head,
            old_heads,
        };
        let stands_on = merged
            .stood_on(|head| git.is_ancestor(folder, head, picture.head_str()))
            .map(String::from);
        Ok(BaseNow::Merged(Under {
            number,
            head: merged.last_head,
            stands_on,
            default,
            base_set: false,
        }))
    }

    pub fn stranded_in(
        lane: &impl CtxLane,
        rebase: &Rebase,
        version: Option<i64>,
    ) -> Result<BaseNow, Failure> {
        let mut under = match Self::stranded_merged_in(lane, rebase, version)? {
            BaseNow::Merged(under) => under,
            other => return Ok(other),
        };
        let Rebase {
            rebases,
            repo,
            picture,
            ..
        } = *rebase;
        let state_dir = rebases.state_dir;
        let pr_key: PrKey = picture.key.parse()?;
        let own = pr_key.number();
        let number = under.number;
        let default = under.default.clone();
        RetargetRule::decide_stranded_merged(
            &picture.key,
            &picture.base,
            number,
            rebases.login(repo).confirmed(),
        )?;
        if let Err(why) = rebases.host.set_base(repo, own, &default).landed() {
            let text = format!(
                "#{number} merged, but its base stays {}: {why}",
                picture.base
            );
            let mut skip = Skip::new("base", text.clone());
            skip.detail = why.to_string();
            Last::skipped_in(lane, state_dir, rebases.sessions, picture, &skip)?;
            return Err(refused(format!("{}: {text}", picture.key)));
        }
        let (key_s, default_s) = (picture.key.clone(), default.clone());
        lane.write(move |ctx| {
            if let Some(expected) = version {
                PullRequest::assert_version(ctx, &key_s, expected)?;
            }
            prw_pr::picture::Picture::set_base(ctx, &key_s, &default_s)
        })??;
        log::action(&format!(
            "{}: base set to {default} after #{number} merged",
            picture.key
        ));
        under.base_set = true;
        Ok(BaseNow::Merged(under))
    }

    pub(crate) fn merged_onto(
        ctx: &mut Ctx,
        rebases: Rebases,
        key: &str,
        conflict: bool,
    ) -> Result<Option<Onto>, Failure> {
        let picture = ctx.picture(key)?;
        if picture.into_main() && !conflict {
            return Ok(None);
        }
        let (repo, pr_key) = Rebase::repo_of(rebases.state_dir, key, Some(rebases.host))?;
        let folder = rebases
            .worktree(&pr_key)
            .ensure(ctx, &repo, &picture)
            .map_err(|why| refused(why.to_string()))?;
        let rebase = Rebase {
            rebases,
            repo: &repo,
            pr: &pr_key,
            folder: &folder,
            picture: &picture,
        };
        let lane = DirectCtx::on(ctx);
        let under = if picture.base == rebases.git.default_branch(&folder) {
            if conflict {
                Self::squashed_in(&lane, &rebase)?
            } else {
                None
            }
        } else {
            match Self::stranded_merged_in(&lane, &rebase, None)? {
                BaseNow::Merged(under) => Some(under),
                BaseNow::Stands | BaseNow::Gone(_) => None,
            }
        };
        Ok(under.map(|one| {
            let stood_on = one.start(rebases.git, &folder, picture.head_str());
            Onto {
                base: one.default,
                stood_on,
            }
        }))
    }

    pub fn find(ctx: &mut Ctx, rebases: Rebases, key: &str) -> Result<BaseNow, Failure> {
        Self::on(ctx, rebases, key, |ctx, rebase, on_main| {
            if !on_main {
                return Self::stranded(ctx, rebase);
            }
            let Rebase {
                rebases,
                folder,
                picture,
                ..
            } = *rebase;
            let git = rebases.git;
            let main = format!("refs/remotes/origin/{}", git.default_branch(folder));
            let resolved_main = git.resolve(folder, &main);
            let seen = RetargetRule::squash_seen_key(picture.head_str(), resolved_main.as_ref());
            let keep = keep::Keep::on(ctx.conn);
            if keep.note_get(NONE, key).ok().flatten().as_deref() == Some(seen.as_str()) {
                return Ok(BaseNow::Stands);
            }
            if let Some(under) = Self::squashed_in(&DirectCtx::on(ctx), rebase)? {
                return Ok(BaseNow::Merged(under));
            }
            Shell {
                reg: ctx.reg,
                now: ctx.now,
            }
            .apply_changes(
                ctx.conn,
                &[Change::NoteText {
                    kind: NONE,
                    key: key.to_string(),
                    value: seen,
                }],
            )
            .map_err(ShellError::into_failure)?;
            Ok(BaseNow::Stands)
        })
    }

    pub fn in_history_in(
        lane: &impl CtxLane,
        rebases: Rebases,
        key: &str,
    ) -> Result<Option<Under>, Failure> {
        let (repo, pr_key) = Rebase::repo_of(rebases.state_dir, key, Some(rebases.host))?;
        let picture = lane.read(|ctx| ctx.picture(key))??;
        let folder = rebases
            .worktree(&pr_key)
            .ensure_in(lane, &repo, &picture)
            .map_err(|why| refused(why.to_string()))?;
        let rebase = Rebase {
            rebases,
            repo: &repo,
            pr: &pr_key,
            folder: &folder,
            picture: &picture,
        };
        if picture.base == rebases.git.default_branch(&folder) {
            Self::squashed_in(lane, &rebase)
        } else {
            Ok(None)
        }
    }

    fn on(
        ctx: &mut Ctx,
        rebases: Rebases,
        key: &str,
        look: impl FnOnce(&mut Ctx, &Rebase, bool) -> Result<BaseNow, Failure>,
    ) -> Result<BaseNow, Failure> {
        let (repo, pr_key) = Rebase::repo_of(rebases.state_dir, key, Some(rebases.host))?;
        let picture = ctx.picture(key)?;
        let folder = rebases
            .worktree(&pr_key)
            .ensure(ctx, &repo, &picture)
            .map_err(|why| refused(why.to_string()))?;
        let rebase = Rebase {
            rebases,
            repo: &repo,
            pr: &pr_key,
            folder: &folder,
            picture: &picture,
        };
        let on_main = picture.base == rebases.git.default_branch(&folder);
        look(ctx, &rebase, on_main)
    }

    pub fn squashed_in(lane: &impl CtxLane, rebase: &Rebase) -> Result<Option<Under>, Failure> {
        let Rebase {
            rebases,
            repo,
            folder,
            picture,
            ..
        } = *rebase;
        let git = rebases.git;
        let default = git.default_branch(folder);
        let no_answer = |why: String| {
            refused(format!(
                "{}: no answer about merged PRs under it: {why}",
                picture.key
            ))
        };
        let own: PrKey = picture.key.parse()?;
        let mut old_heads = lane
            .read(|ctx| RebasedFrom::heads_in_repo(ctx.conn, own.repo()))?
            .map_err(|why| no_answer(why.line))?;
        let merged: Vec<MergedPr> = rebases
            .host
            .merged_into(repo, &default)
            .map_err(|why| no_answer(why.to_string()))?
            .into_iter()
            .map(|(number, last_head)| MergedPr {
                number,
                last_head,
                old_heads: old_heads.remove(&number).unwrap_or_default(),
            })
            .collect();
        rebases
            .checkouts()
            .clone_fetch(repo, &[&default])
            .map_err(|why| no_answer(why.to_string()))?;
        let main = format!("refs/remotes/origin/{default}");
        let not_in_main = git
            .commits_between(folder, &main, picture.head_str())
            .map_err(|why| no_answer(prw_core::git::said(why)))?;
        Ok(
            RetargetRule::squashed_pick(&merged, own.number(), &not_in_main).map(|pick| Under {
                number: pick.merged.number,
                head: pick.merged.last_head.clone(),
                stands_on: Some(pick.stands_on.into()),
                default,
                base_set: false,
            }),
        )
    }

    pub(crate) fn start(&self, git: &dyn Git, folder: &Path, head: &str) -> Option<String> {
        let shared = git
            .merge_base(folder, head, self.head.as_str())
            .ok()
            .map(|sha| sha.to_string());
        match (&self.stands_on, shared) {
            (Some(on), Some(shared)) if git.is_ancestor(folder, on, &shared) => Some(shared),
            (Some(on), _) => Some(on.clone()),
            (None, shared) => shared,
        }
    }
}

#[cfg(test)]
#[path = "tests/retarget.rs"]
mod tests;
