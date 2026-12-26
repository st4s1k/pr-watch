use std::path::{Component, Path, PathBuf};

use prw_action::action::Word;
use prw_core::cli::call::Call;
use prw_core::cli::tools::Tools;
use prw_types::hostpath::HostPath;
use prw_types::statedir::StateDir;
use prw_types::ConversationId;
use serde_json::Value;

use crate::bash::BashCall;
use crate::limits::Limits;
use crate::pass::Pass;
use crate::shell::{glob_dir, has_parent_or_glob_traversal, CommandLine, ShellWord};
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
    pub(crate) read_only: bool,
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
            read_only: false,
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
            read_only: self.read_only,
        }
    }

    pub(crate) fn read_only(&self) -> ToolCall<'a> {
        ToolCall {
            parsed: self.parsed.clone(),
            cwd: self.cwd.clone(),
            session: self.session.clone(),
            limits: self.limits,
            state_dir: self.state_dir,
            read_only: true,
        }
    }

    pub(crate) fn check(&self) -> Result<Pass, Error> {
        match &self.parsed.call {
            Call::Shell(command) => {
                let line =
                    CommandLine::parse(command).map_err(|why| self.job_log_hint(command, why))?;
                BashCall {
                    call: self,
                    parts: &line.parts,
                    depth: 0,
                }
                .check()
            }
            Call::Read(path) => self.read(path).map(|()| Pass::Allowed),
            Call::Write(path) => self.write(path).map(|()| Pass::Allowed),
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
        if Limits::is_tokens_path(path, cwd, self.state_dir) {
            return Err(limits.outside_read(path, cwd));
        }
        if limits.may_read(path, cwd)
            || limits.is_own_tool_output(path, cwd, self.session.as_ref())
            || limits.is_own_scratchpad(path, cwd, self.session.as_ref())
        {
            Ok(())
        } else {
            Err(limits.outside_read(path, cwd))
        }
    }

    pub(crate) fn delete(&self, path: &str, glob_prefix: Option<&str>) -> Result<(), Error> {
        if self.read_only {
            return Err(Error::Refused(
                "find -exec runs only read-only commands".into(),
            ));
        }
        if path.is_empty()
            || path.split(['/', '\\']).any(|part| part == "..")
            || (glob_prefix.is_some() && has_parent_or_glob_traversal(path))
        {
            return Err(Error::Refused(format!(
                "{path} cannot be deleted by this session"
            )));
        }
        let dir_buf: String;
        let target_str = match glob_prefix {
            Some("") => {
                return Err(Error::Refused(format!(
                    "{path} is too broad to delete; name a path inside your scratchpad, own job folder, or target/"
                )))
            }
            Some(prefix) => {
                let Some(dir) = glob_dir(prefix) else {
                    return Err(Error::Refused(format!(
                        "{path} cannot be deleted by this session"
                    )));
                };
                dir_buf = dir.to_string();
                dir_buf.as_str()
            }
            None => path,
        };
        self.write(target_str)?;
        let cwd = &self.cwd;
        if self
            .limits
            .is_own_scratchpad(target_str, cwd, self.session.as_ref())
        {
            return Ok(());
        }
        let resolved = crate::limits::resolve(&crate::limits::expand(target_str), cwd);
        if let Some(state_dir) = self.state_dir {
            let jobs = crate::limits::resolve(&state_dir.join("jobs"), cwd);
            if self.limits.owns_folder_under(&jobs, &resolved) {
                return Ok(());
            }
        }
        let mut names: Vec<&str> = resolved
            .components()
            .filter_map(|part| match part {
                Component::Normal(name) => name.to_str(),
                _ => None,
            })
            .collect();
        if glob_prefix.is_none() {
            names.pop();
        }
        if self.limits.spec.builds
            && names.contains(&"target")
            && self.limits.may_write(target_str, cwd)
        {
            Ok(())
        } else {
            Err(Error::KeptOff(format!(
                "{path} cannot be deleted here; delete only inside your scratchpad, own job folder, or under a target/ folder"
            )))
        }
    }

    pub(crate) fn write_from(
        &self,
        dest: &str,
        src: &ShellWord,
        recursive: bool,
    ) -> Result<(), Error> {
        self.write(dest)?;
        let joined = if src.glob_prefix.is_none() {
            let name = Path::new(&src.text)
                .components()
                .next_back()
                .and_then(|part| match part {
                    Component::Normal(name) => name.to_str(),
                    _ => None,
                });
            if let Some(name) = name {
                let full = format!("{}/{name}", dest.trim_end_matches(['/', '\\']));
                self.write(&full)?;
                Some(full)
            } else {
                None
            }
        } else {
            None
        };
        let dir_copy = recursive
            || src.glob_prefix.is_some()
            || src.text == "."
            || src.text.ends_with(['/', '\\'])
            || src.text.ends_with("/.")
            || src.text.ends_with("\\.");
        if dir_copy {
            self.keep_agent_folder(dest)?;
            if let Some(ref full) = joined {
                self.keep_agent_folder(full)?;
            }
        }
        Ok(())
    }

    pub(crate) fn keep_agent_folder(&self, path: &str) -> Result<(), Error> {
        let target = crate::limits::resolve(&crate::limits::expand(path), &self.cwd);
        match Self::agent_parent_dir(&target, self.own_pad().as_deref()) {
            Some(name) => Err(Error::KeptOff(format!(
                "{name} is read by the agent CLI at its start; PR Watch sets it"
            ))),
            None => Ok(()),
        }
    }

    fn own_pad(&self) -> Option<PathBuf> {
        self.limits
            .scratchpad_folder(&self.cwd, self.session.as_ref())
            .map(|pad| crate::limits::resolve(&pad, &self.cwd))
    }

    pub(crate) fn write(&self, path: &str) -> Result<(), Error> {
        if self.read_only {
            return Err(Error::Refused(
                "find -exec runs only read-only commands".into(),
            ));
        }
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
        self.keep_agent_file(path)?;
        if let Some(state_dir) = self.state_dir {
            let root = crate::limits::resolve(&state_dir.join(""), cwd);
            if let Some(rest) = HostPath::strip_prefix(&target, &root) {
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

    pub(crate) fn keep_agent_file(&self, path: &str) -> Result<(), Error> {
        let target = crate::limits::resolve(&crate::limits::expand(path), &self.cwd);
        match Self::agent_config(&target, self.own_pad().as_deref()) {
            Some(name) => Err(Error::KeptOff(format!(
                "{name} is read by the agent CLI at its start; PR Watch sets it"
            ))),
            None => Ok(()),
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

    fn relative_to_pad<'p>(target: &'p Path, own_pad: Option<&Path>) -> std::borrow::Cow<'p, Path> {
        match own_pad.and_then(|pad| HostPath::strip_prefix(target, pad)) {
            Some(rest) => std::borrow::Cow::Owned(rest),
            None => std::borrow::Cow::Borrowed(target),
        }
    }

    fn agent_parent_dir(target: &Path, own_pad: Option<&Path>) -> Option<&'static str> {
        if let Some(dir) = prw_core::claude::folder() {
            if HostPath::same(target, &dir) {
                return Some(".claude");
            }
        }
        let path = Self::relative_to_pad(target, own_pad);
        let last = path.components().next_back().and_then(|part| match part {
            Component::Normal(name) => name.to_str().map(str::to_ascii_lowercase),
            _ => None,
        });
        match last.as_deref() {
            Some(".claude") => Some(".claude"),
            Some(".agents") => Some(".agents"),
            Some(".claude-plugin") => Some(".claude-plugin"),
            Some(".antigravity-plugin") => Some(".antigravity-plugin"),
            _ => None,
        }
    }

    fn agent_config(target: &Path, own_pad: Option<&Path>) -> Option<&'static str> {
        if let Some(dir) = prw_core::claude::folder() {
            if let Some(rest) = HostPath::strip_prefix(target, &dir) {
                let first = rest.components().next().and_then(|part| match part {
                    Component::Normal(name) => name.to_str().map(str::to_ascii_lowercase),
                    _ => None,
                });
                if let Some(found) = Self::agent_entry(".claude", first.as_deref()) {
                    return Some(found);
                }
            }
        }
        let path = Self::relative_to_pad(target, own_pad);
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
