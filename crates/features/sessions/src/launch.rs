use crate::Error;
use prw_core::config::Settings;
use std::path::{Path, PathBuf};
use std::time::Duration;

use prw_core::claudelink::ClaudeLink;
use prw_core::fable::Fable;
use prw_core::jirarest::JiraRest;
use prw_core::notifier::Notifier;
use prw_core::prkey::PrKey;
use prw_core::programs::Programs;
use prw_core::session::env::DockerEnv;
use prw_core::session::{env, start};
use prw_core::sessions::Sessions;
use prw_core::statedir::StateDir;
use prw_core::{clock, log, paths, store};
use serde_json::{json, Value};

use prw_core::session::Kind;

use crate::end::End;
use crate::keys::Keys;
use crate::options::{Job, Options};
use crate::record::{Claim, Record};
use crate::skillcheck;
use crate::usage::SessionUsage;
use crate::watchlog::WatchLog;
use crate::Session;

#[derive(Debug, PartialEq, Eq)]
pub enum Started {
    Started(String),
    Has(String),
}

pub struct Launcher<'a> {
    state_dir: &'a StateDir,
    sessions: &'a dyn Sessions,
    programs: &'a dyn Programs,
    claude: Option<&'a dyn ClaudeLink>,
    notifier: Option<&'a dyn Notifier>,
    jira: Option<&'a dyn JiraRest>,
}

impl<'a> Launcher<'a> {
    pub fn of(
        state_dir: &'a StateDir,
        sessions: &'a dyn Sessions,
        programs: &'a dyn Programs,
        claude: &'a dyn ClaudeLink,
        notifier: &'a dyn Notifier,
        jira: Option<&'a dyn JiraRest>,
    ) -> Self {
        Self {
            state_dir,
            sessions,
            programs,
            claude: Some(claude),
            notifier: Some(notifier),
            jira,
        }
    }

    pub fn resume_only(
        state_dir: &'a StateDir,
        sessions: &'a dyn Sessions,
        programs: &'a dyn Programs,
        jira: Option<&'a dyn JiraRest>,
        id: &str,
        input: &str,
    ) -> Result<(), Error> {
        Self {
            state_dir,
            sessions,
            programs,
            claude: None,
            notifier: None,
            jira,
        }
        .resume_with(id, input)
    }

