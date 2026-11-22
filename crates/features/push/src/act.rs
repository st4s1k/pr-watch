//! What the app does after each check: the pushes that are still to run, the replies still due, and the worktrees of
//! PRs that ended. One line in the actions log for each thing it did.
use prw_core::checkouts::Checkouts;
use prw_core::config::Settings;
use prw_core::prkey::PrKey;
use prw_core::statedir::StateDir;
use std::path::Path;

use prw_core::check::{Place, Round};
use prw_core::git::Git;
use prw_core::table::Registry;
use prw_core::{keep, log};
use prw_pr::engine::{Ctx, PUSH_NOTE_DUE};
use prw_pr::request::PullRequest;
use prw_sessions::record::Record;

use crate::carry::Carry;
use crate::note::PushNote;
use crate::post::Post;
use crate::push::Push;
use crate::reply::ReplyDraft;

/// The app's steps after each check, one function for each thing it does.
pub(crate) struct Act;

impl Act {
    pub(crate) fn run(round: &mut Round) {
        let state_dir = round.state_dir;
        let ctx = &mut Ctx::of(round);
        if let Err(why) = PullRequest::sweep_unsent(ctx)
            .and_then(|()| Self::pushes(ctx, state_dir))
            .and_then(|()| Self::notes(ctx, state_dir))
            .and_then(|()| ReplyDraft::not_changed_due(ctx, state_dir))
            .and_then(|()| Self::replies(ctx, state_dir))
        {
            log::action(&format!("push: {}", why.line));
        }
        Self::worktrees(ctx, state_dir);
    }

    /// A PR in Pushing whose push has not run, or failed on the network: it runs now.
    fn pushes(ctx: &mut Ctx, state_dir: &StateDir) -> Result<(), prw_core::wire::Failure> {
        for key in PullRequest::open_keys(ctx)? {
            let Some(pr) = PullRequest::read(ctx, &key)? else {
                continue;
            };
            if pr.is_pushing() {
                match Push::held(ctx, state_dir, &key) {
                    Ok(Some(why)) => {
                        log::action(&format!("{key}: the push waits: {why}"));
                        continue;
                    }
                    Ok(None) => {}
                    Err(why) => {
                        log::action(&why.line);
                        continue;
                    }
                }
                match Push::run(ctx, state_dir, &key, &pr.kept().job) {
                    Ok((outcome, _)) => log::action(&format!("{key}: {}", outcome.word())),
                    Err(why) => log::action(&why.line),
                }
            }
        }
        Ok(())
    }

    /// Push notes that a push left and GitHub did not take: posted now.
    fn notes(ctx: &mut Ctx, state_dir: &StateDir) -> Result<(), prw_core::wire::Failure> {
        let settings = Settings::of(state_dir);
        for (key, _) in keep::Keep::on(ctx.conn).notes(PUSH_NOTE_DUE)? {
            if let Some(repo) = key
                .parse::<PrKey>()
                .ok()
                .and_then(|pr| settings.repo(pr.repo()))
            {
                PushNote::post_kept(ctx, &repo, &key);
            }
        }
        Ok(())
    }

    /// Replies that came due and were not posted (GitHub failed): posted now.
    fn replies(ctx: &mut Ctx, state_dir: &StateDir) -> Result<(), prw_core::wire::Failure> {
        let settings = Settings::of(state_dir);
        for key in keep::Replies::on(ctx.conn).keys_due()? {
            if let Some(repo) = key
                .parse::<PrKey>()
                .ok()
                .and_then(|pr| settings.repo(pr.repo()))
            {
                Post::due(ctx, &repo, &key);
            }
        }
        Ok(())
    }

    /// A worktree whose PR ended and where no session runs goes.
    fn worktrees(ctx: &Ctx, state_dir: &StateDir) {
        let Ok(git) = Git::find() else { return };
        let busy: Vec<String> = Record::live(ctx.conn)
            .unwrap_or_default()
            .into_iter()
            .map(|session| session.folder)
            .collect();
        let settings = Settings::of(state_dir);
        for (name, number, folder) in Checkouts::new(state_dir).all() {
            let pr_key = PrKey::new(&name, number);
            let key = pr_key.to_string();
            let ended = PullRequest::read(ctx, &key)
                .ok()
                .flatten()
                .is_some_and(|pr| !pr.is_open());
            let used = busy
                .iter()
                .any(|at| !at.is_empty() && Path::new(at).starts_with(&folder));
            let Some(repo) = settings.repo(&name) else {
                continue;
            };
            if ended && !used {
                match Checkouts::new(state_dir).remove(&git, &repo, &pr_key) {
                    Ok(()) => log::action(&format!("{key}: its worktree is removed")),
                    Err(why) => log::action(&format!("{key}: {why}")),
                }
            }
        }
    }
}

/// Auto-push acts at each check, in its turn among the switches.
pub fn register(registry: &mut Registry) {
    registry.add_step(Place::Read, Carry::run);
    registry.add_step(Place::Push, Act::run);
}
