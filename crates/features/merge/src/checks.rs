use prw_core::config::Settings;
use prw_core::githost::GitHost;
use prw_core::log;
use prw_core::session::Kind;
use prw_core::table::Who;
use prw_core::HostError;
use prw_pr::engine::{main_key, Ctx, PrGate};
use prw_pr::lane::CtxLane;
use prw_pr::picture::Picture;
use prw_pr::pictures::Pictures;
use prw_pr::pr::Pr;
use prw_pr::readat::ReadAt;
use prw_pr::request::PullRequest;
use prw_push::checkout::Checkout;
use prw_sessions::handover::Handover;
use prw_sessions::launch::{Launcher, Started};
use prw_sessions::options::{Job, Pass};
use prw_sessions::owner::Owner;
use prw_sessions::record::Record;
use prw_sessions::SessionKey;
use prw_store::check::Round;
use prw_store::shell::{Shell, ShellError};
use prw_types::failure::{refused, usage, Failure};
use prw_types::prkey::PrKey;
use prw_types::settings::Repo;
use prw_types::statedir::StateDir;

use crate::parts::MergeParts;
use crate::rules::checks::{
    CheckSessionAction, ChecksRule, RerunOutcome, RerunPlanSnap, RerunSnap, SessionStartSnap,
};
use crate::Error;

pub struct Rerunning {
    plan: RerunPlanSnap,
    repo: Repo,
}

pub struct Checks<'a> {
    host: &'a dyn GitHost,
}

impl<'a> Checks<'a> {
    pub fn of(host: &'a dyn GitHost) -> Checks<'a> {
        Checks { host }
    }

    fn repo_of(state_dir: &StateDir, key: &str) -> Option<Repo> {
        key.parse::<PrKey>()
            .ok()
            .and_then(|pr| pr.repo_name())
            .and_then(|name| Settings::of(state_dir).repo(&name))
    }

    pub(crate) fn main(&self, round: &mut Round) {
        let (state_dir, conn, reg, now) =
            (round.state_dir, &mut *round.conn, round.registry, round.now);
        let mut seen: Vec<String> = Vec::new();
        for picture in Pictures::found(round.found)
            .iter()
            .filter(|picture| ChecksRule::red(picture))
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
            let decision = ChecksRule::decide_main(&name, blocked);
            if !decision.changes.is_empty() {
                let shell = Shell { reg, now };
                if let Err(why) = shell
                    .apply_changes(conn, &decision.changes)
                    .map_err(ShellError::into_failure)
                {
                    log::action(&why.line);
                }
            }
        }
    }

    fn base_red(&self, repo: &Repo, base: &str, name: &str) -> Option<bool> {
        match self.host.failed_checks(repo, base) {
            Ok(failed) => Some(failed > 0),
            Err(why) => {
                log::action(&format!("{name}: its checks were not read: {why}"));
                None
            }
        }
    }

    pub fn rerun(&self, ctx: &mut Ctx) -> Result<(), Failure> {
        let keys = PullRequest::free_keys(ctx)?;
        PullRequest::each(ctx, &keys, |ctx, key| self.rerun_one(ctx, key))
    }