    fn end(&self) -> End<'a> {
        End::of(self.state_dir, self.sessions, self.programs, self.jira)
    }

    pub fn start(&self, job: &Job) -> Result<Started, Error> {
        self.start_as(job, prw_guard::spec(job.kind).resumes, None, "", None)
    }

    pub fn start_resuming(&self, job: &Job) -> Result<Started, Error> {
        self.start_as(job, true, None, "", None)
    }

    pub fn start_from(&self, job: &Job, claude: &str) -> Result<Started, Error> {
        self.start_as(job, false, Some(claude), "", None)
    }

    pub fn start_chat(&self, job: &Job, own: &str, name: &str) -> Result<Started, Error> {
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
        from: Option<&str>,
        own: &str,
        named: Option<&str>,
    ) -> Result<Started, Error> {
        let state_dir = self.state_dir;
        let mut conn = store::open(&state_dir.db())?;
        self.end().reap(&mut conn)?;
        if from.is_none() {
            if let (Some(claude), Some(notifier)) = (self.claude, self.notifier) {
                if let Some(why) = SessionUsage::held(
                    &mut conn,
                    state_dir,
                    job.kind,
                    clock::now(),
                    claude,
                    notifier,
                )? {
                    return Err(Error::Held(why));
                }
            }
        }
        let claude = env::claude()?;
        let wanted = Record {
            id: named.map_or_else(|| job.name(), str::to_string),
            kind: job.kind,
            key: job.ticket.into(),
            pr: job.pr_key(),
            job: job.kind.word().into(),
            claude: match from {
                Some(claude) => claude.into(),
                None => env::new_claude_id()?,
            },
            since: clock::now(),
            began: clock::now(),
            state: "starting".into(),
            pass: job.pass,
            folder: job
                .folder
                .as_ref()
                .map_or_else(String::new, |folder| folder.display().to_string()),
            ..Record::default()
        };
        let claimed = if own.is_empty() {
            Record::claim(&mut conn, &wanted, resumes)?
        } else {
            Record::claim_chat(&mut conn, &wanted, own)?
        };
        let (id, resume) = match claimed {
            Claim::Has(id) => return Ok(Started::Has(id)),
            Claim::Placed(id) => (id, from.is_some()),
            Claim::Resumed(id) => (id, true),
        };
        let session = Record::get(&conn, &id)?.ok_or_else(|| Error::NotKept(id.clone()))?;
        self.go(&mut conn, job, &session, &claude, resume)?;
        Ok(Started::Started(id))
    }

    pub fn resume(&self, id: &str) -> Result<(), Error> {
        self.resume_with(id, "")
    }

    pub fn resume_with(&self, id: &str, input: &str) -> Result<(), Error> {
        let mut conn = store::open(&self.state_dir.db())?;
        let session = Record::get(&conn, id)?.ok_or_else(|| Error::NoSession(id.into()))?;
        let input = if input.is_empty() {
            session.first_or("")
        } else {
            input
        };
        let kind = session.kind;
        if kind == Kind::Mine {
            return Err(Error::MineIsNoKind);
        }
        let pr = session
            .pr
            .parse::<PrKey>()
            .map_or(String::new(), |pr| pr.number().to_string());
        let job = Self::job_again(&session, &pr, input);
        let claude = env::claude()?;
        Record::restart(&mut conn, id, clock::now())?;
        self.go(&mut conn, &job, &session, &claude, true)
    }

    fn job_again<'b>(session: &'b Record, pr: &'b str, input: &'b str) -> Job<'b> {
        Job {
            kind: session.kind,
            repo: session.repo(),
            pr,
            ticket: &session.key,
            folder: Some(session.folder.clone())
                .filter(|folder| !folder.is_empty())
                .map(PathBuf::from),
            input,
            short: false,
            pass: session.pass,
        }
    }

    fn go(
        &self,
        conn: &mut store::Connection,
        job: &Job,
        session: &Record,
        claude: &Path,
        resume: bool,
    ) -> Result<(), Error> {
        let state_dir = self.state_dir;
        let mut options = Options::of(job, state_dir, &session.id);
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
        if let Err(why) = self.first_skill_loads(job.kind, session) {
            Record::set_state(conn, &session.id, Session::Ended)?;
            return Err(why);
        }
        if resume {
            self.end().wait_gone(&session.host, Duration::from_secs(5));
            if self.sessions.info(&session.host).is_ok() {
                Record::set_state(conn, &session.id, Session::Ended)?;
                return Err(Error::StillRunning(session.id.clone()));
            }
        }
        let resume = resume && session.has_conversation(&options.folder);
        let first = Self::first_words(resume, job, &options);
        Record::set_first(conn, &session.id, first)?;
        Keys { state_dir, conn }.at_launch(session);
        if let Err(why) = self.run(job, session, &options, claude, resume, first) {
            Record::set_state(conn, &session.id, Session::Ended)?;
            return Err(why);
        }
        WatchLog::started(conn, &session.id, clock::now());
        if first.is_empty() {
            Record::set_state(conn, &session.id, Session::Working)?;
        }
        Ok(())
    }

    fn run(
        &self,
        job: &Job,
        session: &Record,
        options: &Options,
        claude: &Path,
        resume: bool,
        prompt: &str,
    ) -> Result<(), Error> {
        let state_dir = self.state_dir;
        let (id, prw) = (
            &session.id,
            prw_core::session::start::program().map_err(|why| Error::Io {
                step: "the prw program is not found",
                why,
            })?,
        );
        std::fs::create_dir_all(&options.folder).map_err(|why| Error::NotMade {
            folder: options.folder.clone(),
            why,
        })?;
        env::trust(&options.folder)?;
        let mut command = vec![
            claude.display().to_string(),
            if resume { "--resume" } else { "--session-id" }.into(),
            session.claude.clone(),
            "--name".into(),
            id.clone(),
            "--permission-mode".into(),
            Self::permission_mode(job.kind).into(),
        ];
        for (flag, value) in [
            ("--model", &options.model.name),
            ("--effort", &options.model.effort),
        ] {
            if !value.is_empty() {
                command.extend([flag.to_string(), value.clone()]);
            }
        }
        if let Some(file) = &options.system {
            command.extend([
                "--append-system-prompt-file".into(),
                file.display().to_string(),
            ]);
        }
        let mut added: Vec<PathBuf> = Vec::new();
        let tickets = Settings::of(state_dir).setting("tickets_dir");
        if let Some(dir) = Self::tickets_folder(tickets.as_str().unwrap_or(""), options.words) {
            command.extend(["--add-dir".into(), dir.display().to_string()]);
            added.push(dir);
        }
        if let Some(plugin) = self.session_skills(options.words) {
            command.extend(["--plugin-dir".into(), plugin.display().to_string()]);
        }
        if let Some(work) = self.ticket_work(options.words, job.ticket) {
            std::fs::create_dir_all(&work).map_err(|why| Error::NotMade {
                folder: work.clone(),
                why,
            })?;
            command.extend(["--add-dir".into(), work.display().to_string()]);
            added.push(work);
        }
        for dir in &added {
            env::trust(dir)?;
        }
        command.extend([
            "--settings".into(),
            self.settings_json(&prw, options, job, id).to_string(),
        ]);
        if !prompt.is_empty() {
            command.push(prompt.to_string());
        }
        let setup = start::Setup {
            dir: Some(options.folder.clone()),
            env: self.environment(&prw, job, options.words, id),
            unset: env::MARKS.map(String::from).to_vec(),
        };
        let label = start::Job {
            job: job.kind.word(),
            ticket: job.ticket,
            pr: &session.pr,
        };
        self.sessions.start(id, &label, &setup, &command)?;
        Ok(())
    }

    fn permission_mode(kind: Kind) -> &'static str {
        if kind == Kind::Chat {
            "bypassPermissions"
        } else {
            "dontAsk"
        }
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
        if skillcheck::Plugin::of(self.state_dir).has(skill) {
            return Ok(());
        }
        let name = prw_guard::KindWords::skill_name(skill);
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
        (kind.on_ticket() && !ticket.is_empty()).then(|| self.state_dir.ticket_work(ticket))
    }

    fn environment(&self, prw: &Path, job: &Job, kind: Kind, id: &str) -> Vec<(String, String)> {
        let state_dir = self.state_dir;
        let mut path: Vec<PathBuf> = prw.parent().map(Path::to_path_buf).into_iter().collect();
        path.extend(std::env::split_paths(
            &std::env::var_os("PATH").unwrap_or_default(),
        ));
        let mut env = vec![
            ("PR_WATCH_BACKGROUND".to_string(), id.to_string()),
            ("PRW_STATE_DIR".into(), state_dir.display().to_string()),
            ("PRW_SESSION_KIND".into(), kind.word().to_string()),
            ("GH_BROWSER".into(), "true".into()),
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
            .find(|repo| repo.name == job.repo)
            .map(|repo| repo.host)
            .filter(|host| !host.is_empty() && host != "github.com");
        env.extend(host.map(|host| ("GH_HOST".to_string(), host)));
        env.extend(DockerEnv::new(state_dir).vars());
        env
    }

    fn read_folders(&self, kind: Kind, on_ticket: bool) -> Vec<String> {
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
            folders.push("~/.claude/skills/verify-changes".into());
        }
        folders
    }

    fn settings_json(&self, prw: &Path, options: &Options, job: &Job, id: &str) -> Value {
        let event = |word: &str| json!([{"type": "command", "command": format!("\"{}\" event {id} {word}", prw.display())}]);
        let story = |word: &str| format!("\"{}\" event {id} {word}", prw.display());
        let mut hooks = json!({
            "UserPromptSubmit": [{"hooks": [{"type": "command", "command": story("prompt")}]}],
            "Stop": [{"hooks": event("stop")}],
            "Notification": [
                {"matcher": "permission_prompt", "hooks": event("approval")},
                {"matcher": "idle_prompt", "hooks": event("idle")},
            ],
            "SessionEnd": [{"hooks": event("end")}],
            "PostToolUse": [{"matcher": "*", "hooks": event("tool")}],
        });
        let mut settings = if options.words == Kind::Chat {
            json!({
                "hooks": hooks,
                "permissions": {"allow": ["Bash(prw:*)"]},
                "skipDangerousModePermissionPrompt": true,
            })
        } else {
            let guard = self.guard_command(prw, options, job, id);
            hooks["PreToolUse"] =
                json!([{"matcher": "*", "hooks": [{"type": "command", "command": guard}]}]);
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

    fn guard_command(&self, prw: &Path, options: &Options, job: &Job, id: &str) -> String {
        let state_dir = self.state_dir;
        let on_ticket = options.words.on_ticket() && !job.ticket.is_empty();
        let mut folders = vec![options.folder.clone()];
        folders.extend(self.ticket_work(options.words, job.ticket));
        let handed = matches!(options.words, Kind::Review);
        let limits = json!({
            "kind": options.words.word(),
            "folders": folders,
            "read": self.read_folders(options.words, on_ticket),
            "jira_keys": [job.ticket],
            "keys_file": if on_ticket { state_dir.session_keys(id) } else { PathBuf::new() },
            "reads_file": if handed { state_dir.session_reads(id) } else { PathBuf::new() },
            "tickets_dir": Settings::of(state_dir).setting("tickets_dir").as_str().unwrap_or(""),
            "prw": prw,
        });
        format!(
            "\"{}\" guard '{}'",
            prw.display(),
            limits.to_string().replace('\'', "'\\''")
        )
    }

    fn allowed(kind: Kind) -> Vec<String> {
        let mut allow = prw_guard::KindWords(kind).permissions();
        allow.extend(["Read", "Write", "Edit", "Glob", "Grep"].map(String::from));
        if prw_guard::spec(kind).builds {
            allow.push("Bash".into());
        }
        allow
    }
}

#[cfg(test)]
#[path = "tests/launch.rs"]
mod tests;
