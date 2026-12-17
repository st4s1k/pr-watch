use prw_core::cli::provider::Provider;
use prw_core::config::Settings;
use prw_core::git::Git;
use prw_core::githost::GitHost;
use prw_core::log::{self, OrLog};
use prw_core::notifier::Notifier;
use prw_core::programs::Programs;
use prw_core::sessions::Sessions;
use prw_core::table::Who;
use prw_core::ticketboard::TicketBoard;
use prw_pr::engine::Ctx;
use prw_pr::request::PullRequest;
use prw_sessions::owner::{Looked, Owner};
use prw_store::check::Round;
use prw_store::checkouts::Refused;
use prw_store::keep;
use prw_types::failure::Failure;

use crate::conflict::ConflictJob;
use crate::rebase::{By, Ran, Rebase};
use crate::rebases::Rebases;
use crate::result::Last;
use crate::retarget::Under;
use crate::told::Told;
use crate::Error;

pub struct Act<'a> {
    pub git: Option<&'a dyn Git>,
    pub reads: Option<&'a dyn GitHost>,
    pub writes: Option<&'a dyn GitHost>,
    pub branches: Option<&'a dyn GitHost>,
    pub account: Option<&'a dyn GitHost>,
    pub sessions: &'a dyn Sessions,
    pub programs: &'a dyn Programs,
    pub claude: &'a dyn Provider,
    pub notifier: &'a dyn Notifier,
    pub jira: Option<&'a dyn TicketBoard>,
}

impl Act<'_> {
    pub fn run(&self, round: &mut Round) {
        let state_dir = round.state_dir;
        let ctx = &mut Ctx::of(round);
        prw_sessions::end::End::of(state_dir, self.sessions, self.programs, self.jira)
            .reap(ctx.conn)
            .or_log("reap rebase sessions");
        let (Some(git), Some(reads), Some(writes), Some(branches), Some(account)) = (
            self.git,
            self.reads,
            self.writes,
            self.branches,
            self.account,
        ) else {
            return;
        };
        let rebases = Rebases {
            state_dir,
            git,
            reads,
            writes,
            branches,
            account,
            sessions: self.sessions,
            programs: self.programs,
            claude: self.claude,
            notifier: self.notifier,
            jira: self.jira,
        };
        Last::resend(ctx, state_dir, self.sessions);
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
        let held = prw_sessions::record::Record::of_pr(ctx.conn, key)
            .map_err(prw_types::failure::usage)?;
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
        let held = prw_sessions::record::Record::of_pr(ctx.conn, key)
            .map_err(prw_types::failure::usage)?;
        let (_, pr_key) = Rebase::repo_of(rebases.state_dir, key, Some(rebases.account))?;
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
        let looked = Looked::default();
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
                if let Some(claim) = Owner::of(
                    &key,
                    picture.ticket.as_ref(),
                    &picture.branch,
                    Some(rebases.git),
                )
                .held_in(&looked, ctx.conn, state_dir)
                {
                    Refused::clear(ctx.conn, &key);
                    let told = Told {
                        state_dir,
                        key: &key,
                        picture: &picture,
                        git: Some(rebases.git),
                        claude: rebases.claude,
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

#[cfg(test)]
#[path = "tests/act.rs"]
mod tests;
