use crate::Error;
#[cfg(test)]
use prw_core::cli::launch::Launch;
use prw_core::cli::models::Models;
use prw_core::cli::pick::Pick;
use prw_core::cli::Cli;
use prw_core::config::Settings;
use std::path::{Path, PathBuf};
use std::time::Duration;

use prw_core::cli::provider::Provider;
use prw_core::log;
use prw_core::notifier::Notifier;
use prw_core::programs::Programs;
use prw_core::session::{env, start, Life};
use prw_core::sessions::Sessions;
use prw_store::fable::Fable;
use prw_store::store;
use prw_types::prkey::PrKey;
use prw_types::statedir::StateDir;
#[cfg(test)]
use prw_types::ticketkey::TicketKey;
use prw_types::{clock, ConversationId, SessionId};
#[cfg(test)]
use serde_json::{json, Value};

use prw_core::session::Kind;

use crate::allowed::Allowed;
use crate::commandline::CommandLine;
use crate::end::End;
use crate::handover::Handover;
use crate::keys::Keys;
use crate::modelnote::ModelNote;
use crate::options::{Job, Options};
use crate::record::{Claim, Record, Restarted};
use crate::sessionenv::SessionEnv;
use crate::sessionfolder::SessionFolder;
use crate::skillcheck;
use crate::watchlog::WatchLog;
use crate::Session;

struct StartAs<'a> {
    resumes: bool,
    from: Option<&'a ConversationId>,
    own: Option<&'a SessionId>,
    named: Option<&'a str>,
    drop_placed: bool,
}

pub(crate) struct RunArgs<'a> {
    pub(crate) job: &'a Job<'a>,
    pub(crate) session: &'a Record,
    pub(crate) program: &'a Path,
    pub(crate) resume: bool,
    pub(crate) pick: &'a Pick,
}

#[derive(Debug, PartialEq, Eq)]
pub enum Started {
    Started(SessionId),
    Has(SessionId),
}

pub struct Launcher<'a> {
    state_dir: &'a StateDir,
    sessions: &'a dyn Sessions,
    programs: &'a dyn Programs,
    claude: Option<&'a dyn Provider>,
    notifier: Option<&'a dyn Notifier>,
}

impl<'a> Launcher<'a> {
    pub fn of(
        state_dir: &'a StateDir,
        sessions: &'a dyn Sessions,
        programs: &'a dyn Programs,
        claude: &'a dyn Provider,
        notifier: &'a dyn Notifier,
    ) -> Self {
        Self {
            state_dir,
            sessions,
            programs,
            claude: Some(claude),
            notifier: Some(notifier),
        }
    }

    pub fn resume_only(
        state_dir: &'a StateDir,
        sessions: &'a dyn Sessions,
        programs: &'a dyn Programs,
        id: &SessionId,
        input: &str,
    ) -> Result<SessionId, Error> {
        Self {
            state_dir,
            sessions,
            programs,
            claude: None,
            notifier: None,
        }
        .resume_with(id, input)
    }

