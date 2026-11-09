//! What the app does after each check: the pushes that are still to run, the replies still due, and the worktrees of
//! PRs that ended. One line in the actions log for each thing it did.
use std::path::Path;

use prw_core::git::Git;
use prw_core::{checkouts, door, keep, log, settings};
use prw_pr::engine::{Ctx, PR, PUSH_NOTE_DUE};
use prw_pr::pictures::open_keys;
use prw_pr::unsent;
use prw_sessions::record;

use crate::{note, post, push, reply};

pub fn run(ctx: &mut Ctx, state_dir: &Path) {
    if let Err(why) = unsent::sweep(ctx)
        .and_then(|()| pushes(ctx, state_dir))
        .and_then(|()| notes(ctx, state_dir))
        .and_then(|()| reply::not_changed_due(ctx, state_dir))
        .and_then(|()| replies(ctx, state_dir))
    {
        log::action(&format!("push: {}", why.line));
    }
    worktrees(ctx, state_dir);
}

/// A PR in Pushing whose push has not run, or failed on the network: it runs now.
fn pushes(ctx: &mut Ctx, state_dir: &Path) -> Result<(), prw_core::wire::Failure> {
    for key in open_keys(ctx)? {
        let Some(kept) = door::read(ctx.conn, PR, &key)? else {
            continue;
        };
        if kept.state == "pushing" && kept.job.starts_with("push-") {
            match push::held(ctx, state_dir, &key) {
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
            match push::run(ctx, state_dir, &key, &kept.job) {
                Ok((outcome, _)) => log::action(&format!("{key}: {}", outcome.word())),
                Err(why) => log::action(&why.line),
            }
        }
    }
    Ok(())
}

/// Push notes that a push left and GitHub did not take: posted now.
fn notes(ctx: &mut Ctx, state_dir: &Path) -> Result<(), prw_core::wire::Failure> {
    for (key, _) in keep::notes(ctx.conn, PUSH_NOTE_DUE)? {
        if let Some(repo) = crate::split(&key)
            .ok()
            .and_then(|(name, _)| settings::repo(state_dir, name))
        {
            note::post_kept(ctx, &repo, &key);
        }
    }
    Ok(())
}

/// Replies that came due and were not posted (GitHub failed): posted now.
fn replies(ctx: &mut Ctx, state_dir: &Path) -> Result<(), prw_core::wire::Failure> {
    for key in keep::keys_with_due_replies(ctx.conn)? {
        if let Some(repo) = crate::split(&key)
            .ok()
            .and_then(|(name, _)| settings::repo(state_dir, name))
        {
            post::due(ctx, &repo, &key);
        }
    }
    Ok(())
}

/// A worktree whose PR ended and where no session runs goes.
fn worktrees(ctx: &Ctx, state_dir: &Path) {
    let Ok(git) = Git::find() else { return };
    let busy: Vec<String> = record::live(ctx.conn)
        .unwrap_or_default()
        .into_iter()
        .map(|session| session.folder)
        .collect();
    for (name, number, folder) in checkouts::all(state_dir) {
        let key = crate::key_of(&name, number);
        let ended = door::read(ctx.conn, PR, &key)
            .ok()
            .flatten()
            .is_some_and(|kept| kept.state == "merged" || kept.state == "closed");
        let used = busy
            .iter()
            .any(|at| !at.is_empty() && Path::new(at).starts_with(&folder));
        let Some(repo) = settings::repo(state_dir, &name) else {
            continue;
        };
        if ended && !used {
            match checkouts::remove(&git, state_dir, &repo, number) {
                Ok(()) => log::action(&format!("{key}: its worktree is removed")),
                Err(why) => log::action(&format!("{key}: {why}")),
            }
        }
    }
}
