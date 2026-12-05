use prw_core::check::Round;
use prw_core::config::Settings;
use prw_core::gitcli::GitCli;
use prw_core::github::Github;
use prw_core::prkey::PrKey;
use prw_core::programs::HostPrograms;
use prw_core::prreads::PrReads;
use prw_core::prwrites::PrWrites;
use prw_core::session::sessionhost::SessionHost;
use prw_core::session::Kind;
use prw_core::settings::Repo;
use prw_core::statedir::StateDir;
use prw_core::table::Who;
use prw_core::wire::{refused, usage, Failure};
use prw_core::{clock, keep, log};
use prw_pr::engine::{main_key, Ctx, MAIN_RED, RERUN};
use prw_pr::picture::Picture;
use prw_pr::pictures::Pictures;
use prw_pr::request::PullRequest;
use prw_pr::rerun::Rerun;
use prw_push::checkout::Checkout;
use prw_sessions::launch::{Launcher, Started};
use prw_sessions::options::{Job, Pass};
use prw_sessions::owner::Owner;

use crate::Error;

pub struct Checks<'a> {
    reads: &'a dyn PrReads,
    writes: &'a dyn PrWrites,
}

impl<'a> Checks<'a> {
    pub fn of(github: &'a Github) -> Checks<'a> {
        Checks {
            reads: github,
            writes: github,
        }
    }

    fn repo_of(state_dir: &StateDir, key: &str) -> Option<Repo> {
        key.parse::<PrKey>()
            .ok()
            .and_then(|pr| Settings::of(state_dir).repo(pr.repo()))
    }

    fn red(picture: &Picture) -> bool {
        picture.mine
            && !picture.flags.draft
            && !picture.merged
            && !picture.closed
            && picture.checks.failing > 0
    }

    pub(crate) fn main(&self, round: &mut Round) {
        let (state_dir, conn) = (round.state_dir, &mut *round.conn);
        let mut seen: Vec<String> = Vec::new();
        for picture in Pictures::found(round.found)
            .iter()
            .filter(|picture| Self::red(picture))
        {
            let name = main_key(&picture.key, &picture.base);
            let Some(repo) = Self::repo_of(state_dir, &picture.key) else {
                continue;
            };
            if seen.contains(&name) {
                continue;
            }
            seen.push(name.clone());
            let blocked = if picture.base == prw_pr::mainred::BRANCH {
                prw_pr::mainred::Main::of(&repo.name).red(conn)
            } else {
                self.base_red(&repo, &picture.base, &name)
            };
            let kept = match blocked {
                None => continue,
                Some(true) => keep::Keep::on(conn).note_put(MAIN_RED, &name, "1"),
                Some(false) => keep::Keep::on(conn).note_del(MAIN_RED, &name),
            };
            if let Err(why) = kept {
                log::action(&why.line);
            }
        }
    }

    fn base_red(&self, repo: &Repo, base: &str, name: &str) -> Option<bool> {
        match self.reads.failed_checks(repo, base) {
            Ok(failed) => Some(failed > 0),
            Err(why) => {
                log::action(&format!("{name}: its checks were not read: {why}"));
                None
            }
        }
    }

    pub fn rerun(&self, ctx: &mut Ctx) -> Result<(), Failure> {
        for key in PullRequest::open_keys(ctx)? {
            let picture = ctx.picture(&key)?;
            let Some(repo) = Self::repo_of(ctx.state_dir, &key).filter(|_| {
                Self::red(&picture)
                    && picture.check_flags.rerun_due
                    && !picture.check_flags.main_red
            }) else {
                continue;
            };
            let runs = match self.reads.failed_runs(&repo, &picture.head) {
                Ok(runs) => runs,
                Err(why) => {
                    log::action(&format!("{key}: its failed runs were not listed: {why}"));
                    continue;
                }
            };
            let mut refused: Vec<(String, String)> = Vec::new();
            for id in &runs {
                match self.writes.rerun_failed(&repo, id).landed() {
                    Ok(_) => log::action(&format!("{key}: run {id} runs again")),
                    Err(why) => {
                        log::action(&format!("{key}: run {id} was not run again: {why}"));
                        refused.push((id.clone(), why.to_string()));
                    }
                }
            }
            for row in &picture.checks.rows {
                let Some(run) = row.run().filter(|run| runs.iter().any(|id| id == run)) else {
                    continue;
                };
                let why = refused
                    .iter()
                    .find(|(id, _)| id == run)
                    .map(|(_, why)| why.clone())
                    .unwrap_or_default();
                let tried = Rerun {
                    at: clock::stamp(ctx.now),
                    by: "app".into(),
                    head: picture.head.clone(),
                    ok: why.is_empty(),
                    why,
                };
                tried.put(ctx.conn, &key, &row.name)?;
            }
            keep::Keep::on(ctx.conn).note_put(RERUN, &key, &picture.head)?;
        }
        Ok(())
    }

    pub fn press(ctx: &mut Ctx, pr: &PrKey, check: &str) -> (bool, String) {
        match Github::find() {
            Ok(github) => Checks::of(&github).rerun_one(ctx, pr, check),
            Err(why) => (false, format!("{}: {check} not re-run: {why}", pr.shown())),
        }
    }

    fn rerun_one(&self, ctx: &mut Ctx, pr: &PrKey, check: &str) -> (bool, String) {
        let (key, toast) = (pr.to_string(), pr.shown());
        let picture = match ctx.picture(&key) {
            Ok(picture) if picture.mine && Self::red(&picture) => picture,
            _ => {
                return (
                    false,
                    format!("{toast} is not one of your PRs with a red check"),
                )
            }
        };
        let Some(row) = picture.checks.rows.iter().find(|row| row.name == check) else {
            return (
                false,
                format!(
                    "{toast}: {} does not fail now",
                    if check.is_empty() {
                        "which check?"
                    } else {
                        check
                    }
                ),
            );
        };
        let Some(run) = row.run() else {
            return (
                false,
                format!("{toast}: {check} is not a GitHub Actions run: re-run it where it runs"),
            );
        };
        let Some(repo) = Self::repo_of(ctx.state_dir, &key) else {
            return (false, format!("{toast}: which repo?"));
        };
        match self.writes.rerun_failed(&repo, run).landed() {
            Ok(_) => {
                log::action(&format!("{key}: run {run} of {check} runs again, by you"));
                let tried = Rerun {
                    at: clock::stamp(ctx.now),
                    by: "you".into(),
                    head: picture.head.clone(),
                    ok: true,
                    why: String::new(),
                };
                if let Err(why) = tried.put(ctx.conn, &key, check) {
                    log::action(&why.line);
                }
                (true, format!("{toast}: {check}'s failed jobs run again"))
            }
            Err(why) => (false, format!("{toast}: {check} not re-run: {why}")),
        }
    }

    fn brief(key: &PrKey) -> String {
        let (repo, number) = (key.repo(), key.number());
        format!(
            "PR Watch ran the red required check of {key} again and it is still red. Read the failed run's log, find why it \
             fails, make the smallest fix with a test, run the repo's tests and `git add` the files, then run `prw \
             check-staged {repo} {number}`. If it is not yours to settle (a secret, an outage, a flaky test), run `prw \
             check-call {repo} {number} \"<why>\"`."
        )
    }

    pub fn sessions(ctx: &mut Ctx) -> Result<(), Failure> {
        for key in PullRequest::open_keys(ctx)? {
            CheckSession { key: &key }.start(ctx)?;
        }
        Ok(())
    }

    fn start(ctx: &mut Ctx, key: &str, picture: &Picture) -> Result<String, Error> {
        let pr_key = key.parse::<PrKey>()?;
        let (repo, number) = (pr_key.repo(), pr_key.number());
        let git = GitCli::find().map_err(usage)?;
        let github = Github::find()?;
        let folder = Checkout::of(ctx.state_dir, &git, &github).run(ctx, &pr_key)?;
        let (number, text) = (number.to_string(), Self::brief(&pr_key));
        let job = Job {
            kind: Kind::Check,
            repo,
            pr: &number,
            ticket: &picture.ticket,
            folder: Some(folder),
            input: &text,
            short: false,
            pass: Pass::Full,
        };
        match Launcher::of(
            ctx.state_dir,
            &SessionHost::new(ctx.state_dir),
            &HostPrograms,
        )
        .start(&job)?
        {
            Started::Started(id) => Ok(format!("the check session {id} started")),
            Started::Has(id) => Ok(format!("{id} holds it already")),
        }
    }

    pub fn call(ctx: &mut Ctx, pr_key: &PrKey, why: &str) -> Result<String, Failure> {
        let key = pr_key.to_string();
        let pr = PullRequest::load(ctx, &key)?;
        if !pr.is_checking() {
            return Err(refused(format!(
                "no check job runs on {key}: it is {}",
                ctx.word(&pr.kept().state)
            )));
        }
        let kept = pr.into_kept();
        prw_sessions::called::Called { pr: &key, why }.keep(ctx)?;
        log::action(&format!("{key}: check: your call: {why}"));
        PullRequest::done(ctx, &key, "told_you", &kept.job)?;
        Ok(format!("{key}: your call: {why}\n"))
    }
}

pub struct CheckSession<'a> {
    pub key: &'a str,
}

