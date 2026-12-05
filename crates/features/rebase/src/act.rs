use prw_core::session::sessionhost::SessionHost;
use std::fmt::Display;

use prw_core::check::{Place, Round};
use prw_core::checkouts::Refused;
use prw_core::config::Settings;
use prw_core::gitcli::GitCli;
use prw_core::github::Github;
use prw_core::programs::HostPrograms;
use prw_core::table::{Registry, Who};
use prw_core::wire::Failure;
use prw_core::{keep, log};
use prw_pr::engine::Ctx;
use prw_pr::request::PullRequest;
use prw_sessions::owner::Owner;

use crate::conflict::ConflictJob;
use crate::rebase::{By, Ran, Rebase};
use crate::rebases::Rebases;
use crate::reread::Reread;
use crate::result::Last;
use crate::retarget::Under;
use crate::told::Told;
use crate::trial::Trial;
use crate::Error;

pub(crate) struct Act;

impl Act {
    fn found<T>(tool: Result<T, impl Display>) -> Option<T> {
        tool.map_err(|why| log::action(&format!("rebase: {why}")))
            .ok()
    }

    pub(crate) fn run(round: &mut Round) {
        let state_dir = round.state_dir;
        let ctx = &mut Ctx::of(round);
        let _ = prw_sessions::end::End::of(state_dir, &SessionHost::new(state_dir), &HostPrograms)
            .reap(ctx.conn);
        let Some(git) = Self::found(GitCli::find()) else {
            return;
        };
        let Some(github) = Self::found(Github::find()) else {
            return;
        };
        let rebases = Rebases::of(state_dir, &git, &github, &HostPrograms);
        if let Err(why) = Self::each(ctx, rebases) {
            log::action(&format!("rebase: {}", why.line));
        }
    }

    fn on(ctx: &Ctx, global: bool, key: &str, name: &str) -> Result<bool, Failure> {
        Ok(global && keep::Keep::on(ctx.conn).switch(key, name)?.unwrap_or(true))
    }

    fn free_from_fixing(ctx: &mut Ctx, pr: &PullRequest) -> Result<Option<PullRequest>, Failure> {
        let key = pr.key();
        if pr.kept().state != "fixing" {
            return Ok(None);
        }
        let picture = ctx.picture(key)?;
        let held =
            prw_sessions::record::Record::of_pr(ctx.conn, key).map_err(prw_core::wire::usage)?;
        if !picture.mine
            || !picture.main_diff.behind_main
            || picture.main_diff.conflicts
            || picture.staged.fixes
            || held.is_some()
        {
            return Ok(None);
        }
        pr.fall_behind(ctx, Who::App, "behind main, no fix session")?;
        PullRequest::read(ctx, key)
    }

    fn move_off_merged(
        ctx: &mut Ctx,
        rebases: Rebases,
        pr: &PullRequest,
    ) -> Result<Option<Ran>, Failure> {
        let key = pr.key();
        let picture = ctx.picture(key)?;
        let held =
            prw_sessions::record::Record::of_pr(ctx.conn, key).map_err(prw_core::wire::usage)?;
        let (_, pr_key) = Rebase::repo_of(rebases.state_dir, key)?;
        if !picture.mine
            || held.is_some()
            || !Last::due(ctx, &picture)
            || rebases
                .git
                .rebasing(&rebases.state_dir.pr_worktree(&pr_key))
        {
            return Ok(None);
        }
        let Some(under) = Under::find(ctx, rebases, key)? else {
            return Ok(None);
        };
        let why = format!(
            "#{} merged: its own commits move onto {}",
            under.number, under.default
        );
        pr.fall_behind(ctx, Who::App, &why)?;
        rebases
            .run_under(ctx, key, Some(under), By::Check)
            .map(Some)
    }

    fn start_conflict(ctx: &mut Ctx, rebases: Rebases, key: &str) {
        let line = ConflictJob { rebases }
            .start(ctx, key)
            .map(|said| Some(format!("{key}: {said}")))
            .map_err(|why| Error::NoSession {
                key: key.to_string(),
                why: Box::new(why),
            });
        (Did { key, line }).said(ctx);
    }

    fn each(ctx: &mut Ctx, rebases: Rebases) -> Result<(), Failure> {
        let state_dir = rebases.state_dir;
        let mut keys = PullRequest::open_keys(ctx)?;
        keys.sort();
        let settings = Settings::of(state_dir);
        let working = settings.working_at(ctx.now);
        for key in keys {
            let Some(mut pr) = PullRequest::read(ctx, &key)? else {
                continue;
            };
            if let Some(moved) = Self::free_from_fixing(ctx, &pr)? {
                pr = moved;
            }
            let (behind, conflict) = (pr.is_rebasing(), pr.is_solving_conflict());
            if behind || conflict {
                let picture = ctx.picture(&key)?;
                if let Some(claim) =
                    Owner::of(&key, &picture.ticket, &picture.branch).held(ctx.conn, state_dir)
                {
                    Refused::clear(ctx.conn, &key);
                    let told = Told {
                        state_dir,
                        key: &key,
                        picture: &picture,
                    };
                    let told = if conflict {
                        told.conflict(ctx)
                    } else {
                        told.behind(ctx, pr.kept().since)
                    };
                    if !told {
                        log::action(&format!("{key}: left alone: {claim}"));
                    }
                    continue;
                }
            }
            if conflict && working && Self::on(ctx, settings.auto_rebase(), &key, REBASE_SWITCH)? {
                let ran = Self::move_off_merged(ctx, rebases, &pr).unwrap_or_else(|why| {
                    log::action(&why.line);
                    None
                });
                if let Some(ran) = ran {
                    if matches!(ran, Ran::Done(_, "conflict"))
                        && Self::on(ctx, settings.solve_conflicts(), &key, SOLVE_SWITCH)?
                    {
                        Self::start_conflict(ctx, rebases, &key);
                    }
                    continue;
                }
            }
            if behind && working && Self::on(ctx, settings.auto_rebase(), &key, REBASE_SWITCH)? {
                let ran = rebases.run(ctx, &key, By::Check);
                let hit = matches!(ran, Ok(Ran::Done(_, "conflict")));
                let line = ran.map(|_| None).map_err(Error::from);
                (Did { key: &key, line }).said(ctx);
                if hit && Self::on(ctx, settings.solve_conflicts(), &key, SOLVE_SWITCH)? {
                    Self::start_conflict(ctx, rebases, &key);
                }
            } else if conflict && Self::on(ctx, settings.solve_conflicts(), &key, SOLVE_SWITCH)? {
                Self::start_conflict(ctx, rebases, &key);
            } else if !behind && !conflict {
                Refused::clear(ctx.conn, &key);
            }
        }
        Ok(())
    }
}

struct Did<'a> {
    key: &'a str,
    line: Result<Option<String>, Error>,
}

impl Did<'_> {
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

const REBASE_SWITCH: &str = "auto_rebase";
const SOLVE_SWITCH: &str = "solve_conflicts";

pub fn register(registry: &mut Registry) {
    registry.add_step(Place::Read, Trial::run);
    registry.add_step(Place::After, Reread::run);
    registry.add_step(Place::Rebase, Act::run);
}

#[cfg(test)]
#[path = "tests/act.rs"]
mod tests;
