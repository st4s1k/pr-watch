use prw_core::branches::Branches;
use prw_core::checkouts::Checkouts;
use prw_core::git::Git;
use prw_core::keep;
use prw_core::prkey::PrKey;
use prw_core::prwrites::PrWrites;
use prw_core::statedir::StateDir;
use std::path::Path;

use prw_core::gitcli::GitCli;
use prw_core::github::Github;
use prw_core::log;
use prw_core::wire::{refused, Failure};
use prw_pr::engine::Ctx;

use crate::guards::Skip;
use crate::rebase::Rebase;
use crate::result::Last;
use crate::unsaved::Worktree;

const NONE: &str = "squash-none";

pub struct Under {
    pub number: u64,
    pub head: String,
    pub default: String,
    pub base_set: bool,
}

impl Under {
    pub fn stranded(ctx: &mut Ctx, rebase: &Rebase) -> Result<Option<Under>, Failure> {
        let Rebase {
            state_dir,
            repo,
            git,
            folder,
            picture,
            ..
        } = *rebase;
        let default = git.default_branch(folder);
        if picture.base.is_empty() || picture.base == default {
            return Ok(None);
        }
        let no_answer = |why: prw_core::GithubError| {
            refused(format!(
                "{}: no answer about {}: {why}",
                picture.key, picture.base
            ))
        };
        let github = Github::find().map_err(no_answer)?;
        let found = github
            .merged_under(repo, &picture.base, &default)
            .map_err(no_answer)?;
        let Some((number, head)) = found else {
            return Ok(None);
        };
        let pr_key: PrKey = picture.key.parse()?;
        let own = pr_key.number();
        let login = prw_errors::Login {
            state_dir,
            repo,
            account: &github,
        };
        if !login.confirmed() {
            return Err(refused(format!(
                "{}: #{number} merged, but gh does not post as you: its base stays {}",
                picture.key, picture.base
            )));
        }
        if let Err(why) = github.set_base(repo, own, &default).landed() {
            let text = format!(
                "#{number} merged, but its base stays {}: {why}",
                picture.base
            );
            let mut skip = Skip::new("base", text.clone());
            skip.detail = why.to_string();
            Last::skipped(ctx, state_dir, picture, &skip)?;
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

    pub fn find(ctx: &mut Ctx, state_dir: &StateDir, key: &str) -> Result<Option<Under>, Failure> {
        Self::on(ctx, state_dir, key, |ctx, rebase, on_main| {
            if !on_main {
                return Self::stranded(ctx, rebase);
            }
            let Rebase {
                git,
                folder,
                picture,
                ..
            } = *rebase;
            let main = format!("refs/remotes/origin/{}", git.default_branch(folder));
            let seen = format!(
                "{} {}",
                picture.head,
                git.run(folder, &["rev-parse", &main]).unwrap_or_default()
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
        state_dir: &StateDir,
        key: &str,
    ) -> Result<Option<Under>, Failure> {
        Self::on(ctx, state_dir, key, |_, rebase, on_main| {
            if on_main {
                Self::squashed(rebase)
            } else {
                Ok(None)
            }
        })
    }

    fn on(
        ctx: &mut Ctx,
        state_dir: &StateDir,
        key: &str,
        look: impl FnOnce(&mut Ctx, &Rebase, bool) -> Result<Option<Under>, Failure>,
    ) -> Result<Option<Under>, Failure> {
        let (repo, git, pr_key) = Rebase::tools(state_dir, key)?;
        let picture = ctx.picture(key)?;
        let folder = Worktree {
            state_dir,
            pr: &pr_key,
        }
        .ensure(ctx, &repo, &picture)
        .map_err(|why| refused(why.to_string()))?;
        let rebase = Rebase {
            state_dir,
            repo: &repo,
            git: &git,
            pr: &pr_key,
            folder: &folder,
            picture: &picture,
        };
        let on_main = picture.base == git.default_branch(&folder);
        look(ctx, &rebase, on_main)
    }

    pub fn squashed(rebase: &Rebase) -> Result<Option<Under>, Failure> {
        let Rebase {
            state_dir,
            repo,
            git,
            folder,
            picture,
            ..
        } = *rebase;
        let default = git.default_branch(folder);
        let no_answer = |why: String| {
            refused(format!(
                "{}: no answer about merged PRs under it: {why}",
                picture.key
            ))
        };
        let github = Github::find().map_err(|why| no_answer(why.to_string()))?;
        let merged = github
            .merged_into(repo, &default)
            .map_err(|why| no_answer(why.to_string()))?;
        Checkouts::new(state_dir, git, &github)
            .clone_fetch(repo, &[&default])
            .map_err(|why| no_answer(why.to_string()))?;
        let main = format!("refs/remotes/origin/{default}");
        let own = picture.key.parse::<PrKey>()?.number();
        let holds = |args: &[&str]| git.run(folder, args).is_ok();
        Ok(merged
            .into_iter()
            .filter(|(number, _)| *number != own)
            .find(|(_, head)| {
                holds(&["merge-base", "--is-ancestor", head, &picture.head])
                    && !holds(&["merge-base", "--is-ancestor", head, &main])
            })
            .map(|(number, head)| Under {
                number,
                head,
                default,
                base_set: false,
            }))
    }

    pub fn shared(git: &GitCli, folder: &Path, head: &str, merged: &str) -> Option<String> {
        git.run(folder, &["merge-base", head, merged]).ok()
    }
}
