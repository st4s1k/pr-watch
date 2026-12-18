use prw_core::git::Git;
use prw_store::checkouts::Checkouts;
use prw_store::keep;
use prw_types::prkey::PrKey;
use std::path::Path;

use prw_core::log;
use prw_pr::engine::Ctx;
use prw_types::failure::{refused, Failure};

use crate::guards::Skip;
use crate::rebase::Rebase;
use crate::rebases::Rebases;
use crate::result::Last;

const NONE: &str = "squash-none";

pub struct Under {
    pub number: prw_types::PrNumber,
    pub head: prw_types::commitsha::CommitSha,
    pub default: String,
    pub base_set: bool,
}

impl Under {
    pub fn stranded(ctx: &mut Ctx, rebase: &Rebase) -> Result<Option<Under>, Failure> {
        let Rebase {
            rebases,
            repo,
            folder,
            picture,
            ..
        } = *rebase;
        let Rebases {
            state_dir,
            git,
            writes,
            branches,
            account,
            ..
        } = rebases;
        let default = git.default_branch(folder);
        if picture.base.is_empty() || picture.base == default {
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
        let found = branches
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
        let login = prw_errors::Login {
            state_dir,
            repo,
            account,
        };
        if !login.confirmed() {
            return Err(refused(format!(
                "{}: #{number} merged, but GitHub token does not post as you: its base stays {}",
                picture.key, picture.base
            )));
        }
        if let Err(why) = writes.set_base(repo, own, &default).landed() {
            let text = format!(
                "#{number} merged, but its base stays {}: {why}",
                picture.base
            );
            let mut skip = Skip::new("base", text.clone());
            skip.detail = why.to_string();
            Last::skipped(ctx, state_dir, rebases.sessions, picture, &skip)?;
            return Err(refused(format!("{}: {text}", picture.key)));
        }
        prw_pr::picture::Picture::set_base(ctx, &picture.key, &default)?;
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
            let seen = format!(
                "{} {}",
                picture.head_str(),
                git.resolve(folder, &main)
                    .map(|sha| sha.to_string())
                    .unwrap_or_default()
            );
            let keep = keep::Keep::on(ctx.conn);
            if keep.note_get(NONE, key).ok().flatten().as_deref() == Some(seen.as_str()) {
                return Ok(None);
            }
            let found = Self::squashed(rebase)?;
            if found.is_none() {
                keep.note_put(NONE, key, &seen)?;
            }
            Ok(found)
        })
    }

    pub fn in_history(
        ctx: &mut Ctx,
        rebases: Rebases,
        key: &str,
    ) -> Result<Option<Under>, Failure> {
        Self::on(ctx, rebases, key, |_, rebase, on_main| {
            if on_main {
                Self::squashed(rebase)
            } else {
                Ok(None)
            }
        })
    }

    fn on(
        ctx: &mut Ctx,
        rebases: Rebases,
        key: &str,
        look: impl FnOnce(&mut Ctx, &Rebase, bool) -> Result<Option<Under>, Failure>,
    ) -> Result<Option<Under>, Failure> {
        let (repo, pr_key) = Rebase::repo_of(rebases.state_dir, key, Some(rebases.account))?;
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
        let Rebases {
            state_dir,
            git,
            branches,
            ..
        } = rebases;
        let default = git.default_branch(folder);
        let no_answer = |why: String| {
            refused(format!(
                "{}: no answer about merged PRs under it: {why}",
                picture.key
            ))
        };
        let merged = branches
            .merged_into(repo, &default)
            .map_err(|why| no_answer(why.to_string()))?;
        Checkouts::new(state_dir, git, branches)
            .clone_fetch(repo, &[&default])
            .map_err(|why| no_answer(why.to_string()))?;
        let main = format!("refs/remotes/origin/{default}");
        let own = picture.key.parse::<PrKey>()?.number();
        Ok(merged
            .into_iter()
            .filter(|(number, _)| *number != own)
            .find(|(_, head)| {
                git.is_ancestor(folder, head.as_str(), picture.head_str())
                    && !git.is_ancestor(folder, head.as_str(), &main)
            })
            .map(|(number, head)| Under {
                number,
                head,
                default,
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