impl CheckSession<'_> {
    fn start(&self, ctx: &mut Ctx) -> Result<(), Failure> {
        if let Some(said) = self.begin(ctx)? {
            log::action(&format!("{}: {}", self.key, said.unwrap_or_else(|why| why)));
        }
        Ok(())
    }

    fn begin(&self, ctx: &mut Ctx) -> Result<Option<Result<String, String>>, Failure> {
        let key = self.key;
        let Some(kept) = PullRequest::read(ctx, key)?
            .filter(PullRequest::is_checking)
            .map(PullRequest::into_kept)
        else {
            return Ok(None);
        };
        let picture = ctx.picture(key)?;
        if let Some(claim) =
            Owner::of(key, &picture.ticket, &picture.branch).held(ctx.conn, ctx.state_dir)
        {
            return Ok(Some(Err(format!("left alone: {claim}"))));
        }
        Ok(Some(match Checks::start(ctx, key, &picture) {
            Ok(said) => Ok(said),
            Err(why) => Err(format!("no check session ({}): {why}", kept.job)),
        }))
    }

    pub fn again(&self, ctx: &mut Ctx) -> (bool, String) {
        let key = self.key;
        let toast = key
            .parse::<PrKey>()
            .map_or(key.to_string(), |pr| pr.shown());
        if !ctx
            .picture(key)
            .is_ok_and(|picture| picture.check_flags.called)
        {
            return (
                false,
                format!("{toast}: no check session's call waits for you"),
            );
        }
        let moved = PullRequest::load(ctx, key)
            .and_then(|pr| pr.check_again(ctx, Who::You, "Try the fix again"))
            .and_then(|_| self.begin(ctx));
        match moved {
            Ok(Some(Ok(_))) => (true, format!("{toast}: the check session tries again")),
            Ok(Some(Err(why))) => (
                false,
                format!("{toast}: in Check failing, no session works: {why}"),
            ),
            Ok(None) => (false, format!("{toast}: not in Check failing")),
            Err(why) => (false, format!("{toast}: {}", why.line)),
        }
    }
}

#[cfg(test)]
#[path = "tests/checks.rs"]
mod tests;