    fn rerun_one(&self, ctx: &mut Ctx, key: &str) -> Result<(), Failure> {
        let picture = ctx.shared_picture(key)?;
        let Some(repo) = Self::repo_of(ctx.state_dir, key).filter(|_| {
            ChecksRule::red(&picture)
                && picture.check_flags.rerun_due
                && !picture.check_flags.main_red
        }) else {
            return Ok(());
        };
        let Some(head) = picture.head.clone() else {
            return Ok(());
        };
        ctx.conn.end_read();
        if PullRequest::read(ctx, key)?.is_none_or(|pr| pr.kept().parked) {
            return Ok(());
        }
        let picture = ctx.fresh_picture(key)?;
        if !ChecksRule::red(&picture)
            || !picture.check_flags.rerun_due
            || picture.check_flags.main_red
        {
            return Ok(());
        }
        let runs = match self.host.failed_runs(&repo, &head) {
            Ok(runs) => runs,
            Err(why) if ChecksRule::refused_list(&why) => {
                log::action(&format!(
                    "{key}: GitHub refused the list of its failed runs, so the check is not run again: {why}"
                ));
                Vec::new()
            }
            Err(why) => {
                log::action(&format!("{key}: its failed runs were not listed: {why}"));
                return Ok(());
            }
        };
        let mut outcomes: Vec<RerunOutcome> = Vec::new();
        for id in &runs {
            let wrote = self.host.rerun_failed(&repo, id);
            let outcome = ChecksRule::classify_rerun(id, &wrote);
            if outcome.ok {
                log::action(&format!("{key}: run {id} runs again"));
            } else {
                log::action(&format!(
                    "{key}: run {id} was not run again: {}",
                    outcome.why
                ));
            }
            outcomes.push(outcome);
        }
        let Some(read) = ReadAt::of(
            Some(head),
            0,
            RerunSnap {
                key: key.to_string(),
                picture,
            },
        ) else {
            return Ok(());
        };
        let decision = ChecksRule::decide_rerun(&read, &runs, &outcomes, ctx.now);
        Shell {
            reg: ctx.reg,
            now: ctx.now,
        }
        .apply_changes(ctx.conn, &decision.changes)
        .map_err(ShellError::into_failure)?;
        Ok(())
    }

