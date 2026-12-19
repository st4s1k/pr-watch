use crate::Error;
use prw_core::cli::hooks::Hooks;
use prw_core::cli::launch::Launch;
use prw_core::cli::models::Models;
use prw_core::cli::pick::Pick;
use prw_core::cli::Cli;
use prw_core::config::Settings;
use std::path::{Path, PathBuf};
use std::time::Duration;

use prw_core::cli::provider::Provider;
use prw_core::git::Git;
use prw_core::log;
use prw_core::notifier::Notifier;
use prw_core::programs::Programs;
use prw_core::session::env::DockerEnv;
use prw_core::session::{env, start, Life};
use prw_core::sessions::Sessions;
use prw_store::fable::Fable;
use prw_store::store;
use prw_types::prkey::PrKey;
use prw_types::statedir::StateDir;
use prw_types::ticketkey::TicketKey;
use prw_types::{clock, paths, ConversationId, SessionId};
use serde_json::{json, Value};

use prw_core::session::Kind;

use crate::end::End;
use crate::handover::Handover;
use crate::keys::Keys;
use crate::modelnote::ModelNote;
use crate::options::{Job, Options};
use crate::record::{Claim, Record, Restarted};
use crate::sessionfolder::SessionFolder;
use crate::skillcheck;
use crate::watchlog::WatchLog;
use crate::Session;

