//! Check failing. Main's own checks are read before a check settles the PRs (a red base blames no PR); a required check
//! that is red runs again once at each head; still red at the next check, the check session starts in the PR's
//! worktree. Its words: `prw check-staged` (the fixes pushed like any fix) and `prw check-call` (your call).
//! Try the fix again (`again`) takes the check session's call back to Check failing and starts its session at once.
//! What was tried is kept for the card: each rerun (`prw_pr::rerun`, PR Watch's or yours) and the call (`prw_pr::call`).

use prw_core::check::Round;
use prw_core::config::Settings;
use prw_core::github::Github;
use prw_core::prkey::PrKey;
use prw_core::session::Kind;
use prw_core::settings::Repo;
use prw_core::statedir::StateDir;
use prw_core::table::Who;
use prw_core::wire::{refused, Failure};
use prw_core::{clock, keep, log};
use prw_pr::engine::{main_key, Ctx, MAIN_RED, RERUN};
use prw_pr::picture::Picture;
use prw_pr::pictures::Pictures;
use prw_pr::request::PullRequest;
use prw_pr::rerun::Rerun;
use prw_sessions::launch::{Launcher, Started};
use prw_sessions::options::Job;
use prw_sessions::owner::Owner;

use crate::Error;

const FAILED_ON_MAIN: &str =
    "[.check_runs[] | select(.conclusion == \"failure\" or .conclusion == \"timed_out\")] | length";

/// The red required checks: main's, the re-run and the check session.
pub struct Checks;

impl Checks {
    fn repo_of(state_dir: &StateDir, key: &str) -> Option<Repo> {
        key.parse::<PrKey>()
            .ok()
            .and_then(|pr| Settings::of(state_dir).repo(pr.repo()))
    }

    fn red(picture: &Picture) -> bool {
        picture.mine
            && !picture.draft
            && !picture.merged
            && !picture.closed
            && picture.checks.failing > 0
    }

    /// Before the check settles the PRs it read: for each base branch a PR of yours with a red required check is built on,
    /// whether the branch's own checks are red. Main's come from the check's own read of it (`prw_pr::mainred`), any other base
    /// is read once; no answer leaves what was known.
    pub(crate) fn main(round: &mut Round) {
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
                Self::base_red(&repo, &picture.base, &name)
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

    /// Whether a base branch other than main has failing checks: one read; None when it was not read.
    fn base_red(repo: &Repo, base: &str, name: &str) -> Option<bool> {
        let path = format!("repos/{}/commits/{base}/check-runs?per_page=100", repo.repo);
        match Github::find()
            .and_then(|github| github.read(repo, &["api", &path, "--jq", FAILED_ON_MAIN]))
        {
            Ok(out) => Some(out.trim().parse::<u64>().unwrap_or(0) > 0),
            Err(why) => {
                log::action(&format!("{name}: its checks were not read: {why}"));
                None
            }
        }
    }

    /// After the check settled: each red required check not yet run again at its head runs again, once.
    pub fn rerun(ctx: &mut Ctx) -> Result<(), Failure> {
        for key in PullRequest::open_keys(ctx)? {
            let picture = ctx.picture(&key)?;
            let Some(repo) = Self::repo_of(ctx.state_dir, &key)
                .filter(|_| Self::red(&picture) && picture.rerun_due && !picture.main_red)
            else {
                continue;
            };
            let listed = Github::find().and_then(|github| {
                let runs = github.failed_runs(&repo, &picture.head)?;
                Ok((github, runs))
            });
            let (github, runs) = match listed {
                Ok(found) => found,
                Err(why) => {
                    log::action(&format!("{key}: its failed runs were not listed: {why}"));
                    continue;
                }
            };
            let mut refused: Vec<(String, String)> = Vec::new();
            for id in &runs {
                match github.rerun_failed(&repo, id).landed() {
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

    /// Re-run on the row of the failing `check` of `pr`: `gh run rerun <run> --failed` for the check's Actions run, on a
    /// PR of yours. `(ok, message)` in the toast's words.
    pub fn press(ctx: &mut Ctx, pr: &PrKey, check: &str) -> (bool, String) {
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
        match Github::find().and_then(|github| github.rerun_failed(&repo, run).landed()) {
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

    /// The check session of each PR in Check failing: started once in the PR's worktree.
    pub fn sessions(ctx: &mut Ctx) -> Result<(), Failure> {
        for key in PullRequest::open_keys(ctx)? {
            CheckSession { key: &key }.start(ctx)?;
        }
        Ok(())
    }

    fn start(ctx: &mut Ctx, key: &str, picture: &Picture) -> Result<String, Error> {
        let pr_key = key.parse::<PrKey>()?;
        let (repo, number) = (pr_key.repo(), pr_key.number());
        let folder = prw_push::checkout::Checkout::run(ctx, ctx.state_dir, &pr_key)?;
        let (number, text) = (number.to_string(), Self::brief(&pr_key));
        let job = Job {
            kind: Kind::Check,
            repo,
            pr: &number,
            ticket: &picture.ticket,
            folder: Some(folder),
            input: &text,
            short: false,
        };
        match Launcher::of(ctx.state_dir).start(&job)? {
            Started::Started(id) => Ok(format!("the check session {id} started")),
            Started::Has(id) => Ok(format!("{id} holds it already")),
        }
    }

    /// `prw check-call <repo> <pr> <why>`: not the session's to settle. The PR is your call.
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

/// The check session of one PR.
pub struct CheckSession<'a> {
    pub key: &'a str,
}

impl CheckSession<'_> {
    /// It starts when the PR is in Check failing and no other session holds it.
    fn start(&self, ctx: &mut Ctx) -> Result<(), Failure> {
        if let Some(said) = self.begin(ctx)? {
            log::action(&format!("{}: {}", self.key, said.unwrap_or_else(|why| why)));
        }
        Ok(())
    }

    /// `None` when the PR is not in Check failing; else what came of the start: the session's words, or why none runs.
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

    /// Try the fix again on its call: the PR goes back to Check failing and the ended session is taken up again at
    /// once. `(ok, message)` in the toast's words; not ok when no session started.
    pub fn again(&self, ctx: &mut Ctx) -> (bool, String) {
        let key = self.key;
        let toast = key
            .parse::<PrKey>()
            .map_or(key.to_string(), |pr| pr.shown());
        if !ctx.picture(key).is_ok_and(|picture| picture.check_called) {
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
