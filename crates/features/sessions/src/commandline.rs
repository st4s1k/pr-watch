use std::path::{Path, PathBuf};

use prw_core::cli::credits::Credits;
use prw_core::cli::hooks::Hooks;
use prw_core::cli::launch::Launch;
use prw_core::cli::models::Models;
use prw_core::cli::Cli;
use prw_core::config::Settings;
use prw_core::session::Kind;
use prw_types::statedir::StateDir;
use prw_types::SessionId;
use serde_json::{json, Value};

use crate::allowed::Allowed;
use crate::launch::RunArgs;
use crate::options::{Job, Options};
use crate::sessionenv::SessionEnv;

const CLAUDE_CREDENTIAL_DENY: [&str; 13] = [
    "Bash(pr-watch git-credential:*)",
    "Bash(pr-watch * git-credential:*)",
    "Bash(ticket-workflow git-credential:*)",
    "Bash(ticket-workflow * git-credential:*)",
    "Bash(*git-credential*)",
    "Bash(*git*credential*)",
    "Bash(*jira*credential*)",
    "Read(**/tokens*)",
    "Read(**/tokens/**)",
    "Grep(**/tokens*)",
    "Grep(**/tokens/**)",
    "Glob(**/tokens*)",
    "Glob(**/tokens/**)",
];
const AGY_CREDENTIAL_DENY: [&str; 13] = [
    "command(*git-credential*)",
    "command(*git*credential*)",
    "command(*jira*credential*)",
    "read_file(**/tokens*)",
    "read_file(**/tokens/**)",
    "view_file(**/tokens*)",
    "view_file(**/tokens/**)",
    "grep_search(**/tokens*)",
    "grep_search(**/tokens/**)",
    "find_by_name(**/tokens*)",
    "find_by_name(**/tokens/**)",
    "list_dir(**/tokens*)",
    "list_dir(**/tokens/**)",
];

pub(crate) struct CommandLine<'a> {
    state_dir: &'a StateDir,
}

impl<'a> CommandLine<'a> {
    pub(crate) fn of(state_dir: &'a StateDir) -> Self {
        Self { state_dir }
    }

    pub(crate) fn build(&self, args: &RunArgs, options: &Options, prw: &Path) -> Vec<String> {
        let state_dir = self.state_dir;
        let (job, session, resume) = (args.job, args.session, args.resume);
        let id = &session.id;
        let prompt = Self::first_words(resume, job, options);
        let env = SessionEnv::of(state_dir);
        let app_settings = Settings::of(state_dir);
        let tickets_setting = app_settings.setting("tickets_dir");
        let use_credits = Credits::from_bool(Cli::agy_use_credits(&app_settings));
        let tickets =
            SessionEnv::tickets_folder(tickets_setting.as_str().unwrap_or(""), options.words);
        let work = env.ticket_work(options.words, job.ticket);
        let mut added: Vec<PathBuf> = tickets.iter().chain(work.iter()).cloned().collect();
        let launch = if session.cli.provider().info().needs_session_folder() {
            let flags = session.cli.provider().models(state_dir).flags(
                &options.model.name,
                &options.model.effort,
                &options.model.executor,
            );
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
            let mut deny = if options.words == Kind::Chat {
                Vec::new()
            } else {
                prw_guard::KindWords(options.words).denies(session.cli)
            };
            for rule in AGY_CREDENTIAL_DENY {
                if !deny.iter().any(|existing| existing == rule) {
                    deny.push(rule.into());
                }
            }
            if !deny.is_empty() {
                settings.insert("permissions".into(), json!({"deny": deny}));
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
                sandbox: SessionEnv::sandboxed(session.cli, options.words),
                use_credits,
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
                sandbox: SessionEnv::sandboxed(session.cli, options.words),
                use_credits,
                model: options.model.name.clone(),
                effort: options.model.effort.clone(),
                system: options.system.clone(),
                tickets,
                skills: env.session_skills(options.words),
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
            if let Ok(real) = prw_types::hostpath::HostPath::canonical(dir) {
                let real_text = real.display().to_string();
                if !out.contains(&real_text) {
                    out.push(real_text);
                }
            }
        }
        out
    }

    pub(crate) fn first_words<'b>(resume: bool, job: &'b Job, options: &'b Options) -> &'b str {
        if resume {
            job.input
        } else {
            &options.prompt
        }
    }

    pub(crate) fn settings_json(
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
                "disableAllHooks": false,
                "permissions": {
                    "allow": ["Bash(pr-watch:*)", "Bash(ticket-workflow:*)"],
                    "deny": CLAUDE_CREDENTIAL_DENY,
                },
                "skipDangerousModePermissionPrompt": true,
            })
        } else {
            json!({
                "hooks": hooks,
                "disableAllHooks": false,
                "permissions": {
                    "allow": Allowed::permissions(options.words),
                    "deny": CLAUDE_CREDENTIAL_DENY,
                },
                "attribution": {"commit": "", "pr": "", "sessionUrl": false},
                "promptSuggestionEnabled": false,
            })
        };
        if !job.ticket.is_empty() {
            settings["statusLine"] = json!({"type": "command", "command": story("status")});
        }
        settings
    }

    pub(crate) fn guard_command(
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
        let mut read = Allowed::of(state_dir).read_folders(options.words, on_ticket);
        if let Some(work) = SessionEnv::of(state_dir).ticket_work(options.words, job.ticket) {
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
}
