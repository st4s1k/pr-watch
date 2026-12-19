use prw_core::git::Git;
use prw_store::decision::Change;
use prw_store::keep;
use prw_store::shell::{Shell, ShellError};
use prw_types::prkey::PrKey;
use std::path::Path;

use prw_core::log;
use prw_pr::engine::Ctx;
use prw_pr::lane::{CtxLane, DirectCtx};
use prw_pr::request::PullRequest;
use prw_types::failure::{refused, Failure};

use crate::guards::Skip;
use crate::rebase::Rebase;
use crate::rebases::Rebases;
use crate::result::Last;
use crate::rules::retarget::RetargetRule;

const NONE: &str = "squash-none";

pub struct Under {
    pub number: prw_types::PrNumber,
    pub head: prw_types::commitsha::CommitSha,
    pub default: String,
    pub base_set: bool,
}

impl Under {
    pub fn stranded(ctx: &mut Ctx, rebase: &Rebase) -> Result<Option<Under>, Failure> {
        Self::stranded_in(&DirectCtx::on(ctx), rebase, None)
    }

    pub fn stranded_in(
        lane: &impl CtxLane,
        rebase: &Rebase,
        version: Option<i64>,
    ) -> Result<Option<Under>, Failure> {
        let Rebase {
            rebases,
            repo,
            folder,
            picture,
            ..
        } = *rebase;
        let (state_dir, git) = (rebases.state_dir, rebases.git);
        let default = git.default_branch(folder);
        if !RetargetRule::should_check_stranded(&picture.base, &default) {
            return Ok(None);
        }
        let remote = git.remote_head(folder, &picture.base).map_err(|why| {
            refused(format!(
                "{}: no answer about {}: {}",
                picture.key,
                picture.base,
                prw_core::git::said(why)
            ))
        })?;
        if remote.is_some() {
            return Ok(None);
        }
        let found = rebases
            .host
            .merged_under(repo, &picture.base, &default)
            .map_err(|why| {
                refused(format!(
                    "{}: no answer about {}: {why}",
                    picture.key, picture.base
                ))
            })?;
        let Some((number, head)) = found else {
            return Ok(None);
        };
        let pr_key: PrKey = picture.key.parse()?;
        let own = pr_key.number();
        RetargetRule::decide_stranded_merged(
            &picture.key,
            &picture.base,
            number,
            rebases.login(repo).confirmed(),
        )?;
        if let Some(expected) = version {
            lane.read(|ctx| PullRequest::assert_version(ctx, &picture.key, expected))??;
        }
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
        Ok(Some(Under {
            number,
            head,
            default,
            base_set: true,
        }))
    }

    pub fn find(ctx: &mut Ctx, rebases: Rebases, key: &str) -> Result<Option<Under>, Failure> {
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
                return Ok(None);
            }
            let found = Self::squashed(rebase)?;
            if found.is_none() {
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
            }
            Ok(found)
        })
    }

    pub fn in_history(
        ctx: &mut Ctx,
        rebases: Rebases,
        key: &str,
    ) -> Result<Option<Under>, Failure> {
        Self::in_history_in(&DirectCtx::on(ctx), rebases, key)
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
            Self::squashed(&rebase)
        } else {
            Ok(None)
        }
    }

    fn on(
        ctx: &mut Ctx,
        rebases: Rebases,
        key: &str,
        look: impl FnOnce(&mut Ctx, &Rebase, bool) -> Result<Option<Under>, Failure>,
    ) -> Result<Option<Under>, Failure> {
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

    pub fn squashed(rebase: &Rebase) -> Result<Option<Under>, Failure> {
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
        let merged = rebases
            .host
            .merged_into(repo, &default)
            .map_err(|why| no_answer(why.to_string()))?;
        rebases
            .checkouts()
            .clone_fetch(repo, &[&default])
            .map_err(|why| no_answer(why.to_string()))?;
        let main = format!("refs/remotes/origin/{default}");
        let own = picture.key.parse::<PrKey>()?.number();
        Ok(RetargetRule::squashed_pick(
            &merged,
            own,
            &default,
            |head| git.is_ancestor(folder, head.as_str(), picture.head_str()),
            |head| git.is_ancestor(folder, head.as_str(), &main),
        )
        .map(|pick| Under {
            number: pick.number,
            head: pick.head,
            default: pick.default,
            base_set: false,
        }))
    }

    pub fn shared(git: &dyn Git, folder: &Path, head: &str, merged: &str) -> Option<String> {
        git.merge_base(folder, head, merged)
            .ok()
            .map(|sha| sha.to_string())
    }
}

#[cfg(test)]
#[path = "tests/retarget.rs"]
mod tests;
