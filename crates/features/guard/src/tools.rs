use std::path::{Component, Path, PathBuf};

use prw_action::action::Word;
use prw_core::cli::call::Call;
use prw_core::cli::tools::Tools;
use prw_types::statedir::StateDir;
use prw_types::ConversationId;
use serde_json::Value;

use crate::bash::BashCall;
use crate::limits::Limits;
use crate::pass::Pass;
use crate::shell::Words;
use crate::Error;

const GITHUB_WRITES: [&str; 6] = [
    "merge",
    "push_files",
    "create_or_update_file",
    "delete_file",
    "create_branch",
    "delete_branch",
];
const JIRA_WRITES: [&str; 8] = [
    "create",
    "edit",
    "update",
    "delete",
    "transition",
    "add",
    "assign",
    "link",
];

pub(crate) struct ToolCall<'a> {
    parsed: Tools,
    pub(crate) cwd: PathBuf,
    pub(crate) session: Option<ConversationId>,
    pub(crate) limits: &'a Limits,
    pub(crate) state_dir: Option<&'a StateDir>,
}

impl<'a> ToolCall<'a> {
    pub(crate) fn of(
        call: &'a Value,
        limits: &'a Limits,
        state_dir: Option<&'a StateDir>,
    ) -> ToolCall<'a> {
        let parsed = Tools::parse(limits.cli, call);
        let cwd = parsed.cwd.clone();
        let session = limits.cli.provider().read_hook(call).session_id;
        ToolCall {
            parsed,
            cwd,
            session,
            limits,
            state_dir,
        }
    }

    pub(crate) fn in_dir(&self, dir: &Path) -> ToolCall<'a> {
        let cwd = crate::limits::resolve(&crate::limits::expand(&dir.to_string_lossy()), &self.cwd);
        ToolCall {
            parsed: self.parsed.clone(),
            cwd,
            session: self.session.clone(),
            limits: self.limits,
            state_dir: self.state_dir,
        }
    }

    pub(crate) fn check(&self) -> Result<Pass, Error> {
        match &self.parsed.call {
            Call::Shell(command) => {
                let words = Words::split(command).map_err(|why| self.job_log_hint(command, why))?;
                BashCall { call: self, words }.check()
            }
            Call::Read(path) => self.read(path).map(|()| Pass::Plain),
            Call::Write(path) => self.write(path).map(|()| Pass::Plain),
            Call::Server(name) => self.server(name).map(|()| Pass::Plain),
            Call::Asks | Call::Task => Ok(Pass::Plain),
            Call::Helper => {
                if self
                    .limits
                    .cli
                    .provider()
                    .info()
                    .guard_allows_helper(self.limits.orchestrator)
                {
                    Ok(Pass::Plain)
                } else {
                    Err(Error::KeptOff(format!(
                        "PR Watch's sessions do not use {}",
                        self.parsed.name
                    )))
                }
            }
            Call::KeptOff | Call::Other(_) => {
                if self.limits.cli.provider().info().guard_allows_other() {
                    Ok(Pass::Plain)
                } else {
                    let message = format!("PR Watch's sessions do not use {}", self.parsed.name);
                    if matches!(self.parsed.call, Call::KeptOff) {
                        Err(Error::KeptOff(message))
                    } else {
                        Err(Error::Refused(message))
                    }
                }
            }
        }
    }

    fn job_log_hint(&self, command: &str, why: Error) -> Error {
        let saves_a_log = command.contains("/actions/jobs/") && command.contains("/logs");
        match why {
            Error::Shell(line) if saves_a_log && self.limits.spec.has_form(Word::Read, "job") => {
                let bin = self.limits.kind.binary();
                Error::Shell(format!(
                    "{line}; save a job's log with {bin} read job <repo> <job-id> <file in your scratchpad>"
                ))
            }
            other => other,
        }
    }

    pub(crate) fn read(&self, path: &str) -> Result<(), Error> {
        let (limits, cwd) = (self.limits, &self.cwd);
        if limits.may_read(path, cwd) || limits.is_own_tool_output(path, cwd, self.session.as_ref())
        {
            Ok(())
        } else {
            Err(limits.outside_read(path, cwd))
        }
    }

    pub(crate) fn write(&self, path: &str) -> Result<(), Error> {
        let (limits, cwd) = (self.limits, &self.cwd);
        if path.is_empty() {
            return Err(Error::Refused(format!(
                "{path} is outside your folders; write only inside them"
            )));
        }
        let target = crate::limits::resolve(&crate::limits::expand(path), cwd);
        if Self::is_under_git(&target) {
            return Err(Error::KeptOff(format!(
                "{path} is under .git; PR Watch runs git through it"
            )));
        }
        let own_pad = limits
            .scratchpad_folder(cwd, self.session.as_ref())
            .map(|pad| crate::limits::resolve(&pad, cwd));
        if let Some(name) = Self::agent_config(&target, own_pad.as_deref()) {
            return Err(Error::KeptOff(format!(
                "{name} is read by the agent CLI at its start; PR Watch sets it"
            )));
        }
        if let Some(state_dir) = self.state_dir {
            let root = crate::limits::resolve(&state_dir.join(""), cwd);
            if let Ok(rest) = target.strip_prefix(&root) {
                let allowed = match rest
                    .components()
                    .next()
                    .and_then(|part| part.as_os_str().to_str())
                {
                    Some("checkouts" | "tickets" | "chats") => true,
                    Some("jobs") => limits.owns_folder_under(&root.join("jobs"), &target),
                    _ => false,
                };
                if !allowed {
                    return Err(Error::KeptOff(format!(
                        "{path} is inside PR Watch's state folder; sessions may write only inside checkouts/, tickets/, chats/ or their own jobs/<session>/"
                    )));
                }
            }
        }
        if limits.may_write(path, cwd)
            || limits.is_own_scratchpad(path, cwd, self.session.as_ref())
            || limits.is_own_memory(path, cwd)
        {
            Ok(())
        } else if limits.may_read(path, cwd) {
            Err(Error::KeptOff(format!(
                "{path} is read-only for this session; write only inside your folders"
            )))
        } else {
            Err(Error::Refused(format!(
                "{path} is outside your folders; write only inside them"
            )))
        }
    }

    pub(crate) fn is_under_git(target: &Path) -> bool {
        target.components().any(|part| {
            matches!(
                part,
                Component::Normal(name)
                    if name.to_str().is_some_and(|n| n.eq_ignore_ascii_case(".git"))
            )
        })
    }

    fn agent_config(target: &Path, own_pad: Option<&Path>) -> Option<&'static str> {
        let path = own_pad
            .and_then(|pad| target.strip_prefix(pad).ok())
            .unwrap_or(target);
        let parts: Vec<String> = path
            .components()
            .filter_map(|part| match part {
                Component::Normal(name) => name.to_str().map(str::to_ascii_lowercase),
                _ => None,
            })
            .collect();
        parts
            .iter()
            .enumerate()
            .find_map(|(i, dir)| Self::agent_entry(dir, parts.get(i + 1).map(String::as_str)))
    }

    fn agent_entry(dir: &str, next: Option<&str>) -> Option<&'static str> {
        match (dir, next) {
            (".gemini", _) => Some(".gemini"),
            (".mcp.json", _) => Some(".mcp.json"),
            (".claude", Some("hooks")) => Some(".claude/hooks"),
            (".claude", Some(n))
                if n.strip_suffix(".json")
                    .is_some_and(|prefix| prefix.starts_with("settings")) =>
            {
                Some(".claude/settings.json")
            }
            (".agents", Some("hooks.json")) => Some(".agents/hooks.json"),
            (".agents", Some("plugins.json")) => Some(".agents/plugins.json"),
            (".agents", Some("skills.json")) => Some(".agents/skills.json"),
            (".agents", Some("agents.json")) => Some(".agents/agents.json"),
            (".agents", Some("rules.json")) => Some(".agents/rules.json"),
            (".agents", Some("agents")) => Some(".agents/agents"),
            (".agents", Some("plugins")) => Some(".agents/plugins"),
            (".agents", Some(n))
                if n.strip_suffix(".json")
                    .is_some_and(|prefix| prefix.starts_with("mcp")) =>
            {
                Some(".agents/mcp.json")
            }
            (".antigravity-plugin" | ".claude-plugin", Some("plugin.json")) => Some("plugin.json"),
            _ => None,
        }
    }

    fn server(&self, raw: &str) -> Result<(), Error> {
        if !self.limits.cli.provider().info().guard_allows_mcp() {
            return Err(Error::KeptOff(
                "PR Watch's sessions do not use MCP tools".into(),
            ));
        }
        let name = raw.to_lowercase();
        let verb = if name.contains("__") {
            name.rsplit("__").next().unwrap_or_default()
        } else {
            name.as_str()
        };
        let github =
            name.contains("github") && GITHUB_WRITES.iter().any(|word| verb.contains(word));
        let jira = name.contains("jira") && JIRA_WRITES.iter().any(|word| verb.contains(word));
        if github || jira {
            return Err("that tool changes GitHub or Jira; PR Watch does that".into());
        }
        Ok(())
    }
}