struct RunArgs<'a> {
    job: &'a Job<'a>,
    session: &'a Record,
    program: &'a Path,
    resume: bool,
    pick: &'a Pick,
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
    git: Option<&'a dyn Git>,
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
            git: None,
        }
    }

    #[must_use]
    pub fn with_git(mut self, git: &'a dyn Git) -> Self {
        self.git = Some(git);
        self
    }

    pub fn resume_only(
        state_dir: &'a StateDir,
        sessions: &'a dyn Sessions,
        programs: &'a dyn Programs,
        id: &SessionId,
        input: &str,
    ) -> Result<(), Error> {
        Self {
            state_dir,
            sessions,
            programs,
            claude: None,
            notifier: None,
            git: None,
        }
        .resume_with(id, input)
    }

    pub(crate) fn state_dir(&self) -> &'a StateDir {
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
        self.start_as(job, prw_guard::spec(job.kind).resumes, None, None, None)
    }

    pub fn start_resuming(&self, job: &Job) -> Result<Started, Error> {
        self.start_as(job, true, None, None, None)
    }

    pub fn start_from(
        &self,
        job: &Job,
        conversation: Option<&ConversationId>,
    ) -> Result<Started, Error> {
        self.start_as(job, false, conversation, None, None)
    }

    pub fn start_chat(
        &self,
        job: &Job,
        own: Option<&SessionId>,
        name: &str,
    ) -> Result<Started, Error> {
        self.start_as(
            job,
            false,
            None,
            own,
            Some(name).filter(|name| !name.is_empty()),
        )
    }

    fn start_as(
        &self,
        job: &Job,
        resumes: bool,
        from: Option<&ConversationId>,
        own: Option<&SessionId>,
        named: Option<&str>,
    ) -> Result<Started, Error> {
        let span = tracing::info_span!(target: "spans", "session.start", kind = job.kind.word(), ok = tracing::field::Empty)
            .entered();
        let started = self.begin(job, resumes, from, own, named);
        span.record("ok", started.is_ok());
        started
    }

    fn begin(
        &self,
        job: &Job,
        resumes: bool,
        from: Option<&ConversationId>,
        own: Option<&SessionId>,
        named: Option<&str>,
    ) -> Result<Started, Error> {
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
        let from_same = match from {
            Some(conv) => match Record::of_conversation(&conn, conv)? {
                Some(existing) if existing.cli != pick.cli => None,
                _ => Some(conv),
            },
            None => None,
        };
        let wanted = Self::wanted_record(job, from_same, named, &pick)?;
        let claimed = match own {
            None => Record::claim(&mut conn, &wanted, resumes)?,
            Some(_) => Record::claim_chat(&mut conn, &wanted, own)?,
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
        self.go(&mut conn, &args)
            .map_err(|failure| self.told_with_look(failure, session.cli))?;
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

    pub fn resume(&self, id: &SessionId) -> Result<(), Error> {
        self.resume_with(id, "")
    }

    fn check_worktree(&self, conn: &store::Db, session: &Record) -> Result<(), Error> {
        if session.folder.is_empty() {
            return Ok(());
        }
        let place = Path::new(&session.folder);
        if !place.join(".git").exists() {
            return Ok(());
        }
        let Some(git) = self.git else {
            return Ok(());
        };
        let live = Record::live(conn)?
            .into_iter()
            .any(|one| one.folder == session.folder && one.id != session.id);
        if !live {
            prw_store::checkouts::give_up_stopped(git, place);
        }
        prw_store::checkouts::require_clean(git, place, live)?;
        Ok(())
    }

    pub fn resume_with(&self, id: &SessionId, input: &str) -> Result<(), Error> {
        let mut conn = store::open(&self.state_dir.db())?;
        let session = Record::get(&conn, id)?.ok_or_else(|| Error::NoSession(id.to_string()))?;
        if session.state != "ended" {
            return Err(Error::RunsAlready(id.to_string()));
        }
        let input = if input.is_empty() {
            session.first_or("")
        } else {
            input
        };
        let kind = session.kind;
        if kind == Kind::Mine {
            return Err(Error::MineIsNoKind);
        }
        self.check_worktree(&conn, &session)?;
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
        self.go(&mut conn, &args)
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
        let mut wanted = Self::wanted_record(&job, None, Some(&named), &pick)?;
        wanted.continued_from = Some(prior.id.clone());
        let (id, resume, placed) = match Record::claim(conn, &wanted, false)? {
            Claim::Has(id) => return Ok(id),
            Claim::Placed(id) => (id, false, true),
            Claim::Resumed(id) => (id, true, false),
        };
        let session = Record::get(conn, &id)?.ok_or_else(|| Error::NotKept(id.to_string()))?;
        let program = match session.cli.program() {
            Ok(program) => program,
            Err(why) => {
                if placed {
                    Record::remove(conn, &session.id)?;
                } else {
                    Record::set_state(conn, &session.id, Session::Ended)?;
                }
                return Err(why.into());
            }
        };
        let args = RunArgs {
            job: &job,
            session: &session,
            program: &program,
            resume,
            pick: &pick,
        };
        self.go(conn, &args)?;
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
        let resume = args.resume && session.has_conversation(&options.folder);
        let first = Self::first_words(resume, job, &options);
        Record::set_first(conn, &session.id, first)?;
        Keys { state_dir, conn }.at_launch(session);
        let next = RunArgs { resume, ..*args };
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
        let tickets = Settings::of(state_dir).setting("tickets_dir");
        if let Some(dir) = Self::tickets_folder(tickets.as_str().unwrap_or(""), options.words) {
            added.push(dir);
        }
        if let Some(work) = self.ticket_work(options.words, job.ticket) {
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
        let command = self.build_command(args, options, &prw);
        let unset = env::MARKS
            .into_iter()
            .chain(session.cli.provider().info().unset_env.iter().copied())
            .map(String::from)
            .collect();
        let setup = start::Setup {
            dir: Some(options.folder.clone()),
            env: self.environment(&prw, job, options.words, id),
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
        let guard = (options.words != Kind::Chat)
            .then(|| self.guard_command(prw, options, job, &session.id, session.cli));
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

    fn build_command(&self, args: &RunArgs, options: &Options, prw: &Path) -> Vec<String> {
        let state_dir = self.state_dir;
        let (job, session, resume) = (args.job, args.session, args.resume);
        let id = &session.id;
        let prompt = Self::first_words(resume, job, options);
        let tickets_setting = Settings::of(state_dir).setting("tickets_dir");
        let tickets = Self::tickets_folder(tickets_setting.as_str().unwrap_or(""), options.words);
        let work = self.ticket_work(options.words, job.ticket);
        let mut added: Vec<PathBuf> = tickets.iter().chain(work.iter()).cloned().collect();
        let launch = if session.cli.provider().info().needs_session_folder() {
            let flags = session
                .cli
                .provider()
                .models(state_dir)
                .flags(&options.model.name, &options.model.effort);
            let session_dir = state_dir.session_agents(id);
            added.push(session_dir.clone());
            let mut settings = serde_json::Map::new();
            let trusted = Self::trusted_workspaces(&options.folder, &added);
            if !trusted.is_empty() {
                settings.insert("trustedWorkspaces".into(), json!(trusted));
            }
            if let Some(orchestrator) = flags.orchestrator {
                settings.insert("orchestrator".into(), orchestrator);
            }
            if options.words != Kind::Chat {
                let deny = prw_guard::KindWords(options.words).denies(session.cli);
                if !deny.is_empty() {
                    settings.insert("permissions".into(), json!({"deny": deny}));
                }
            }
            if !job.ticket.is_empty() {
                settings.insert(
                    "statusLine".into(),
                    json!({
                        "type": "command",
                        "command": format!("\"{}\" event {id} status", prw.display()),
                    }),
                );
            }
            Launch {
                program: args.program.to_path_buf(),
                resume,
                conversation: session.conversation.clone(),
                name: id.to_string(),
                free: job.kind == Kind::Chat,
                model: flags.model,
                effort: flags.effort,
                system: None,
                tickets,
                skills: Some(session_dir),
                work,
                settings: Value::Object(settings),
                prompt: prompt.to_string(),
            }
        } else {
            Launch {
                program: args.program.to_path_buf(),
                resume,
                conversation: session.conversation.clone(),
                name: id.to_string(),
                free: job.kind == Kind::Chat,
                model: options.model.name.clone(),
                effort: options.model.effort.clone(),
                system: options.system.clone(),
                tickets,
                skills: self.session_skills(options.words),
                work,
                settings: self.settings_json(prw, options, job, id, session.cli),
                prompt: prompt.to_string(),
            }
        };
        session.cli.command(&launch)
    }

    fn trusted_workspaces(folder: &Path, added: &[PathBuf]) -> Vec<String> {
        let mut out = Vec::new();
        for dir in std::iter::once(folder).chain(added.iter().map(PathBuf::as_path)) {
            let text = dir.display().to_string();
            if !out.contains(&text) {
                out.push(text);
            }
            if let Ok(real) = std::fs::canonicalize(dir) {
                let real_text = real.display().to_string();
                if !out.contains(&real_text) {
                    out.push(real_text);
                }
            }
        }
        out
    }

    fn first_words<'b>(resume: bool, job: &'b Job, options: &'b Options) -> &'b str {
        if resume {
            job.input
        } else {
            &options.prompt
        }
    }

    fn first_skill_loads(&self, kind: Kind, session: &Record) -> Result<(), Error> {
        let Some(skill) = skillcheck::first_of(kind) else {
            return Ok(());
        };
        if !skillcheck::Plugin::of(self.state_dir).has(skill) {
            if let Ok(release) = prw_core::release::Release::folder() {
                let _ = prw_core::sessionskills::SessionSkills::new(self.state_dir).link(&release);
            }
        }
        if session.cli.provider().info().needs_session_folder() {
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

    fn session_skills(&self, kind: Kind) -> Option<PathBuf> {
        let folder = self.state_dir.session_skills();
        let wanted = prw_guard::spec(kind)
            .skills
            .iter()
            .any(|skill| paths::SESSION_ONLY.contains(skill));
        (wanted && folder.is_dir()).then_some(folder)
    }

    fn tickets_folder(setting: &str, kind: Kind) -> Option<PathBuf> {
        if setting.is_empty() || !matches!(kind, Kind::Review) {
            return None;
        }
        let home = std::env::var_os("HOME").map(PathBuf::from);
        let dir = match (setting.strip_prefix("~/"), home) {
            (Some(rest), Some(home)) => home.join(rest),
            _ => PathBuf::from(setting),
        };
        dir.is_dir().then_some(dir)
    }

    fn ticket_work(&self, kind: Kind, ticket: &str) -> Option<PathBuf> {
        if !kind.on_ticket() && kind != Kind::Fix {
            return None;
        }
        TicketKey::parse_unit(ticket)
            .ok()
            .map(|(key, _)| self.state_dir.ticket_work(&key))
    }

    fn environment(
        &self,
        prw: &Path,
        job: &Job,
        kind: Kind,
        id: &SessionId,
    ) -> Vec<(String, String)> {
        let state_dir = self.state_dir;
        let mut path: Vec<PathBuf> = Vec::new();
        if let Ok(bin) = prw_core::session::start::bin_dir() {
            path.push(bin);
        }
        if let Some(dir) = prw.parent().map(Path::to_path_buf) {
            if !path.contains(&dir) {
                path.push(dir);
            }
        }
        path.extend(std::env::split_paths(
            &std::env::var_os("PATH").unwrap_or_default(),
        ));
        let helper = format!(
            "!'{}' git-credential",
            prw.to_string_lossy().replace('\'', "'\\''")
        );
        let mut env = vec![
            ("PR_WATCH_BACKGROUND".to_string(), id.to_string()),
            ("PRW_STATE_DIR".into(), state_dir.display().to_string()),
            ("PRW_SESSION_KIND".into(), kind.word().to_string()),
            ("GH_BROWSER".into(), "true".into()),
            ("GIT_CONFIG_COUNT".into(), "2".into()),
            ("GIT_CONFIG_KEY_0".into(), "credential.helper".into()),
            ("GIT_CONFIG_VALUE_0".into(), String::new()),
            ("GIT_CONFIG_KEY_1".into(), "credential.helper".into()),
            ("GIT_CONFIG_VALUE_1".into(), helper),
            (
                "PATH".into(),
                std::env::join_paths(path)
                    .unwrap_or_default()
                    .to_string_lossy()
                    .into_owned(),
            ),
        ];
        let host = Settings::of(state_dir)
            .watched()
            .into_iter()
            .find(|repo| repo.name.as_str() == job.repo)
            .map(|repo| repo.host)
            .filter(|host| !host.is_empty() && host != "github.com");
        env.extend(host.map(|host| ("GH_HOST".to_string(), host)));
        env.extend(DockerEnv::new(state_dir).vars());
        env
    }

    pub fn read_folders(&self, kind: Kind, on_ticket: bool) -> Vec<String> {
        let copies = self.state_dir.join("skills");
        let plugin = self.state_dir.session_skills();
        if on_ticket {
            return vec![
                "~/.claude/skills".into(),
                copies.display().to_string(),
                plugin.display().to_string(),
            ];
        }
        let mut folders: Vec<String> = prw_guard::spec(kind)
            .skills
            .iter()
            .flat_map(|skill| {
                let mut own = vec![
                    format!("~/.claude/skills/{skill}"),
                    copies.join(skill).display().to_string(),
                ];
                if paths::SESSION_ONLY.contains(skill) {
                    own.push(plugin.join("skills").join(skill).display().to_string());
                }
                own
            })
            .collect();
        if matches!(kind, Kind::Fix) {
            folders.push(
                copies
                    .join("prw-pr-implement/references")
                    .display()
                    .to_string(),
            );
            folders.push(
                plugin
                    .join("skills/prw-pr-implement/references")
                    .display()
                    .to_string(),
            );
            folders.push("~/.claude/skills/verify-changes".into());
            folders.extend(
                Settings::of(self.state_dir)
                    .watched()
                    .iter()
                    .filter_map(prw_types::settings::Repo::your_folder)
                    .map(|clone| clone.display().to_string()),
            );
        }
        folders
    }

    fn settings_json(
        &self,
        prw: &Path,
        options: &Options,
        job: &Job,
        id: &SessionId,
        cli: Cli,
    ) -> Value {
        let story = |word: &str| format!("\"{}\" event {id} {word}", prw.display());
        let guard =
            (options.words != Kind::Chat).then(|| self.guard_command(prw, options, job, id, cli));
        let hooks = Hooks::claude_events(prw, id.as_str(), guard.as_deref());
        let mut settings = if options.words == Kind::Chat {
            json!({
                "hooks": hooks,
                "permissions": {"allow": ["Bash(pr-watch:*)", "Bash(ticket-workflow:*)"]},
                "skipDangerousModePermissionPrompt": true,
            })
        } else {
            json!({
                "hooks": hooks,
                "permissions": {"allow": Self::allowed(options.words)},
                "attribution": {"commit": "", "pr": "", "sessionUrl": false},
                "promptSuggestionEnabled": false,
            })
        };
        if !job.ticket.is_empty() {
            settings["statusLine"] = json!({"type": "command", "command": story("status")});
        }
        settings
    }

    fn guard_command(
        &self,
        prw: &Path,
        options: &Options,
        job: &Job,
        id: &SessionId,
        cli: Cli,
    ) -> String {
        let state_dir = self.state_dir;
        let on_ticket = options.words.on_ticket() && !job.ticket.is_empty();
        let mut folders = vec![options.folder.clone()];
        let mut read = self.read_folders(options.words, on_ticket);
        if let Some(work) = self.ticket_work(options.words, job.ticket) {
            if options.words.on_ticket() {
                folders.push(work);
            } else {
                read.push(work.display().to_string());
            }
        }
        if cli.provider().info().guard_reads_session_agents() {
            read.push(state_dir.session_agents(id).display().to_string());
        }
        let handed = matches!(options.words, Kind::Review);
        let limits = json!({
            "kind": options.words.word(),
            "folders": folders,
            "read": read,
            "jira_keys": [job.ticket],
            "keys_file": if on_ticket {
                state_dir.session_keys(id)
            } else {
                PathBuf::new()
            },
            "reads_file": if handed {
                state_dir.session_reads(id)
            } else {
                PathBuf::new()
            },
            "tickets_dir": Settings::of(state_dir).setting("tickets_dir").as_str().unwrap_or(""),
            "prw": prw,
            "orchestrator": Models::is_orchestrator(&options.model.name),
        });
        cli.provider().guard_command(prw, &limits)
    }

    fn allowed(kind: Kind) -> Vec<String> {
        let mut allow = prw_guard::KindWords(kind).permissions();
        allow.extend(["Read", "Write", "Edit", "Glob", "Grep"].map(String::from));
        allow
    }
}

#[cfg(test)]
#[path = "tests/launch.rs"]
mod tests;
