use prw_core::cli::provider::Provider;
use prw_core::config::Settings;
use prw_core::git::Git;
use prw_core::githost::{GitHost, Wrote};
use prw_core::log;
use prw_core::notifier::Notifier;
use prw_core::programs::Programs;
use prw_core::session::Kind;
use prw_core::sessions::Sessions;
use prw_core::table::Who;
use prw_core::ticketboard::TicketBoard;
use prw_core::HostError;
use prw_pr::engine::{main_key, Ctx, MAIN_RED, RERUN};
use prw_pr::lane::CtxLane;
use prw_pr::picture::Picture;
use prw_pr::pictures::Pictures;
use prw_pr::request::PullRequest;
use prw_pr::rerun::Rerun;
use prw_push::checkout::Checkout;
use prw_sessions::launch::{Launcher, Started};
use prw_sessions::options::{Job, Pass};
use prw_sessions::owner::Owner;
use prw_sessions::record::Record;
use prw_sessions::SessionKey;
use prw_store::check::Round;
use prw_store::keep;
use prw_store::prjob::PrWork;
use prw_types::clock;
use prw_types::failure::{refused, usage, Failure};
use prw_types::prkey::PrKey;
use prw_types::settings::Repo;
use prw_types::statedir::StateDir;

use crate::Error;

pub struct CheckParts<'a> {
    pub git: Option<&'a dyn Git>,
    pub branches: Option<&'a dyn GitHost>,
    pub sessions: &'a dyn Sessions,
    pub programs: &'a dyn Programs,
    pub claude: &'a dyn Provider,
    pub notifier: &'a dyn Notifier,
    pub jira: Option<&'a dyn TicketBoard>,
}

pub struct Rerunning {
    key: String,
    toast: String,
    check: String,
    run: String,
    repo: Repo,
    head: String,
}

pub struct Checks<'a> {
    reads: &'a dyn GitHost,
    writes: &'a dyn GitHost,
}