    pub fn state_dir(&self) -> &'a StateDir {
        self.state_dir
    }

    pub(crate) fn claude(&self) -> Option<&'a dyn Provider> {
        self.claude
    }

    pub(crate) fn notifier(&self) -> Option<&'a dyn Notifier> {
        self.notifier
    }

    pub(crate) fn end(&self) -> End<'a> {
        End::of(self.state_dir, self.sessions, self.programs)
    }

    pub fn start(&self, job: &Job) -> Result<Started, Error> {
        self.start_as(
            job,
            &StartAs {
                resumes: prw_guard::spec(job.kind).resumes,
                from: None,
                own: None,
                named: None,
                drop_placed: false,
            },
        )
    }

    pub fn start_resuming(&self, job: &Job) -> Result<Started, Error> {
        self.start_as(
            job,
            &StartAs {
                resumes: true,
                from: None,
                own: None,
                named: None,
                drop_placed: false,
            },
        )
    }

    pub fn start_from(
        &self,
        job: &Job,
        conversation: Option<&ConversationId>,
    ) -> Result<Started, Error> {
        self.start_as(
            job,
            &StartAs {
                resumes: false,
                from: conversation,
                own: None,
                named: None,
                drop_placed: true,
            },
        )
    }

    pub fn start_chat(
        &self,
        job: &Job,
        own: Option<&SessionId>,
        name: &str,
    ) -> Result<Started, Error> {
        self.start_as(
            job,
            &StartAs {
                resumes: false,
                from: None,
                own,
                named: Some(name).filter(|name| !name.is_empty()),
                drop_placed: false,
            },
        )
    }

    fn start_as(&self, job: &Job, mode: &StartAs<'_>) -> Result<Started, Error> {
        let span = tracing::info_span!(target: "spans", "session.start", kind = job.kind.word(), ok = tracing::field::Empty)
            .entered();
        let started = self.begin(job, mode);
        span.record("ok", started.is_ok());
        started
    }

    fn begin(&self, job: &Job, mode: &StartAs<'_>) -> Result<Started, Error> {
        let state_dir = self.state_dir;
        let mut conn = store::open(&state_dir.db())?;
        self.end().reap(&mut conn)?;
        SessionFolder::sweep(state_dir, &conn);
        let settings = Settings::of(state_dir);
        let pick = Pick::for_state(state_dir, &settings, job.kind);
        let pick = if let (Some(claude), Some(notifier)) = (self.claude, self.notifier) {
            Handover::before_start(
                &mut conn,
                state_dir,
                pick,
                job.kind,
                clock::now(),
                claude,
                notifier,
            )?
        } else {
            pick
        };
        let from_same = match mode.from {
            Some(conv) => Record::reusable_from(&conn, conv, job.folder.as_deref(), pick.cli)?,
            None => None,
        };
        let wanted = Self::wanted_record(job, from_same, mode.named, &pick)?;
        if mode.own.is_none() && mode.resumes && job.kind != Kind::Chat {
            if let Some(started) = self.resume_or_handover(&mut conn, job, &wanted)? {
                return Ok(started);
            }
        }
        let claimed = match mode.own {
            None => Record::claim(&mut conn, &wanted, mode.resumes)?,
            Some(_) => Record::claim_chat(&mut conn, &wanted, mode.own)?,
        };
        let (id, resume, placed) = match claimed {
            Claim::Has(id) => return Ok(Started::Has(id)),
            Claim::Placed(id) => (id, from_same.is_some(), true),
            Claim::Resumed(id) => (id, true, false),
        };
        let session = Record::get(&conn, &id)?.ok_or_else(|| Error::NotKept(id.to_string()))?;
        let program = match session.cli.program() {
            Ok(program) => program,
            Err(why) => {
                if placed {
                    Record::remove(&mut conn, &session.id)?;
                } else {
                    Record::set_state(&mut conn, &session.id, Session::Ended)?;
                }
                return Err(why.into());
            }
        };
        let pick = if session.cli == pick.cli {
            Pick {
                cli: session.cli,
                model: if pick.model.is_empty() {
                    session.cli_model.clone()
                } else {
                    pick.model
                },
                effort: if pick.effort.is_empty() {
                    session.cli_effort.clone()
                } else {
                    pick.effort
                },
                why: pick.why,
            }
        } else {
            Pick {
                cli: session.cli,
                model: session.cli_model.clone(),
                effort: session.cli_effort.clone(),
                why: session.cli_why.clone(),
            }
        };
        let args = RunArgs {
            job,
            session: &session,
            program: &program,
            resume,
            pick: &pick,
        };
        if let Err(failure) = self.go(&mut conn, &args) {
            if mode.drop_placed && placed {
                let _ = Record::remove(&mut conn, &session.id);
            }
            return Err(self.told_with_look(failure, session.cli));
        }
        Ok(Started::Started(id))
    }

    fn told_with_look(&self, failure: Error, cli: Cli) -> Error {
        let miss = prw_core::cli::providers::Providers::new(self.state_dir)
            .login_for(cli)
            .no_answer;
        match (failure, miss) {
            (Error::Start(failure), Some(miss)) => Error::Stored(format!(
                "{failure} (sign-in check: no answer, {})",
                miss.why
            )),
            (failure, _) => failure,
        }
    }

    pub fn resume(&self, id: &SessionId) -> Result<SessionId, Error> {
        self.resume_with(id, "")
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

    pub fn resume_with(&self, id: &SessionId, input: &str) -> Result<SessionId, Error> {
        let mut conn = store::open(&self.state_dir.db())?;
        SessionFolder::sweep(self.state_dir, &conn);
        let session = Record::get(&conn, id)?.ok_or_else(|| Error::NoSession(id.to_string()))?;
        if session.state != "ended" {
            return Err(Error::RunsAlready(id.to_string()));
        }
        let kind = session.kind;
        if kind == Kind::Mine {
            return Err(Error::MineIsNoKind);
        }
        Self::require_free_checkout(&conn, &session)?;
        if let Some(other) = Handover::resume_cli(
            &mut conn,
            self.state_dir,
            &session,
            clock::now(),
            self.claude,
            self.notifier,
        )? {
            let prompt = Handover::resume_prompt(&session, input);
            return self.continue_from(&mut conn, &session, other, &prompt);
        }
        let input = if input.is_empty() {
            session.first_or("")
        } else {
            input
        };
        let pr = session
            .pr
            .parse::<PrKey>()
            .map_or(String::new(), |pr| pr.number().to_string());
        let key_str = session.key.to_string();
        let job = Self::job_again(&session, &pr, &key_str, input);
        let program = session.cli.program()?;
        let (model, effort) = if !session.cli_model.is_empty() || !session.cli_effort.is_empty() {
            (session.cli_model.clone(), session.cli_effort.clone())
        } else {
            let resolved = Pick::of(&Settings::of(self.state_dir), session.kind);
            if resolved.cli == session.cli {
                (resolved.model, resolved.effort)
            } else {
                (String::new(), String::new())
            }
        };
        let pick = Pick {
            cli: session.cli,
            model,
            effort,
            why: session.cli_why.clone(),
        };
        if Record::restart(&mut conn, id, clock::now())? == Restarted::RunsAlready {
            return Err(Error::RunsAlready(id.to_string()));
        }
        let args = RunArgs {
            job: &job,
            session: &session,
            program: &program,
            resume: true,
            pick: &pick,
        };
        self.go(&mut conn, &args)?;
        Ok(id.clone())
    }

    fn resume_or_handover(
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
        let Some(other) = Handover::resume_cli(
            conn,
            self.state_dir,
            &prior,
            clock::now(),
            self.claude,
            self.notifier,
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
        let id = self.continue_job(conn, &prior, &next_job, other)?;
        Ok(Some(Started::Started(id)))
    }

    pub fn continue_from(
        &self,
        conn: &mut store::Db,
        prior: &Record,
        cli: Cli,
        input: &str,
    ) -> Result<SessionId, Error> {
        let pr = prior
            .pr
            .parse::<PrKey>()
            .map_or(String::new(), |pr| pr.number().to_string());
        let key_str = prior.key.to_string();
        let job = Self::job_again(prior, &pr, &key_str, input);
        self.continue_job(conn, prior, &job, cli)
    }

    fn continue_job(
        &self,
        conn: &mut store::Db,
        prior: &Record,
        job: &Job<'_>,
        cli: Cli,
    ) -> Result<SessionId, Error> {
        let pick = Pick {
            cli,
            model: String::new(),
            effort: String::new(),
            why: format!(
                "{}: {} reached its usage limit",
                cli.name(),
                prior.cli.name()
            ),
        };
        let named = format!("{}-{}", prior.id, cli.word());
        let mut wanted = Self::wanted_record(job, None, Some(&named), &pick)?;
        wanted.continued_from = Some(prior.id.clone());
        wanted.restarted = prior.restarted;
        let (id, resume, placed) = match Record::claim(conn, &wanted, false)? {
            Claim::Has(id) => {
                let held = Record::get(conn, &id)?;
                if held.as_ref().and_then(|one| one.continued_from.as_ref()) == Some(&prior.id) {
                    return Ok(id);
                }
                return Err(Error::Stored(format!("{id} holds its place")));
            }
            Claim::Placed(id) => (id, false, true),
            Claim::Resumed(id) => (id, true, false),
        };
        let session = Record::get(conn, &id)?.ok_or_else(|| Error::NotKept(id.to_string()))?;
        let program = match session.cli.program() {
            Ok(program) => program,
            Err(why) => {
                if placed {
                    let _ = Record::remove(conn, &session.id);
                } else {
                    let _ = Record::set_state(conn, &session.id, Session::Ended);
                }
                return Err(why.into());
            }
        };
        let args = RunArgs {
            job,
            session: &session,
            program: &program,
            resume,
            pick: &pick,
        };
        if let Err(why) = self.go(conn, &args) {
            if placed {
                let _ = Record::remove(conn, &session.id);
            }
            return Err(why);
        }
        Ok(id)
    }

    fn job_again<'b>(session: &'b Record, pr: &'b str, ticket: &'b str, input: &'b str) -> Job<'b> {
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

    pub(crate) fn wanted_record(
        job: &Job,
        from: Option<&ConversationId>,
        named: Option<&str>,
        pick: &Pick,
    ) -> Result<Record, Error> {
        let id: SessionId = named
            .map_or_else(|| job.name(), str::to_string)
            .parse()
            .map_err(|why| Error::Stored(format!("{why}")))?;
        let mut record = Record::new(id);
        record.kind = job.kind;
        record.key = crate::sessionkey::SessionKey::parse(job.ticket);
        record.pr = job.pr_key();
        record.job = job.kind.word().into();
        record.conversation = match from {
            Some(conv) => Some(conv.clone()),
            None => pick.cli.provider().new_session_id()?,
        };
        record.since = clock::now();
        record.began = clock::now();
        record.state = "starting".into();
        record.pass = job.pass;
        record.cli = pick.cli;
        record.cli_why.clone_from(&pick.why);
        record.cli_model.clone_from(&pick.model);
        record.cli_effort.clone_from(&pick.effort);
        record.folder = job
            .folder
            .as_ref()
            .map_or_else(String::new, |folder| folder.display().to_string());
        Ok(record)
    }

    fn go(&self, conn: &mut store::Db, args: &RunArgs) -> Result<(), Error> {
        let state_dir = self.state_dir;
        let (job, session) = (args.job, args.session);
        if session.cli.provider().info().needs_session_folder() {
            Models::refresh_if_stale(state_dir);
        }
        let mut options = Options::of(job, state_dir, session.id.as_str(), args.pick);
        if session.cli.claude_model_rules() {
            if let Some(effort) = Fable::fall_back(
                conn,
                clock::now(),
                &options.model.name,
                &options.model.effort,
            ) {
                log::action(&format!("{}: Fable limit, on Opus", session.id));
                options.model.name = "opus".to_string();
                options.model.effort = effort;
            }
            options.end_standing(job);
        }
        ModelNote::keep(conn, session.id.as_str(), &options.model)?;
        if let Err(why) = self.first_skill_loads(job.kind, session) {
            Record::set_state(conn, &session.id, Session::Ended)?;
            return Err(why);
        }
        match job.page(state_dir) {
            Ok(page) => options.system = page,
            Err(why) => {
                Record::set_state(conn, &session.id, Session::Ended)?;
                return Err(why.into());
            }
        }
        if args.resume {
            if let Some(ref host) = session.host {
                if self.end().wait_gone(host, Duration::from_secs(5)) != Life::Gone {
                    Record::set_state(conn, &session.id, Session::Ended)?;
                    return Err(Error::StillRunning(session.id.to_string()));
                }
            }
        }
        let mut session = args.session.clone();
        let resume = session.prepare_resume(conn, &options.folder, args.resume)?;
        let first = CommandLine::first_words(resume, job, &options);
        Record::set_first(conn, &session.id, first)?;
        Keys { state_dir, conn }.at_launch(&session);
        let next = RunArgs {
            session: &session,
            resume,
            ..*args
        };
        if let Err(why) = self.run(&next, &options) {
            Record::set_state(conn, &session.id, Session::Ended)?;
            return Err(why);
        }
        WatchLog::started(conn, session.id.as_str(), clock::now());
        if first.is_empty() {
            Record::set_state(conn, &session.id, Session::unprompted(job.kind))?;
        }
        Ok(())
    }

    fn run(&self, args: &RunArgs, options: &Options) -> Result<(), Error> {
        let state_dir = self.state_dir;
        let (job, session) = (args.job, args.session);
        let (id, prw) = (
            &session.id,
            prw_core::session::start::program_for(options.words).map_err(|why| Error::Io {
                step: "the prw program is not found",
                why,
            })?,
        );
        std::fs::create_dir_all(&options.folder).map_err(|why| Error::NotMade {
            folder: options.folder.clone(),
            why,
        })?;
        session.cli.trusts(&options.folder)?;
        let mut added: Vec<PathBuf> = Vec::new();
        let env = SessionEnv::of(state_dir);
        let tickets = Settings::of(state_dir).setting("tickets_dir");
        if let Some(dir) = SessionEnv::tickets_folder(tickets.as_str().unwrap_or(""), options.words)
        {
            added.push(dir);
        }
        if let Some(work) = env.ticket_work(options.words, job.ticket) {
            std::fs::create_dir_all(&work).map_err(|why| Error::NotMade {
                folder: work.clone(),
                why,
            })?;
            added.push(work);
        }
        for dir in &added {
            session.cli.trusts(dir)?;
        }
        if session.cli.provider().info().needs_session_folder() {
            self.prepare_agy(&prw, job, session, options)?;
        }
        let command = CommandLine::of(state_dir).build(args, options, &prw);
        let unset = env::MARKS
            .into_iter()
            .chain(session.cli.provider().info().unset_env.iter().copied())
            .map(String::from)
            .collect();
        let setup = start::Setup {
            dir: Some(options.folder.clone()),
            env: env.vars(&prw, job, options.words, id),
            unset,
        };
        let label = start::Job {
            job: job.kind.word(),
            ticket: job.ticket,
            pr: &session.pr,
        };
        self.sessions.start(id, &label, &setup, &command)?;
        Ok(())
    }

    fn prepare_agy(
        &self,
        prw: &Path,
        job: &Job,
        session: &Record,
        options: &Options,
    ) -> Result<SessionFolder, Error> {
        let guard = (options.words != Kind::Chat).then(|| {
            CommandLine::of(self.state_dir).guard_command(
                prw,
                options,
                job,
                &session.id,
                session.cli,
            )
        });
        let folder = SessionFolder::build(self.state_dir, session, options, prw, guard.as_deref())?;
        if let Some(skill) = skillcheck::first_of(job.kind) {
            if !folder.has(skill) {
                let name = prw_guard::KindWords::skill_name(skill, session.cli);
                log::action(&format!(
                    "{}: unknown skill {name}, no session started",
                    session.id
                ));
                skillcheck::Plugin::of(self.state_dir).report(session, &name, "no session started");
                return Err(Error::SkillMissing(name));
            }
        }
        Ok(folder)
    }

    fn first_skill_loads(&self, kind: Kind, session: &Record) -> Result<(), Error> {
        let needs_folder = session.cli.provider().info().needs_session_folder();
        if let Ok(release) = prw_core::release::Release::folder() {
            let skills: Vec<&str> = prw_guard::spec(kind)
                .skills
                .iter()
                .copied()
                .filter(|skill| !needs_folder || prw_types::paths::SESSION_ONLY.contains(skill))
                .collect();
            if !skills.is_empty() {
                let _ = prw_core::sessionskills::SessionSkills::new(self.state_dir)
                    .link(&release, &skills);
            }
        }
        let Some(skill) = skillcheck::first_of(kind) else {
            return Ok(());
        };
        if needs_folder {
            return Ok(());
        }
        if skillcheck::Plugin::of(self.state_dir).has(skill) {
            return Ok(());
        }
        let name = prw_guard::KindWords::skill_name(skill, session.cli);
        log::action(&format!(
            "{}: unknown skill {name}, no session started",
            session.id
        ));
        skillcheck::Plugin::of(self.state_dir).report(session, &name, "no session started");
        Err(Error::SkillMissing(name))
    }

    pub fn read_folders(&self, kind: Kind, on_ticket: bool) -> Vec<String> {
        Allowed::of(self.state_dir).read_folders(kind, on_ticket)
    }

    #[cfg(test)]
    pub(crate) fn allowed(kind: Kind) -> Vec<String> {
        Allowed::permissions(kind)
    }

    #[cfg(test)]
    fn tickets_folder(setting: &str, kind: Kind) -> Option<PathBuf> {
        SessionEnv::tickets_folder(setting, kind)
    }

    #[cfg(test)]
    fn session_skills(&self, kind: Kind) -> Option<PathBuf> {
        SessionEnv::of(self.state_dir).session_skills(kind)
    }

    #[cfg(test)]
    fn first_words<'b>(resume: bool, job: &'b Job, options: &'b Options) -> &'b str {
        CommandLine::first_words(resume, job, options)
    }

    #[cfg(test)]
    fn environment(
        &self,
        prw: &Path,
        job: &Job,
        kind: Kind,
        id: &SessionId,
    ) -> Vec<(String, String)> {
        SessionEnv::of(self.state_dir).vars(prw, job, kind, id)
    }

    #[cfg(test)]
    fn settings_json(
        &self,
        prw: &Path,
        options: &Options,
        job: &Job,
        id: &SessionId,
        cli: Cli,
    ) -> Value {
        CommandLine::of(self.state_dir).settings_json(prw, options, job, id, cli)
    }

    #[cfg(test)]
    fn build_command(&self, args: &RunArgs, options: &Options, prw: &Path) -> Vec<String> {
        CommandLine::of(self.state_dir).build(args, options, prw)
    }

    #[cfg(test)]
    fn guard_command(
        &self,
        prw: &Path,
        options: &Options,
        job: &Job,
        id: &SessionId,
        cli: Cli,
    ) -> String {
        CommandLine::of(self.state_dir).guard_command(prw, options, job, id, cli)
    }
}

#[cfg(test)]
#[path = "tests/launch.rs"]
mod tests;
