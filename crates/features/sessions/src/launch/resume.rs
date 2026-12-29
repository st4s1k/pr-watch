use std::path::{Path, PathBuf};

use prw_core::cli::pick::Pick;
use prw_core::config::Settings;
use prw_core::session::Kind;
use prw_store::store;
use prw_types::prkey::PrKey;
use prw_types::{clock, SessionId};

use super::{Launcher, RunArgs, Started};
use crate::handover::Handover;
use crate::options::Job;
use crate::planhold::PlanHold;
use crate::record::{Claim, Record, Restarted};
use crate::sessionfolder::SessionFolder;
use crate::{Error, Session};

pub(super) struct Resumer<'a, 'b> {
    launcher: &'b Launcher<'a>,
}

impl<'a, 'b> Resumer<'a, 'b> {
    pub(super) fn of(launcher: &'b Launcher<'a>) -> Self {
        Self { launcher }
    }

    fn require_free_checkout(conn: &store::Db, session: &Record) -> Result<(), Error> {
        let place = Path::new(&session.folder);
        if session.kind.shares_folder() || session.folder.is_empty() || !place.join(".git").exists()
        {
            return Ok(());
        }
        let others = Record::live_that(
            conn,
            |one| {
                one.id != session.id && !one.kind.shares_folder() && Path::new(&one.folder) == place
            },
            |unread| !unread.kind.is_some_and(Kind::shares_folder),
        )?;
        others.into_iter().next().map_or(Ok(()), |other| {
            Err(Error::CheckoutTaken {
                by: other.id,
                folder: place.to_path_buf(),
                resumed: session.id.clone(),
            })
        })
    }

    pub(super) fn resume_with(
        &self,
        conn: &mut store::Db,
        id: &SessionId,
        input: &str,
    ) -> Result<SessionId, Error> {
        let state_dir = self.launcher.state_dir();
        let claude = self.launcher.claude();
        let notifier = self.launcher.notifier();
        SessionFolder::sweep(state_dir, conn);
        let session = Record::get(conn, id)?.ok_or_else(|| Error::NoSession(id.to_string()))?;
        if session.state != "ended" {
            return Err(Error::RunsAlready(id.to_string()));
        }
        if session.kind == Kind::Mine {
            return Err(Error::MineIsNoKind);
        }
        Self::require_free_checkout(conn, &session)?;
        let now = clock::now();
        if Handover::should_start_fresh_on_resume(conn, state_dir, &session, now) {
            let pick = Pick::for_state(state_dir, &Settings::of(state_dir), session.kind);
            let pick = if let (Some(claude), Some(notifier)) = (claude, notifier) {
                if self.launcher.by_hand {
                    Handover::before_start_by_hand(
                        conn,
                        state_dir,
                        pick,
                        session.kind,
                        now,
                        claude,
                        notifier,
                    )?
                } else {
                    Handover::before_start(
                        conn,
                        state_dir,
                        pick,
                        session.kind,
                        now,
                        claude,
                        notifier,
                    )?
                }
            } else {
                Handover::starts_on(conn, state_dir, pick, session.kind, now)
            };
            let words = Handover::resume_prompt(&session, input);
            return self.start_fresh_on(conn, &session, &pick, &words);
        }
        if let Some(target) =
            Handover::resume_cli(conn, state_dir, &session, now, claude, notifier)?
        {
            let prompt = Handover::resume_prompt(&session, input);
            return self.continue_from(conn, &session, &target, &prompt);
        }
        if let Some(why) = PlanHold::refused(conn, session.cli)? {
            return Err(Error::Held(why.into()));
        }
        let input = if input.is_empty() {
            session.first_or("")
        } else {
            input
        };
        let program = session.cli.program()?;
        let resolved = Pick::of(&Settings::of(state_dir), session.kind);
        let mut pick = if resolved.cli == session.cli {
            resolved
        } else {
            Pick::plain(session.cli)
        };
        if !session.cli_model.is_empty() || !session.cli_effort.is_empty() {
            pick.model.clone_from(&session.cli_model);
            pick.effort.clone_from(&session.cli_effort);
        }
        pick.why.clone_from(&session.cli_why);
        if Record::restart(conn, id, now)? == Restarted::RunsAlready {
            return Err(Error::RunsAlready(id.to_string()));
        }
        Self::with_job_again(&session, input, |job| {
            let args = RunArgs {
                job,
                session: &session,
                program: &program,
                resume: true,
                pick: &pick,
            };
            self.launcher.go(conn, &args)
        })?;
        Ok(id.clone())
    }

    fn start_fresh_on(
        &self,
        conn: &mut store::Db,
        prior: &Record,
        pick: &Pick,
        input: &str,
    ) -> Result<SessionId, Error> {
        Self::with_job_again(prior, input, |job| {
            let wanted = Launcher::wanted_record(job, None, None, pick)?;
            self.launch_claimed(conn, job, &wanted, pick, None)
        })
    }

