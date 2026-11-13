//! What the app does after each check: the rebases of PRs in Behind main whose switches are on, and the conflict
//! sessions of PRs in Conflicts with main. One line in the actions log for each thing it did.

use prw_core::check::{Place, Round};
use prw_core::checkouts::{Checkouts, Refused};
use prw_core::config::Settings;
use prw_core::statedir::StateDir;
use prw_core::table::{Registry, Who};
use prw_core::wire::{refused, Failure};
use prw_core::{keep, log};
use prw_pr::engine::Ctx;
use prw_pr::pictures::open_keys;
use prw_pr::request::PullRequest;
use prw_sessions::owner;

use crate::rebase::By;
use crate::told::Told;
use crate::unsaved;
use crate::Error;
use crate::{rebase, result, retarget};

pub(crate) fn run(round: &mut Round) {
    let state_dir = round.state_dir;
    let ctx = &mut Ctx::of(round);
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
fn move_off_merged(ctx: &mut Ctx, state_dir: &StateDir, pr: &PullRequest) -> Result<bool, Failure> {
    let key = pr.key();
    let picture = ctx.picture(key)?;
    let held = prw_sessions::record::of_pr(ctx.conn, key).map_err(prw_core::wire::usage)?;
    let (repo, git, pr_key) = rebase::tools(state_dir, key)?;
    if !picture.mine
        || held.is_some()
        || !result::due(ctx, &picture)
        || git.rebasing(&Checkouts::new(state_dir).pr_worktree(&pr_key))
    {
        return Ok(false);
    }
    let folder = unsaved::ensure(ctx, state_dir, (&repo, &pr_key), &picture)
        .map_err(|why| refused(why.to_string()))?;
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

fn each(ctx: &mut Ctx, state_dir: &StateDir) -> Result<(), Failure> {
    let mut keys = open_keys(ctx)?;
    keys.sort();
    // Auto-rebase runs only inside the working hours; Rebase now and the conflict session do not wait for them.
    let settings = Settings::of(state_dir);
    let working = settings.working_at(ctx.now);
    for key in keys {
        let Some(mut pr) = PullRequest::read(ctx, &key)? else {
            continue;
        };
        if let Some(moved) = free_from_fixing(ctx, &pr)? {
            pr = moved;
        }
        let (behind, conflict) = (pr.is_rebasing(), pr.is_solving_conflict());
        if behind || conflict {
            let picture = ctx.picture(&key)?;
            if let Some(claim) = owner::held(
                ctx.conn,
                state_dir,
                (&key, &picture.ticket, &picture.branch),
            ) {
                // your hold is no refusal of PR Watch's: Health does not list it
                Refused::clear(ctx.conn, &key);
                let told = conflict
                    && Told {
                        state_dir,
                        key: &key,
                        picture: &picture,
                    }
                    .tell(ctx);
                if !told {
                    log::action(&format!("{key}: left alone: {claim}"));
                }
                continue;
            }
        }
        if conflict
            && working
            && on(ctx, settings.auto_rebase(), &key, REBASE_SWITCH)?
            && move_off_merged(ctx, state_dir, &pr).unwrap_or_else(|why| {
                log::action(&why.line);
                false
            })
        {
            continue;
        }
        if behind && working && on(ctx, settings.auto_rebase(), &key, REBASE_SWITCH)? {
            let ran = rebase::run(ctx, state_dir, &key, By::Check);
            let line = ran.map(|_| None).map_err(Error::from);
            (Did { key: &key, line }).said(ctx);
        } else if conflict && on(ctx, settings.solve_conflicts(), &key, SOLVE_SWITCH)? {
            let line = crate::conflict::start(ctx, state_dir, &key)
                .map(|said| Some(format!("{key}: {said}")))
                .map_err(|why| Error::NoSession {
                    key: key.clone(),
                    why: Box::new(why),
                });
            (Did { key: &key, line }).said(ctx);
        } else if !behind && !conflict {
            Refused::clear(ctx.conn, &key);
        }
    }
    Ok(())
}

/// What the check did to one PR: its line when it went through (none when the rebase wrote its own), or the refusal
/// with its reason.
struct Did<'a> {
    key: &'a str,
    line: Result<Option<String>, Error>,
}

impl Did<'_> {
    /// Into the actions log. A refusal is counted for Health (`Refused`) until a check goes through.
    fn said(self, ctx: &mut Ctx) {
        match self.line {
            Ok(line) => {
                Refused::clear(ctx.conn, self.key);
                if let Some(line) = line {
                    log::action(&line);
                }
            }
            Err(why) => {
                let why = why.to_string();
                Refused::count(ctx.conn, self.key, &why, ctx.now);
                log::action(&why);
            }
        }
    }
}

/// The switch of each card (`auto_rebase`) and the one for the conflict session (`solve_conflicts`).
const REBASE_SWITCH: &str = "auto_rebase";
const SOLVE_SWITCH: &str = "solve_conflicts";

/// Each check trial-merges the PRs it read before their cards are written, and Auto-rebase acts in its turn among the
/// switches.
pub fn register(registry: &mut Registry) {
    registry.add_step(Place::Read, crate::trial::run);
    registry.add_step(Place::Rebase, run);
}
