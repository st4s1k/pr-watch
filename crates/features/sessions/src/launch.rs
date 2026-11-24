//! Starting a session for a job: claim its place, then claude in a host, set up the same way for every kind. A kind
//! gives only its `Options`; the environment, the Docker config, the folder trust, the guard, the attribution off and
//! the id of Claude's session are the same for all.
use crate::Error;
use prw_core::config::Settings;
use std::path::{Path, PathBuf};
use std::time::Duration;

use prw_core::fable::Fable;
use prw_core::prkey::PrKey;
use prw_core::session::client::Client;
use prw_core::session::env::DockerEnv;
use prw_core::session::start::Launch;
use prw_core::session::{env, start};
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
use crate::Session;

/// What a start did.
#[derive(Debug, PartialEq, Eq)]
pub enum Started {
    Started(String),
    /// A live session already holds the PR (or the ticket): none was started.
    Has(String),
}

/// Starts sessions, under one state folder.
pub struct Launcher<'a> {
    state_dir: &'a StateDir,
}

impl<'a> Launcher<'a> {
    pub fn of(state_dir: &'a StateDir) -> Self {
        Self { state_dir }
    }

    /// Starts the session of `job`, or says why none started. A session of this PR (or ticket) and kind that ended is
    /// taken up again with `claude --resume`, unless the kind's table says it does not (a review pass is a new session).
    pub fn start(&self, job: &Job) -> Result<Started, Error> {
        self.start_as(job, prw_guard::spec(job.kind).resumes, None, "")
    }

    /// `start`, and the PR's ended session of the kind is taken up again whatever the kind says: the review of your own
    /// PR is one conversation with its memory.
    pub fn start_resuming(&self, job: &Job) -> Result<Started, Error> {
        self.start_as(job, true, None, "")
    }

    /// `start`, and the new session goes on in the Claude conversation `claude` (`claude --resume`): a plan's build knows
    /// what the plan read.
    pub fn start_from(&self, job: &Job, claude: &str) -> Result<Started, Error> {
        self.start_as(job, false, Some(claude), "")
    }

    pub fn start_chat(&self, job: &Job, own: &str) -> Result<Started, Error> {
        self.start_as(job, false, None, own)
    }

    fn start_as(
        &self,
        job: &Job,
        resumes: bool,
        from: Option<&str>,
        own: &str,
    ) -> Result<Started, Error> {
        let state_dir = self.state_dir;
        let mut conn = store::open(&state_dir.db())?;
        End::of(state_dir).reap(&mut conn)?;
        // a session that goes on in a conversation is a resume, which no limit held before
        if from.is_none() {
            if let Some(why) = SessionUsage::held(&mut conn, state_dir, job.kind, clock::now())? {
                return Err(Error::Held(why));
            }
        }
        let claude = env::claude()?;
        let wanted = Record {
            id: job.name(),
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

    /// Starts the session again from its record, in a new host with `claude --resume`, or anew under its id when it has no conversation: a SessionEnd with no done, or the
    /// page's terminal on a session whose host ended. Its folder, model and words are the kind's, as at its first start.
    pub fn resume(&self, id: &str) -> Result<(), Error> {
        self.resume_with(id, "")
    }

    /// `resume`, and the session hears `input` first (a resumed conversation has its first prompt already). With no
    /// `input`, a session that never heard its first prompt hears that one.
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
        let repo = session.repo();
        let job = Job {
            kind,
            repo,
            pr: &pr,
            ticket: &session.key,
            folder: Some(session.folder.clone())
                .filter(|folder| !folder.is_empty())
                .map(PathBuf::from),
            input,
            short: false,
        };
        let claude = env::claude()?;
        Record::restart(&mut conn, id, clock::now())?;
        self.go(&mut conn, &job, &session, &claude, true)
    }

    /// Runs the claimed session's program in its host; the record stays Starting until its first hook word when it has a
    /// first prompt to hear, else it is Working once the host answers; ended if the host cannot start.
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
            // the host it replaces may still be going down
            End::of(state_dir).wait_gone(&session.host, Duration::from_secs(5));
            if Client::new(state_dir).info(&session.host).is_ok() {
                Record::set_state(conn, &session.id, Session::Ended)?;
                return Err(Error::StillRunning(session.id.clone()));
            }
        }
        // a start that wrote no conversation has nothing to resume: it starts anew under its id
        let resume = resume && session.has_conversation(&options.folder);
        let first = Self::first_words(resume, job, &options);
        Record::set_first(conn, &session.id, first)?;
        // before its program runs: its guard reads the file at its first call
        Keys { state_dir, conn }.at_launch(session);
        match self.run(job, session, &options, claude, resume, first) {
            // a chat you type into has no first prompt: nothing holds it in Starting
            Ok(()) if first.is_empty() => Record::set_state(conn, &session.id, Session::Working),
            Ok(()) => Ok(()),
            Err(why) => {
                Record::set_state(conn, &session.id, Session::Ended)?;
                Err(why)
            }
        }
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
            std::env::current_exe().map_err(|why| Error::Io {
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
        // the ticket's `$WORK`: the guard names it (`settings_json`), and Claude Code must too, or its first `ls` is refused
        if let Some(work) = self.ticket_work(options.words, job.ticket) {
            std::fs::create_dir_all(&work).map_err(|why| Error::NotMade {
                folder: work.clone(),
                why,
            })?;
            command.extend(["--add-dir".into(), work.display().to_string()]);
            added.push(work);
        }
        // Claude Code asks about each added folder too, and nobody answers in a hidden terminal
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
        Launch::new(state_dir).start(id, &label, &setup, &command)?;
        Ok(())
    }

    fn permission_mode(kind: Kind) -> &'static str {
        if kind == Kind::Chat {
            "bypassPermissions"
        } else {
            "dontAsk"
        }
    }