    pub(super) fn resume_or_handover(
        &self,
        conn: &mut store::Db,
        job: &Job<'_>,
        wanted: &Record,
    ) -> Result<Option<Started>, Error> {
        if let Some(held) = Record::holding(conn, &wanted.pr, &wanted.key, wanted.kind)?
            .into_iter()
            .next()
        {
            return Ok(Some(Started::Has(held.id)));
        }
        let Some(prior) = Record::resumable(conn, &wanted.pr, &wanted.key, wanted.kind)? else {
            return Ok(None);
        };
        let Some(target) = Handover::resume_cli(
            conn,
            self.launcher.state_dir(),
            &prior,
            clock::now(),
            self.launcher.claude(),
            self.launcher.notifier(),
        )?
        else {
            return Ok(None);
        };
        let prompt = Handover::resume_prompt(&prior, job.input);
        let folder = job
            .folder
            .clone()
            .or_else(|| (!prior.folder.is_empty()).then(|| PathBuf::from(&prior.folder)));
        let next_job = Job {
            folder,
            input: &prompt,
            model: None,
            ..job.clone()
        };
        let id = self.continue_job(conn, &prior, &next_job, &target)?;
        Ok(Some(Started::Started(id)))
    }

    pub(super) fn continue_from(
        &self,
        conn: &mut store::Db,
        prior: &Record,
        target: &Pick,
        input: &str,
    ) -> Result<SessionId, Error> {
        Self::with_job_again(prior, input, |job| {
            self.continue_job(conn, prior, job, target)
        })
    }

    fn continue_job(
        &self,
        conn: &mut store::Db,
        prior: &Record,
        job: &Job<'_>,
        target: &Pick,
    ) -> Result<SessionId, Error> {
        let cli = target.cli;
        let pick = Pick {
            why: if target.why.is_empty() {
                format!(
                    "{}: {} reached its usage limit",
                    cli.name(),
                    prior.cli.name()
                )
            } else {
                target.why.clone()
            },
            ..target.clone()
        };
        let named = format!("{}-{}", prior.id, cli.word());
        let mut wanted = Launcher::wanted_record(job, None, Some(&named), &pick)?;
        wanted.continued_from = Some(prior.id.clone());
        wanted.restarted = prior.restarted;
        self.launch_claimed(conn, job, &wanted, &pick, Some(&prior.id))
    }

    fn launch_claimed(
        &self,
        conn: &mut store::Db,
        job: &Job<'_>,
        wanted: &Record,
        pick: &Pick,
        continued_from: Option<&SessionId>,
    ) -> Result<SessionId, Error> {
        let (id, resume, placed) = match Record::claim(conn, wanted, false)? {
            Claim::Has(id) => {
                if let Some(prior_id) = continued_from {
                    let held = Record::get(conn, &id)?;
                    if held.as_ref().and_then(|one| one.continued_from.as_ref()) == Some(prior_id) {
                        return Ok(id);
                    }
                    return Err(Error::Stored(format!("{id} holds its place")));
                }
                return Ok(id);
            }
            Claim::Placed(id) => (id, false, true),
            Claim::Resumed(id) => (id, true, false),
        };
        let session = Record::get(conn, &id)?.ok_or_else(|| Error::NotKept(id.to_string()))?;
        let program = match session.cli.program() {
            Ok(program) => program,
            Err(why) => {
                if placed {
                    if let Err(remove_err) = Record::remove(conn, &session.id) {
                        tracing::warn!(session = %session.id, why = %remove_err, "could not remove placed session after program error");
                    }
                } else if let Err(state_err) = Record::set_state(conn, &session.id, Session::Ended)
                {
                    tracing::warn!(session = %session.id, why = %state_err, "could not mark session ended after program error");
                }
                return Err(why.into());
            }
        };
        let args = RunArgs {
            job,
            session: &session,
            program: &program,
            resume,
            pick,
        };
        if let Err(why) = self.launcher.go(conn, &args) {
            if placed {
                if let Err(remove_err) = Record::remove(conn, &session.id) {
                    tracing::warn!(session = %session.id, why = %remove_err, "could not remove placed session after launch error");
                }
            }
            return Err(why);
        }
        Ok(id)
    }

    fn with_job_again<T>(session: &Record, input: &str, run: impl FnOnce(&Job<'_>) -> T) -> T {
        let pr = session
            .pr
            .parse::<PrKey>()
            .map_or(String::new(), |pr| pr.number().to_string());
        let key = session.key.to_string();
        let job = Self::job_again(session, &pr, &key, input);
        run(&job)
    }

    pub(super) fn job_again<'c>(
        session: &'c Record,
        pr: &'c str,
        ticket: &'c str,
        input: &'c str,
    ) -> Job<'c> {
        Job {
            kind: session.kind,
            repo: session.repo(),
            pr,
            ticket,
            folder: Some(session.folder.clone())
                .filter(|folder| !folder.is_empty())
                .map(PathBuf::from),
            input,
            short: false,
            pass: session.pass,
            model: None,
        }
    }
}
