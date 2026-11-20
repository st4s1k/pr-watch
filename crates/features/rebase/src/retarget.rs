//! A PR of yours built on a PR of yours that merged into main moves onto main: GitHub does not move the PR built on
//! the merged one, whether it deletes that branch or not. The PR's base is set to main (`gh pr edit --base`), then only
//! its own commits (after the last one it shares with the merged PR) are rebased. A base with an open PR, or whose
//! newest PR is someone else's or not merged into main, is never changed. A PR whose base is main already, with a
//! squash-merged PR of yours in its history, keeps its base: only its own commits move.
use prw_core::checkouts::Checkouts;
use prw_core::keep;
use prw_core::prkey::PrKey;
use prw_core::statedir::StateDir;
use std::path::Path;

use prw_core::git::Git;
use prw_core::github::Github;
use prw_core::log;
use prw_core::wire::{refused, Failure};
use prw_pr::engine::Ctx;

use crate::guards::Skip;
use crate::rebase::Rebase;
use crate::result::Last;
use crate::unsaved::Worktree;

/// The note that keeps what the last look at a PR on main saw (its head and main's), by PR key.
const NONE: &str = "squash-none";

/// The merged PR under a stranded one, and the branch the stranded one now has as its base.
pub struct Under {
    pub number: u64,
    pub head: String,
    pub default: String,
    /// True when this PR's base was set to main for the move; false when GitHub had set it already.
    pub base_set: bool,
}

impl Under {
    /// The PR is on the branch of a PR of yours that merged into main (the branch may be deleted or live on): its base is
    /// set to main now, and the merged PR is returned. None: nothing to change (it is on main, its base is open or someone
    /// else's, or no merged PR of yours was under it). A base GitHub refuses to change stays, and the card says why: it is
    /// tried again once the PR's head or main's moves. Nothing is written while gh posts as another account.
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
        if !(prw_errors::Login { state_dir, repo }).confirmed() {
            return Err(refused(format!(
                "{}: #{number} merged, but gh does not post as you: its base stays {}",
                picture.key, picture.base
            )));
        }
        if let Err(why) = github.pr(repo, own).set_base(&default).landed() {
            let text = format!(
                "#{number} merged, but its base stays {}: {why}",
                picture.base
            );
            let mut skip = Skip::new("base", text.clone());
            skip.detail = why.to_string();
            Last::skipped(ctx, state_dir, picture, &skip)?;
            return Err(refused(format!("{}: {text}", picture.key)));
        }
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

    /// The merged PR under this PR for the check: by the base's name (`stranded`) or, when the base is main already, by
    /// the PR's history (`squashed`). None: no merged PR of yours is under it. A PR on main with none is not looked at
    /// again until its head or main's (as last fetched) moves, so a plain conflict costs one GitHub call, not one at
    /// each check.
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

    /// The squash-merged PR of yours in the history of a PR on main, for Rebase now: never writes to GitHub, never
    /// remembers an answer. None also for a PR whose base is not main.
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

    /// `look` at the PR's worktree: its rebase tools, and whether its base is main.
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

    /// The PR is on main and a PR of yours that squash-merged into main is in its history (its last head is an ancestor
    /// of the PR's head and not in main: a merge commit would be in main). Nothing is written to GitHub.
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
        let merged = Github::find()
            .and_then(|github| github.merged_into(repo, &default))
            .map_err(|why| no_answer(why.to_string()))?;
        Checkouts::new(state_dir)
            .clone_fetch(git, repo, &[&default])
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

    /// The last commit `head` shares with the merged PR's last head: the PR's own commits come after it. None when git
    /// does not know that head (then all that main lacks moves).
    pub fn shared(git: &Git, folder: &Path, head: &str, merged: &str) -> Option<String> {
        git.run(folder, &["merge-base", head, merged]).ok()
    }
}