impl<'a> Checks<'a> {
    pub fn of(reads: &'a dyn GitHost, writes: &'a dyn GitHost) -> Checks<'a> {
        Checks { reads, writes }
    }

    fn repo_of(state_dir: &StateDir, key: &str) -> Option<Repo> {
        key.parse::<PrKey>()
            .ok()
            .and_then(|pr| pr.repo_name())
            .and_then(|name| Settings::of(state_dir).repo(&name))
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
                prw_pr::mainred::Main::of(repo.name.as_str()).red(conn)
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
        for key in PullRequest::free_keys(ctx)? {
            let picture = ctx.picture(&key)?;
            let Some(repo) = Self::repo_of(ctx.state_dir, &key).filter(|_| {
                Self::red(&picture)
                    && picture.check_flags.rerun_due
                    && !picture.check_flags.main_red
            }) else {
                continue;
            };
            let Some(head) = &picture.head else {
                continue;
            };
            let runs = match self.reads.failed_runs(&repo, head) {
                Ok(runs) => runs,
                Err(why) => {
                    log::action(&format!("{key}: its failed runs were not listed: {why}"));
                    continue;
                }
            };
            let mut refused: Vec<(String, String)> = Vec::new();
            let mut missed: Vec<String> = Vec::new();
            for id in &runs {
                match self.writes.rerun_failed(&repo, id) {
                    Wrote::Done(_) | Wrote::Already => {
                        log::action(&format!("{key}: run {id} runs again"));
                    }
                    Wrote::Refused(why) => {
                        log::action(&format!("{key}: run {id} was not run again: {why}"));
                        refused.push((id.clone(), why.to_string()));
                    }
                    Wrote::Unsure(why) | Wrote::Unreached(why) => {
                        log::action(&format!("{key}: run {id} was not run again: {why}"));
                        missed.push(id.clone());
                    }
                }
            }
            for row in &picture.checks.rows {
                let Some(run) = row
                    .run()
                    .filter(|run| runs.iter().any(|id| id == run))
                    .filter(|run| !missed.iter().any(|id| id == run))
                else {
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
                    head: picture.head_str().to_string(),
                    ok: why.is_empty(),
                    why,
                };
                tried.put(ctx.conn, &key, &row.name)?;
            }
            if missed.is_empty() {
                keep::Keep::on(ctx.conn).note_put(RERUN, &key, picture.head_str())?;
            }
        }
        Ok(())
    }

    pub fn press(
        ctx: &mut Ctx,
        pr: &PrKey,
        check: &str,
        reads: Option<&dyn GitHost>,
        writes: Result<&dyn GitHost, &str>,
    ) -> (bool, String) {
        match Self::hosted(pr, check, reads, writes) {
            Ok(checks) => checks.rerun_one(ctx, pr, check),
            Err(said) => said,
        }
    }

    pub fn hosted<'h>(
        pr: &PrKey,
        check: &str,
        reads: Option<&'h dyn GitHost>,
        writes: Result<&'h dyn GitHost, &str>,
    ) -> Result<Checks<'h>, (bool, String)> {
        match (reads, writes) {
            (Some(reads), Ok(writes)) => Ok(Checks::of(reads, writes)),
            (_, Err(why)) => Err((false, format!("{}: {check} not re-run: {why}", pr.shown()))),
            (None, Ok(_)) => Err((
                false,
                format!(
                    "{}: {check} not re-run: GitHub is not available",
                    pr.shown()
                ),
            )),
        }
    }

    fn rerun_one(&self, ctx: &mut Ctx, pr: &PrKey, check: &str) -> (bool, String) {
        let plan = match Self::rerun_plan(ctx, pr, check) {
            Ok(plan) => plan,
            Err(said) => return said,
        };
        let outcome = self.rerun_call(&plan);
        Self::rerun_keep(ctx, &plan, outcome)
    }

    pub fn rerun_plan(ctx: &Ctx, pr: &PrKey, check: &str) -> Result<Rerunning, (bool, String)> {
        let (key, toast) = (pr.to_string(), pr.shown());
        let picture = match ctx.picture(&key) {
            Ok(picture) if picture.mine && Self::red(&picture) => picture,
            _ => {
                return Err((
                    false,
                    format!("{toast} is not one of your PRs with a red check"),
                ))
            }
        };
        let Some(row) = picture.checks.rows.iter().find(|row| row.name == check) else {
            return Err((
                false,
                format!(
                    "{toast}: {} does not fail now",
                    if check.is_empty() {
                        "which check?"
                    } else {
                        check
                    }
                ),
            ));
        };
        let Some(run) = row.run() else {
            return Err((
                false,
                format!("{toast}: {check} is not a GitHub Actions run: re-run it where it runs"),
            ));
        };
        let Some(repo) = Self::repo_of(ctx.state_dir, &key) else {
            return Err((false, format!("{toast}: which repo?")));
        };
        Ok(Rerunning {
            key,
            toast,
            check: check.to_string(),
            run: run.to_string(),
            repo,
            head: picture.head_str().to_string(),
        })
    }

    pub fn rerun_call(&self, plan: &Rerunning) -> Result<(), HostError> {
        let landed = self.writes.rerun_failed(&plan.repo, &plan.run).landed();
        landed.map(|_| ())
    }

    pub fn rerun_keep(
        ctx: &mut Ctx,
        plan: &Rerunning,
        outcome: Result<(), HostError>,
    ) -> (bool, String) {
        let Rerunning {
            key,
            toast,
            check,
            run,
            head,
            ..
        } = plan;
        match outcome {
            Ok(()) => {
                log::action(&format!("{key}: run {run} of {check} runs again, by you"));
                let tried = Rerun {
                    at: clock::stamp(ctx.now),
                    by: "you".into(),
                    head: head.clone(),
                    ok: true,
                    why: String::new(),
                };
                if let Err(why) = tried.put(ctx.conn, key, check) {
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
             fails, make the smallest fix with a test, run the repo's tests and `git add` the files, then run `ticket-workflow \
             check-staged {repo} {number}`. If it is not yours to settle (a secret, an outage, a flaky test), run `ticket-workflow \
             check-call {repo} {number} \"<why>\"`."
        )
    }

    pub fn sessions(ctx: &mut Ctx, parts: &CheckParts) -> Result<(), Failure> {
        for key in PullRequest::free_keys(ctx)? {
            CheckSession { key: &key }.start(ctx, parts)?;
        }
        Ok(())
    }

    fn start(
        ctx: &mut Ctx,
        key: &str,
        picture: &Picture,
        parts: &CheckParts,
    ) -> Result<String, Error> {
        let pr_key = key.parse::<PrKey>()?;
        let (repo, number) = (pr_key.repo(), pr_key.number());
        let git = parts.git.ok_or_else(|| usage("git is not installed"))?;
        let branches = parts
            .branches
            .ok_or_else(|| usage("GitHub is not configured"))?;
        let folder = Checkout::of(ctx.state_dir, git, branches).run(ctx, &pr_key)?;
        let (number, text) = (number.to_string(), Self::brief(&pr_key));
        let job = Job {
            kind: Kind::Check,
            repo,
            pr: &number,
            ticket: picture
                .ticket
                .as_ref()
                .map_or("", prw_types::TicketKey::as_str),
            folder: Some(folder),
            input: &text,
            short: false,
            pass: Pass::Full,
            model: None,
        };
        match Launcher::of(
            ctx.state_dir,
            parts.sessions,
            parts.programs,
            parts.claude,
            parts.notifier,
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
    fn start(&self, ctx: &mut Ctx, parts: &CheckParts) -> Result<(), Failure> {
        let key = self.key;
        if !ctx.reg.hands_over() {
            return self.one(ctx, parts);
        }
        if !PullRequest::read(ctx, key)?.is_some_and(|pr| pr.is_checking()) {
            return Ok(());
        }
        if let Some(claim) = self.claim(ctx, parts)? {
            log::action(&format!("{key}: {claim}"));
            return Ok(());
        }
        let held =
            Record::holding(ctx.conn, key, &SessionKey::Empty, Kind::Check).map_err(usage)?;
        if let Some(session) = held.first() {
            log::action(&format!("{key}: {} holds it already", session.id));
        } else {
            PullRequest::handed_over(ctx, key, PrWork::Check);
        }
        Ok(())
    }

    pub fn one(&self, ctx: &mut Ctx, parts: &CheckParts) -> Result<(), Failure> {
        if let Some(said) = self.begin(ctx, parts)? {
            log::action(&format!("{}: {}", self.key, said.unwrap_or_else(|why| why)));
        }
        Ok(())
    }

    fn claim(&self, ctx: &Ctx, parts: &CheckParts) -> Result<Option<String>, Failure> {
        let picture = ctx.picture(self.key)?;
        let owner = Owner::of(
            self.key,
            picture.ticket.as_ref(),
            &picture.branch,
            parts.git,
        );
        Ok(owner
            .held(ctx.conn, ctx.state_dir)
            .map(|claim| format!("left alone: {claim}")))
    }

    pub fn begin(
        &self,
        ctx: &mut Ctx,
        parts: &CheckParts,
    ) -> Result<Option<Result<String, String>>, Failure> {
        let key = self.key;
        let Some(kept) = PullRequest::read(ctx, key)?
            .filter(PullRequest::is_checking)
            .map(PullRequest::into_kept)
        else {
            return Ok(None);
        };
        if let Some(claim) = self.claim(ctx, parts)? {
            return Ok(Some(Err(claim)));
        }
        let picture = ctx.picture(key)?;
        Ok(Some(match Checks::start(ctx, key, &picture, parts) {
            Ok(said) => Ok(said),
            Err(why) => Err(format!("no check session ({}): {why}", kept.job)),
        }))
    }

    pub fn begin_in(
        &self,
        lane: &impl CtxLane,
        parts: &CheckParts,
    ) -> Result<Option<Result<String, String>>, Failure> {
        lane.read(|ctx| self.begin(ctx, parts))?
    }

    fn tried_again(ctx: &mut Ctx, key: &str) -> Result<bool, Failure> {
        if !ctx
            .picture(key)
            .is_ok_and(|picture| picture.check_flags.called)
        {
            return Ok(false);
        }
        let pr = PullRequest::load(ctx, key)?;
        pr.check_again(ctx, Who::You, "Try the fix again")?;
        Ok(true)
    }

    pub fn again_in(&self, lane: &impl CtxLane, parts: &CheckParts) -> (bool, String) {
        let key = self.key;
        let toast = key
            .parse::<PrKey>()
            .map_or(key.to_string(), |pr| pr.shown());
        let own = key.to_string();
        let moved = lane
            .write(move |ctx| Self::tried_again(ctx, &own))
            .and_then(|moved| moved);
        let moved = match moved {
            Ok(false) => {
                return (
                    false,
                    format!("{toast}: no check session's call waits for you"),
                )
            }
            Ok(true) => self.begin_in(lane, parts),
            Err(why) => Err(why),
        };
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
