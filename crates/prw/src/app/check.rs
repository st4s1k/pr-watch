//! `App::check`: one check of GitHub, for `prw check --once [--json]` and for the loop of `prw serve`. It goes through
//! the read, the cards and the act, then the Jira read and the sweeps. The app asks each owner itself for what hands
//! back a value: the tickets for the Jira step, the reviews for the first look and the passes in line.
use prw_check::{acts, oldrows, Read};
use prw_core::check::{Place, Round};
use prw_core::prkey::PrKey;
use prw_core::settings::{self, Repo};
use prw_core::store::{self, Connection};
use prw_core::wire::{self, usage, Args, Failure, Reply};
use prw_core::{clock, keep, log, paths};
use prw_pr::check::{Check, Progress, Report, Said};
use prw_pr::engine::{Answer, Ctx};
use prw_pr::pictures;
use prw_tickets::ticket::Ticket;

use super::App;

impl Check for App {
    /// One check, now, on the app's own database.
    fn check(&self, progress: &mut dyn FnMut(Progress)) -> Result<Report, Failure> {
        let mut conn = store::open(&paths::db(&self.state_dir)).map_err(usage)?;
        let repos = settings::watched(&self.state_dir);
        let mut ctx = self.ctx(&mut conn, clock::now());
        let mut read = self.read(&mut ctx, &repos)?;
        progress(Progress::Read { repos: &read.timed });
        let (names, answers) = self.cards(&mut ctx, &repos, &mut read)?;
        progress(Progress::Cards {
            cards: read.found.len(),
        });
        let mut round = ctx.round(&self.state_dir, &repos, &read.failed, &mut read.found);
        let lines = acted(&mut round, &answers);
        progress(Progress::Act { lines });
        let jira = prw_tickets::check(round.state_dir, round.registry, round.conn, round.now);
        round.run(Place::After);
        let report = read.report(repos.len(), names, answers, jira);
        log::action(report.summary().trim_end());
        Ok(report)
    }

    /// The review passes the drop cut off are paused. A database that does not open is left for the next check.
    fn offline(&self) {
        if let Ok(mut conn) = store::open(&paths::db(&self.state_dir)) {
            let mut ctx = self.ctx(&mut conn, clock::now());
            prw_reviews::act::offline(&mut ctx, &self.state_dir);
        }
    }
}

impl App {
    /// `prw check --once [--json]`: the check, told as text or as JSON.
    pub(super) fn check_once(&self, args: &Args) -> Reply {
        if !args.has("--once") {
            return Err(usage("usage: prw check --once [--json]"));
        }
        let report = self.check(&mut |_| {})?;
        Ok(if args.json() {
            wire::json(report.json())
        } else {
            report.text()
        })
    }

    /// What a feature takes of the check at `now`: the database, the tables and the three global switches.
    fn ctx<'a>(&'a self, conn: &'a mut Connection, now: i64) -> Ctx<'a> {
        Ctx {
            conn,
            reg: &self.registry,
            now,
            auto_push: settings::auto_push(&self.state_dir),
            auto_fix: settings::auto_fix(&self.state_dir),
            auto_merge: settings::auto_merge(&self.state_dir),
        }
    }

    /// The read. The old rows fold first, then `repos` are read on GitHub.
    fn read(&self, ctx: &mut Ctx, repos: &[Repo]) -> Result<Read, Failure> {
        oldrows::fold_all(ctx, repos)?;
        // beside the old-rows fold: the park a refused claim left on a ticket's step
        Ticket::unpark_claimed(ctx.conn)?;
        Read::of(ctx, &self.state_dir, repos)
    }

    /// The cards. The pictures are made ready, then the names and each PR's picture are written, and the reviews mark
    /// each repo read for the first time. It gives the count of names kept and each PR's answer.
    fn cards(
        &self,
        ctx: &mut Ctx,
        repos: &[Repo],
        read: &mut Read,
    ) -> Result<(usize, Vec<Answer>), Failure> {
        read.finish(ctx, &self.state_dir, repos);
        let names = keep::put_names(ctx.conn, &read.names, ctx.now)?;
        let answers = pictures::apply(ctx, &read.found)?;
        let read_well = |repo: &Repo| !read.failed.iter().any(|(name, _)| *name == repo.name);
        let looked: Vec<(String, bool)> = repos
            .iter()
            .map(|repo| (repo.name.clone(), read_well(repo)))
            .collect();
        prw_reviews::firstlook::mark(ctx, &self.state_dir, &looked, &read.seen, &read.found)?;
        Ok((names, answers))
    }
}

/// The act, and what it did as lines. The steps on the written cards run first. Then the story line, so a message told
/// in this check carries the PRs' state as it is now. Then the switches act, each on its own so its log is its own.
/// Their lines are shown as rebase, reviews, merge, push. Last comes one line for each PR whose card moved, parked or
/// started a job.
fn acted(round: &mut Round, answers: &[Answer]) -> Vec<Said> {
    round.run(Place::Cards);
    round.run(Place::Before);
    let push = said(round, Place::Push);
    let rebase = said(round, Place::Rebase);
    round.run(Place::Fix);
    let reviews = said(round, Place::Reviews);
    let merge = said(round, Place::Merge);
    let queued = prw_reviews::act::queued(&Ctx::of(round));
    let mut lines = acts::lines(&[rebase, reviews, merge, push], queued);
    lines.extend(
        answers
            .iter()
            .filter(|answer| answer.moved || answer.parked || answer.start.is_some())
            .map(|answer| {
                (
                    format!("{}: {}", PrKey::shown_of(&answer.key), answer.state),
                    answer.parked,
                )
            }),
    );
    lines
}

/// The lines the steps of `place` wrote in the actions log.
fn said(round: &mut Round, place: Place) -> Vec<String> {
    log::captured(|| round.run(place)).1
}