    /// The conversation of a resumed session already has its first prompt: it hears only what the job brings.
    fn first_words<'b>(resume: bool, job: &'b Job, options: &'b Options) -> &'b str {
        if resume {
            job.input
        } else {
            &options.prompt
        }
    }

    /// A kind whose first skill is session-only needs it in the plugin folder: a launch that lacks it fails loud, with a
    /// log line and an errors record, and starts no session (DECISIONS 2026-11-16).
    fn first_skill_loads(&self, kind: Kind, session: &Record) -> Result<(), Error> {
        let Some(skill) = skillcheck::first_of(kind) else {
            return Ok(());
        };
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

    /// The plugin folder of the session-only skills, for a kind whose skills include one of them; none while the folder
    /// is not there (Claude Code refuses a plugin folder it cannot find).
    fn session_skills(&self, kind: Kind) -> Option<PathBuf> {
        let folder = self.state_dir.session_skills();
        let wanted = prw_guard::spec(kind)
            .skills
            .iter()
            .any(|skill| paths::SESSION_ONLY.contains(skill));
        (wanted && folder.is_dir()).then_some(folder)
    }

    /// The `tickets_dir` a review may search (the guard's limits name it for a review only): Claude Code refuses a read
    /// outside the session's folders in don't-ask mode, so it goes with `--add-dir`. `~` is the home folder; none when
    /// the setting is empty or the folder is missing.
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

    /// A plan or build session's ticket folder (`$WORK`), the one place the guard and `--add-dir` both take it from.
    fn ticket_work(&self, kind: Kind, ticket: &str) -> Option<PathBuf> {
        (kind.on_ticket() && !ticket.is_empty()).then(|| self.state_dir.ticket_work(ticket))
    }

    /// The same for every kind: whose session it is, where `prw` and the state folder are, the Docker config, and gh
    /// opening no page.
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

    /// The folders a session may only read: a plan or build session, the skills (`~/.claude/skills`, the copies the
    /// session-only ones are links to, and the plugin folder they are given with `--plugin-dir`); any other session, the folder of each skill its kind lists (the link, the
    /// copy and, for a session-only skill, its folder in the plugin folder), so a skill's step files in `references/` open with it; a fix session besides, the rules file of
    /// prw-pr-implement that its own skill sends it to and the team's `verify-changes` skill.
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
        // a plan or build session also writes its ticket's folder and reads the skills (never writes them)
        let on_ticket = options.words.on_ticket() && !job.ticket.is_empty();
        let mut folders = vec![options.folder.clone()];
        folders.extend(self.ticket_work(options.words, job.ticket));
        let limits = json!({
            "kind": options.words.word(),
            "folders": folders,
            "read": self.read_folders(options.words, on_ticket),
            "jira_keys": [job.ticket],
            "keys_file": if on_ticket { state_dir.session_keys(id) } else { PathBuf::new() },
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
