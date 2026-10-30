//! What the app does after each check: the rebases of PRs in Behind main whose switches are on, and the conflict
//! sessions of PRs in Conflicts with main. One line in the actions log for each thing it did.
use std::path::Path;

use prw_core::wire::Failure;
use prw_core::{door, keep, log, settings};
use prw_pr::engine::{Ctx, PR};
use prw_pr::pictures::open_keys;

use crate::rebase;
use crate::{REBASE_SWITCH, SOLVE_SWITCH};

pub fn run(ctx: &mut Ctx, state_dir: &Path) {
    if let Err(why) = each(ctx, state_dir) {
        log::action(&format!("rebase: {}", why.line));
    }
}

/// A global switch and the card's own, which is on until its owner flips it.
fn on(ctx: &Ctx, global: bool, key: &str, name: &str) -> Result<bool, Failure> {
    Ok(global && keep::switch(ctx.conn, key, name)?.unwrap_or(true))
}

fn each(ctx: &mut Ctx, state_dir: &Path) -> Result<(), Failure> {
    let mut keys = open_keys(ctx)?;
    keys.sort();
    for key in keys {
        let Some(kept) = door::read(ctx.conn, PR, &key)? else {
            continue;
        };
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
