use std::collections::HashSet;
use std::path::{Component, Path, PathBuf};

use prw_action::action::Word;
use prw_core::cli::call::Call;
use prw_core::cli::tools::Tools;
use prw_core::sessionskills::SessionSkills;
use prw_types::hostpath::HostPath;
use prw_types::statedir::StateDir;
use prw_types::ConversationId;
use serde_json::Value;

use crate::bash::BashCall;
use crate::limits::Limits;
use crate::pass::Pass;
use crate::shell::{glob_dir, CommandLine, ShellWord};
use crate::Error;

const MCP_READ_VERBS: [&str; 9] = [
    "get", "list", "search", "read", "fetch", "find", "lookup", "view", "show",
];
const MCP_WRITE_WORDS: [&str; 26] = [
    "create",
    "update",
    "delete",
    "edit",
    "merge",
    "push",
    "write",
    "post",
    "send",
    "add",
    "assign",
    "transition",
    "approve",
    "dismiss",
    "close",
    "reopen",
    "remove",
    "set",
    "put",
    "patch",
    "execute",
    "run",
    "drop",
    "modify",
    "fork",
    "submit",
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
        if self.limits.read_only {
            return match &self.parsed.call {
                Call::Read(path) => self.read(path).map(|()| Pass::Allowed),
                Call::ReadMany(paths) => self.read_many(paths).map(|()| Pass::Allowed),
                Call::Refused(why) => Err(Error::Refused(why.clone())),
                Call::Shell(_)
                | Call::Write(_)
                | Call::WriteMany(_)
                | Call::Server(_)
                | Call::WebFetch(_)
                | Call::Asks
                | Call::Task
                | Call::Helper
                | Call::KeptOff
                | Call::Other(_) => Err(Error::KeptOff(format!(
                    "PR Watch's read-only turns do not use {}",
                    self.parsed.name
                ))),
            };
        }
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
            Call::ReadMany(paths) => self.read_many(paths).map(|()| Pass::Allowed),
            Call::Write(path) => self.write(path).map(|()| Pass::Allowed),
            Call::WriteMany(paths) => self.write_many(paths).map(|()| Pass::Allowed),
            Call::Server(name) => self.server(name).map(|()| Pass::Plain),
            Call::WebFetch(url) => self.web_fetch(url).map(|()| Pass::Plain),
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
            Call::KeptOff => Err(Error::KeptOff(format!(
                "PR Watch's sessions do not use {}",
                self.parsed.name
            ))),
            Call::Other(_) => Err(Error::Refused(format!(
                "PR Watch's sessions do not use {}",
                self.parsed.name
            ))),
            Call::Refused(why) => Err(Error::Refused(why.clone())),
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

    pub(crate) fn may_read(&self, path: &str) -> bool {
        self.limits.may_read_in(path, &self.cwd, self.state_dir)
    }

    pub(crate) fn read(&self, path: &str) -> Result<(), Error> {
        let (limits, cwd) = (self.limits, &self.cwd);
        if path.is_empty() {
            return Err(Error::Refused(
                "missing path; read only inside your folders".into(),
            ));
        }
        if Limits::is_tokens_path(path, cwd, self.state_dir)
            || (limits.read_only && Limits::has_tokens_component(path, cwd))
            || (self.parsed.is_tree_search()
                && Limits::contains_tokens_dir(path, cwd, self.state_dir))
        {
            return Err(limits.outside_read(path, cwd));
        }
        if self.may_read(path)
            || limits.is_own_tool_output(path, cwd, self.session.as_ref())
            || limits.is_own_scratchpad(path, cwd, self.session.as_ref())
        {
            Ok(())
        } else {
            Err(limits.outside_read(path, cwd))
        }
    }

    fn read_many(&self, paths: &[String]) -> Result<(), Error> {
        if paths.is_empty() {
            return Err(Error::Refused(
                "missing path; read only inside your folders".into(),
            ));
        }
        for path in paths {
            self.read(path)?;
        }
        Ok(())
    }

    fn write_many(&self, paths: &[String]) -> Result<(), Error> {
        if paths.is_empty() {
            return Err(Error::Refused(
                "missing path; write only inside your folders".into(),
            ));
        }
        for path in paths {
            self.write(path)?;
        }
        Ok(())
    }

    fn web_fetch(&self, url: &str) -> Result<(), Error> {
        if self.limits.spec.web.is_empty() {
            return Err(Error::KeptOff(format!(
                "PR Watch's sessions do not use {}",
                self.parsed.name
            )));
        }
        let Some(host) = Self::url_host(url) else {
            return Err(Error::Refused(format!(
                "WebFetch URL {url} is not on an allowed host"
            )));
        };
        let host = host.to_ascii_lowercase();
        let allowed = self
            .limits
            .spec
            .web
            .iter()
            .any(|site| host == *site || host.ends_with(&format!(".{site}")));
        if allowed {
            Ok(())
        } else {
            Err(Error::Refused(format!(
                "WebFetch host {host} is not allowed for this session"
            )))
        }
    }

    fn url_host(url: &str) -> Option<&str> {
        let rest = url
            .strip_prefix("https://")
            .or_else(|| url.strip_prefix("http://"))?;
        let authority = rest.split(['/', '?', '#']).next()?;
        if authority.is_empty() || authority.contains('@') || authority.contains('\\') {
            return None;
        }
        let host = authority.split(':').next()?;
        (!host.is_empty()).then_some(host)
    }

    pub(crate) fn delete(&self, word: &ShellWord) -> Result<(), Error> {
        let path = word.text.as_str();
        let glob_prefix = word.glob_prefix.as_deref();
        if self.read_only {
            return Err(Error::Refused(
                "find -exec runs only read-only commands".into(),
            ));
        }
        if path.is_empty()
            || path.split(['/', '\\']).any(|part| part == "..")
            || (glob_prefix.is_some() && word.has_parent_or_glob_traversal())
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
        let resolved = crate::limits::resolve(&crate::limits::expand(target_str), &self.cwd);
        if !self.may_delete_resolved(target_str, &resolved, glob_prefix.is_some()) {
            return Err(Error::KeptOff(format!(
                "{path} cannot be deleted here; delete only inside your scratchpad, own job folder, or under a target/ folder"
            )));
        }
        if glob_prefix.is_some() {
            self.check_delete_symlinks_under(target_str, path, word.is_multi_segment_glob())?;
        }
        Ok(())
    }

    fn may_delete_resolved(&self, target_str: &str, resolved: &Path, is_glob: bool) -> bool {
        let cwd = &self.cwd;
        if self
            .limits
            .is_own_scratchpad(target_str, cwd, self.session.as_ref())
        {
            return true;
        }
        if let Some(state_dir) = self.state_dir {
            let jobs = crate::limits::resolve(&state_dir.join("jobs"), cwd);
            if self.limits.owns_folder_under(&jobs, resolved) {
                return true;
            }
        }
        let mut names: Vec<&str> = resolved
            .components()
            .filter_map(|part| match part {
                Component::Normal(name) => name.to_str(),
                _ => None,
            })
            .collect();
        if !is_glob {
            names.pop();
        }
        self.limits.spec.builds
            && names.contains(&"target")
            && self.limits.may_write(target_str, cwd)
    }

    fn walk_symlinks_under(
        &self,
        dir_str: &str,
        recursive: bool,
        mut on_link: impl FnMut(&Path, Option<&Path>) -> Result<(), Error>,
    ) -> Result<(), Error> {
        #[cfg(test)]
        SYMLINK_WALKS.with(|count| count.set(count.get() + 1));
        let root = crate::limits::resolve(&crate::limits::expand(dir_str), &self.cwd);
        if !root.is_dir() {
            return Ok(());
        }
        let mut visited = HashSet::from([root.clone()]);
        let mut stack = vec![root];
        while let Some(dir) = stack.pop() {
            let Ok(entries) = std::fs::read_dir(&dir) else {
                continue;
            };
            for entry in entries.flatten() {
                let Ok(kind) = entry.file_type() else {
                    continue;
                };
                let path = entry.path();
                if kind.is_symlink() || SessionSkills::is_link(&path) {
                    let resolved = path
                        .to_str()
                        .map(|s| crate::limits::resolve(&crate::limits::expand(s), &self.cwd));
                    on_link(&path, resolved.as_deref())?;
                    if recursive {
                        if let Some(target) = resolved.filter(|t| t.is_dir()) {
                            if visited.insert(target.clone()) {
                                stack.push(target);
                            }
                        }
                    }
                } else if recursive
                    && kind.is_dir()
                    && !entry
                        .file_name()
                        .to_str()
                        .is_some_and(|name| name.eq_ignore_ascii_case(".git"))
                    && visited.insert(path.clone())
                {
                    stack.push(path);
                }
            }
        }
        Ok(())
    }

    pub(crate) fn check_read_link_path(&self, path: &Path, raw_arg: &str) -> Result<(), Error> {
        let Some(link_str) = path.to_str() else {
            return Err(self.limits.outside_read(raw_arg, &self.cwd));
        };
        if Limits::contains_tokens_dir(link_str, &self.cwd, self.state_dir)
            || self.read(link_str).is_err()
        {
            return Err(self.limits.outside_read(raw_arg, &self.cwd));
        }
        Ok(())
    }

    pub(crate) fn check_read_symlinks_under(
        &self,
        dir_str: &str,
        raw_arg: &str,
        recursive: bool,
    ) -> Result<(), Error> {
        self.walk_symlinks_under(dir_str, recursive, |path, _| {
            self.check_read_link_path(path, raw_arg)
        })
    }

    pub(crate) fn check_delete_link_path(
        &self,
        path: &Path,
        resolved: Option<&Path>,
        raw_arg: &str,
    ) -> Result<(), Error> {
        let Some((link_str, resolved)) = path.to_str().zip(resolved) else {
            return Err(Error::KeptOff(format!(
                "{raw_arg} reaches a symlink that cannot be deleted here"
            )));
        };
        if Limits::is_tokens_path(link_str, &self.cwd, self.state_dir)
            || Limits::contains_tokens_dir(link_str, &self.cwd, self.state_dir)
            || self.write(link_str).is_err()
            || !self.may_delete_resolved(link_str, resolved, true)
        {
            return Err(Error::KeptOff(format!(
                "{raw_arg} reaches a symlink that cannot be deleted here"
            )));
        }
        Ok(())
    }

    fn check_delete_symlinks_under(
        &self,
        dir_str: &str,
        raw_arg: &str,
        recursive: bool,
    ) -> Result<(), Error> {
        self.walk_symlinks_under(dir_str, recursive, |path, resolved| {
            self.check_delete_link_path(path, resolved, raw_arg)
        })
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
        } else if self.may_read(path) {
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
            (".claude", Some("skills")) => Some(".claude/skills"),
            (".claude", Some("agents")) => Some(".claude/agents"),
            (".claude", Some("commands")) => Some(".claude/commands"),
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
            (".agents", Some("skills")) => Some(".agents/skills"),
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
        if Self::is_read_only_mcp(raw) {
            Ok(())
        } else {
            Err(Error::KeptOff(format!(
                "PR Watch's sessions allow only read-only MCP tools; {raw} is not allowed"
            )))
        }
    }

    fn is_read_only_mcp(raw: &str) -> bool {
        let Some(tool) = raw
            .split_once("__")
            .and_then(|(_, rest)| rest.rsplit_once("__"))
            .map(|(_, tool)| tool)
        else {
            return false;
        };
        let words = Self::mcp_words(tool);
        let Some((first, rest)) = words.split_first() else {
            return false;
        };
        MCP_READ_VERBS.iter().any(|verb| verb == first)
            && !rest
                .iter()
                .any(|word| MCP_WRITE_WORDS.iter().any(|bad| bad == word))
    }

    fn mcp_words(tool: &str) -> Vec<String> {
        let mut words = Vec::new();
        let mut current = String::new();
        for ch in tool.chars() {
            if matches!(ch, '_' | '-') {
                if !current.is_empty() {
                    words.push(std::mem::take(&mut current));
                }
            } else if ch.is_ascii_uppercase() {
                if !current.is_empty() {
                    words.push(std::mem::take(&mut current));
                }
                current.push(ch.to_ascii_lowercase());
            } else {
                current.push(ch.to_ascii_lowercase());
            }
        }
        if !current.is_empty() {
            words.push(current);
        }
        words
    }
}

#[cfg(test)]
thread_local! {
    static SYMLINK_WALKS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

#[cfg(test)]
fn reset_symlink_walks() {
    SYMLINK_WALKS.with(|count| count.set(0));
}

#[cfg(test)]
fn symlink_walks() -> usize {
    SYMLINK_WALKS.with(std::cell::Cell::get)
}

#[cfg(test)]
#[path = "tests/tools.rs"]
mod tests;
