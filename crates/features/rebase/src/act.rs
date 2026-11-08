//! What the app does after each check: the rebases of PRs in Behind main whose switches are on, and the conflict
//! sessions of PRs in Conflicts with main. One line in the actions log for each thing it did.
use std::path::Path;

use prw_core::door::Machine;
use prw_core::table::Who;
use prw_core::wire::{refused, Failure};
use prw_core::{checkouts, keep, log, settings};
use prw_pr::engine::Ctx;
use prw_pr::pictures::open_keys;
use prw_pr::request::PullRequest;
use prw_sessions::owner;

use crate::rebase::By;
use crate::unsaved;
use crate::{rebase, result, retarget};
use crate::{REBASE_SWITCH, SOLVE_SWITCH};

pub fn run(ctx: &mut Ctx, state_dir: &Path) {
    // a fix session that has ended is known as ended before its PR is looked at
    let _ = prw_sessions::end::reap(ctx.conn, state_dir);
    if let Err(why) = each(ctx, state_dir) {
        log::action(&format!("rebase: {}", why.line));
    }
}

/// A global switch and the card's own, which is on until its owner flips it.
fn on(ctx: &Ctx, global: bool, key: &str, name: &str) -> Result<bool, Failure> {
    Ok(global && keep::switch(ctx.conn, key, name)?.unwrap_or(true))
}

/// A PR in Fixing whose fix session has ended and that is behind main: it goes to Behind main, to be rebased. A fix
/// session that still holds the PR, or fixes staged, keep it where it is.
fn free_from_fixing(ctx: &mut Ctx, pr: &PullRequest) -> Result<Option<PullRequest>, Failure> {
    let key = pr.key();
    if pr.kept().state != "fixing" {
        return Ok(None);
    }
    let picture = ctx.picture(key)?;
    let held = prw_sessions::record::of_pr(ctx.conn, key).map_err(prw_core::wire::usage)?;
    if !picture.mine
        || !picture.behind_main
        || picture.conflicts
        || picture.staged_fixes
        || held.is_some()
    {
        return Ok(None);
    }
    pr.fall_behind(ctx, Who::App, "behind main, no fix session")?;
    PullRequest::read(ctx, key)
}

/// A PR in Conflicts with main whose base is the branch of a merged PR of yours (GitHub says DIRTY once that branch is
/// gone, and no trial merge or conflict session can fetch it): its base is set to main, it moves to Behind main and
/// the rebase takes only its own commits. True when it did.
fn move_off_merged(ctx: &mut Ctx, state_dir: &Path, pr: &PullRequest) -> Result<bool, Failure> {
    let key = pr.key();
    let picture = ctx.picture(key)?;
    let held = prw_sessions::record::of_pr(ctx.conn, key).map_err(prw_core::wire::usage)?;
    let (repo, git, number) = rebase::tools(state_dir, key)?;
    if !picture.mine
        || held.is_some()
        || !result::due(ctx, &picture)
        || git.rebasing(&checkouts::worktree(state_dir, &repo.name, number))
    {
        return Ok(false);
    }
    let folder = unsaved::ensure(ctx, state_dir, (&repo, number), &picture).map_err(refused)?;
    let Some(under) = retarget::stranded(ctx, state_dir, (&git, &folder), (&repo, &picture))?
    else {
        return Ok(false);
    };
    let why = format!(
        "base set to {} after #{} merged",
        under.default, under.number
    );
    pr.fall_behind(ctx, Who::App, &why)?;
    rebase::run_under(ctx, state_dir, key, (Some(under), By::Check))?;
    Ok(true)
}

fn each(ctx: &mut Ctx, state_dir: &Path) -> Result<(), Failure> {
    let mut keys = open_keys(ctx)?;
    keys.sort();
    // Auto-rebase runs only inside the working hours; Rebase now and the conflict session do not wait for them.
    let working = settings::working_at(state_dir, ctx.now);
    for key in keys {
        let Some(mut pr) = PullRequest::read(ctx, &key)? else {
            continue;
        };
        if let Some(moved) = free_from_fixing(ctx, &pr)? {
            pr = moved;
        }
        let kept = pr.kept();
        let behind = kept.state == "behind_main" && kept.job.starts_with("rebase-");
        let conflict = kept.state == "conflicts_with_main" && kept.job.starts_with("conflict-");
        if behind || conflict {
            let picture = ctx.picture(&key)?;
            if let Some(claim) = owner::held(
                ctx.conn,
                state_dir,
                (&key, &picture.ticket, &picture.branch),
            ) {
                log::action(&format!("{key}: left alone: {claim}"));
                continue;
            }
        }
        if conflict
            && working
            && on(ctx, settings::auto_rebase(state_dir), &key, REBASE_SWITCH)?
            && move_off_merged(ctx, state_dir, &pr).unwrap_or_else(|why| {
                log::action(&why.line);
                false
            })
        {
            continue;
        }
        if behind && working && on(ctx, settings::auto_rebase(state_dir), &key, REBASE_SWITCH)? {
            if let Err(why) = rebase::run(ctx, state_dir, &key, By::Check) {
                log::action(&why.line);
            }
        } else if conflict
            && on(
                ctx,
                settings::solve_conflicts(state_dir),
                &key,
                SOLVE_SWITCH,
            )?
        {
            match crate::conflict::start(ctx, state_dir, &key) {
                Ok(said) => log::action(&format!("{key}: {said}")),
                Err(why) => log::action(&format!("{key}: no conflict session: {why}")),
            }
        }
    }
    Ok(())
}
