//! What the app does after each check: the rebases of PRs in Behind main whose switches are on, and the conflict
//! sessions of PRs in Conflicts with main. One line in the actions log for each thing it did.
use std::path::Path;

use prw_core::door::Kept;
use prw_core::table::Who;
use prw_core::wire::Failure;
use prw_core::{door, keep, log, settings};
use prw_pr::engine::{Ctx, PR};
use prw_pr::pictures::open_keys;
use prw_pr::pr::Pr;

use crate::rebase;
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
fn free_from_fixing(ctx: &mut Ctx, kept: &Kept, key: &str) -> Result<Option<Kept>, Failure> {
    if kept.state != "fixing" {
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
    ctx.advance(
        key,
        kept,
        Pr::BehindMain,
        Who::App,
        "behind main, no fix session",
    )?;
    door::read(ctx.conn, PR, key)
}

fn each(ctx: &mut Ctx, state_dir: &Path) -> Result<(), Failure> {
    let mut keys = open_keys(ctx)?;
    keys.sort();
    for key in keys {
        let Some(mut kept) = door::read(ctx.conn, PR, &key)? else {
            continue;
        };
        if let Some(moved) = free_from_fixing(ctx, &kept, &key)? {
            kept = moved;
        }
        let behind = kept.state == "behind_main" && kept.job.starts_with("rebase-");
        let conflict = kept.state == "conflicts_with_main" && kept.job.starts_with("conflict-");
        if behind && on(ctx, settings::auto_rebase(state_dir), &key, REBASE_SWITCH)? {
            if let Err(why) = rebase::run(ctx, state_dir, &key) {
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