    pub fn hosted<'h>(
        pr: &PrKey,
        check: &str,
        host: Result<&'h dyn GitHost, &str>,
    ) -> Result<Checks<'h>, (bool, String)> {
        match host {
            Ok(host) => Ok(Checks::of(host)),
            Err(why) => Err((false, format!("{}: {check} not re-run: {why}", pr.shown()))),
        }
    }

    pub fn rerun_plan(ctx: &Ctx, pr: &PrKey, check: &str) -> Result<Rerunning, (bool, String)> {
        let (key, toast) = (pr.to_string(), pr.shown());
        let picture = ctx.picture(&key).ok();
        let repo = Self::repo_of(ctx.state_dir, &key);
        let plan = ChecksRule::rerun_plan(picture.as_ref(), &key, &toast, check, repo.is_some())?;
        Ok(Rerunning {
            plan,
            repo: repo.ok_or_else(|| (false, format!("{toast}: which repo?")))?,
        })
    }

    pub fn rerun_call(&self, running: &Rerunning) -> Result<(), HostError> {
        let landed = self
            .host
            .rerun_failed(&running.repo, &running.plan.run)
            .landed();
        landed.map(|_| ())
    }

    pub fn rerun_keep(
        ctx: &mut Ctx,
        running: &Rerunning,
        outcome: Result<(), HostError>,
    ) -> (bool, String) {
        if outcome.is_ok() {
            log::action(&format!(
                "{}: run {} of {} runs again, by you",
                running.plan.key, running.plan.run, running.plan.check
            ));
        }
        let (decision, result) = ChecksRule::decide_rerun_keep(&running.plan, outcome, ctx.now);
        if !decision.changes.is_empty() {
            let shell = Shell {
                reg: ctx.reg,
                now: ctx.now,
            };
            if let Err(why) = shell
                .apply_changes(ctx.conn, &decision.changes)
                .map_err(ShellError::into_failure)
            {
                log::action(&why.line);
            }
        }
        result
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

    pub fn sessions(ctx: &mut Ctx, parts: &MergeParts) -> Result<(), Failure> {
        let keys = PullRequest::free_keys(ctx)?;
        PullRequest::each(ctx, &keys, |ctx, key| {
            CheckSession { key }.start(ctx, Some(parts))
        })
    }

    fn start_as(
        ctx: &mut Ctx,
        key: &str,
        picture: &Picture,
        parts: Option<&MergeParts>,
        by_hand: bool,
    ) -> Result<String, Error> {
        let pr_key = key.parse::<PrKey>()?;
        let (repo, number) = (pr_key.repo(), pr_key.number());
        let parts = parts.ok_or_else(|| usage("GitHub is not configured"))?;
        let git = parts.git.ok_or_else(|| usage("git is not installed"))?;
        let folder = Checkout::of(ctx.state_dir, git, parts.host).run(ctx, &pr_key)?;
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
        let launcher = Launcher::of(
            ctx.state_dir,
            parts.sessions,
            parts.programs,
            parts.claude,
            parts.notifier,
        );
        let launcher = if by_hand {
            launcher.by_hand()
        } else {
            launcher
        };
        match launcher.start(&job)? {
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
    fn start(&self, ctx: &mut Ctx, parts: Option<&MergeParts>) -> Result<(), Failure> {
        let key = self.key;
        let Some(mut pr) = PullRequest::read(ctx, key)? else {
            return Ok(());
        };
        if pr.is_waiting_for_gate()
            && pr.gate(ctx)?.and_then(|gate| gate.resume_state()) == Some(Pr::CheckFailing)
        {
            let Some(parts_ref) = parts else {
                return Ok(());
            };
            match Handover::gate_for(
                ctx.conn,
                ctx.state_dir,
                Kind::Check,
                ctx.now,
                parts_ref.claude,
                parts_ref.notifier,
            ) {
                Ok(Some(still_held)) => {
                    let gate = PrGate {
                        resume_to: Pr::CheckFailing.id().to_string(),
                        limit: still_held.limit.to_string(),
                        until: still_held.until,
                    };
                    PrGate::keep(ctx.conn, key, &gate)?;
                    return Ok(());
                }
                Ok(None) => {
                    let picture = ctx.picture(key)?;
                    let still_failing = picture.checks.failing > 0
                        && !picture.check_flags.main_red
                        && !picture.merged
                        && !picture.closed;
                    if !still_failing {
                        if let Some(next) = pr.moved_by(&picture) {
                            pr.enter(ctx, next, Who::App, "usage gate reopened")?;
                        }
                        return Ok(());
                    }
                    pr.enter(ctx, Pr::CheckFailing, Who::App, "usage gate reopened")?;
                    let Some(reloaded) = PullRequest::read(ctx, key)? else {
                        return Ok(());
                    };
                    pr = reloaded;
                }
                Err(why) => {
                    log::action(&format!("{key}: gate check failed: {why}"));
                    return Ok(());
                }
            }
        }
        let pr_state = pr.state();
        let hands_over = ctx.reg.hands_over();
        let claim = if hands_over && pr.is_checking() {
            self.claim(ctx, parts)?
        } else {
            None
        };
        let held_by = if hands_over && pr.is_checking() && claim.is_none() {
            Record::holding(ctx.conn, key, &SessionKey::Empty, Kind::Check)?
                .first()
                .map(|s| s.id.to_string())
        } else {
            None
        };
        let decision = ChecksRule::decide_session_start(&SessionStartSnap {
            key: key.to_string(),
            pr_state,
            hands_over,
            claim,
            held_by,
        });
        match decision.actions.into_iter().next() {
            Some(CheckSessionAction::StartLocal) => self.one(ctx, parts),
            Some(CheckSessionAction::Log(line)) => {
                log::action(&line);
                Ok(())
            }
            Some(CheckSessionAction::HandOver(work)) => {
                PullRequest::handed_over(ctx, key, work);
                Ok(())
            }
            None => Ok(()),
        }
    }

    pub fn one(&self, ctx: &mut Ctx, parts: Option<&MergeParts>) -> Result<(), Failure> {
        if let Some(said) = self.begin(ctx, parts)? {
            log::action(&format!("{}: {}", self.key, said.unwrap_or_else(|why| why)));
        }
        Ok(())
    }

    fn claim(&self, ctx: &Ctx, parts: Option<&MergeParts>) -> Result<Option<String>, Failure> {
        let picture = ctx.picture(self.key)?;
        let owner = Owner::of(
            self.key,
            picture.ticket.as_ref(),
            &picture.branch,
            parts.and_then(|parts| parts.git),
        );
        Ok(owner
            .held(ctx.conn, ctx.state_dir)?
            .map(|claim| format!("left alone: {claim}")))
    }

    pub fn begin(
        &self,
        ctx: &mut Ctx,
        parts: Option<&MergeParts>,
    ) -> Result<Option<Result<String, String>>, Failure> {
        self.begin_as(ctx, parts, false)
    }

    pub fn begin_as(
        &self,
        ctx: &mut Ctx,
        parts: Option<&MergeParts>,
        by_hand: bool,
    ) -> Result<Option<Result<String, String>>, Failure> {
        self.begin_as_in(&prw_pr::lane::DirectCtx::on(ctx), parts, by_hand)
    }

    pub fn begin_in(
        &self,
        lane: &impl CtxLane,
        parts: Option<&MergeParts>,
    ) -> Result<Option<Result<String, String>>, Failure> {
        self.begin_as_in(lane, parts, false)
    }

    pub fn begin_as_in(
        &self,
        lane: &impl CtxLane,
        parts: Option<&MergeParts>,
        by_hand: bool,
    ) -> Result<Option<Result<String, String>>, Failure> {
        enum CheckStart {
            Missing,
            Done(Result<String, String>),
            GateHold {
                limit: &'static str,
                until: i64,
                now: i64,
            },
        }
        let key = self.key;
        let outcome = lane.read(|ctx| -> Result<CheckStart, Failure> {
            let Some(pr) = PullRequest::read(ctx, key)?.filter(PullRequest::is_checking) else {
                return Ok(CheckStart::Missing);
            };
            let job_id = pr.kept().job.clone();
            if let Some(claim) = self.claim(ctx, parts)? {
                return Ok(CheckStart::Done(Err(claim)));
            }
            let picture = ctx.picture(key)?;
            Ok(match Checks::start_as(ctx, key, &picture, parts, by_hand) {
                Ok(said) => CheckStart::Done(Ok(said)),
                Err(why) => {
                    if !by_hand {
                        if let Some(held) = why.gate_hold() {
                            return Ok(CheckStart::GateHold {
                                limit: held.limit,
                                until: held.until,
                                now: ctx.now,
                            });
                        }
                    }
                    CheckStart::Done(Err(format!("no check session ({job_id}): {why}")))
                }
            })
        })??;
        match outcome {
            CheckStart::Missing => Ok(None),
            CheckStart::Done(result) => Ok(Some(result)),
            CheckStart::GateHold { limit, until, now } => {
                let own = key.to_string();
                lane.write(move |ctx| {
                    if let Some(pr) = PullRequest::read(ctx, &own)?.filter(PullRequest::is_checking)
                    {
                        pr.hold_for_gate(ctx, Pr::CheckFailing, limit, until)?;
                    }
                    Ok::<_, Failure>(())
                })??;
                Ok(Some(Ok(PrGate::row_words(until, now))))
            }
        }
    }

    fn tried_again(ctx: &mut Ctx, key: &str) -> Result<bool, Failure> {
        let called = ctx
            .picture(key)
            .is_ok_and(|picture| picture.check_flags.called);
        let pr = PullRequest::load(ctx, key)?;
        if pr.is_waiting_for_gate()
            && pr.gate(ctx)?.and_then(|gate| gate.resume_state()) == Some(Pr::CheckFailing)
        {
            pr.enter(ctx, Pr::CheckFailing, Who::You, "Try the fix again")?;
            return Ok(true);
        }
        let decision =
            ChecksRule::decide_try_again(key, pr.state(), pr.version(), called, ctx.table()?);
        if decision.changes.is_empty() {
            return Ok(false);
        }
        Shell {
            reg: ctx.reg,
            now: ctx.now,
        }
        .commit(ctx.conn, &decision.changes)
        .map_err(ShellError::into_failure)
    }

    pub fn again_in(&self, lane: &impl CtxLane, parts: Option<&MergeParts>) -> (bool, String) {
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
            Ok(true) => self.begin_as_in(lane, parts, true),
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
