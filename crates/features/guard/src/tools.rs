//! One tool call, Claude Code's hook input: what the tool is, and the rule for it.
use std::path::PathBuf;

use prw_core::action::Word;
use serde_json::Value;

use crate::bash::BashCall;
use crate::limits::Limits;
use crate::pass::Pass;
use crate::shell::Words;
use crate::Error;

const READERS: [&str; 4] = ["Read", "Glob", "Grep", "LS"];
const WRITERS: [&str; 4] = ["Write", "Edit", "MultiEdit", "NotebookEdit"];
/// A tool of an MCP server whose name says it merges, pushes, deletes or changes Jira.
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

/// One tool call of a session, with the limits it runs under.
pub(crate) struct ToolCall<'a> {
    tool: &'a str,
    input: &'a Value,
    /// The folder the call runs in.
    pub(crate) cwd: PathBuf,
    /// The session that runs it, whose own saved output its reads may name.
    pub(crate) session: Option<&'a str>,
    pub(crate) limits: &'a Limits,
}

impl<'a> ToolCall<'a> {
    pub(crate) fn of(call: &'a Value, limits: &'a Limits) -> ToolCall<'a> {
        let cwd = call["cwd"]
            .as_str()
            .map(PathBuf::from)
            .or_else(|| std::env::current_dir().ok())
            .unwrap_or_else(|| PathBuf::from("/"));
        ToolCall {
            tool: call["tool_name"].as_str().unwrap_or_default(),
            input: &call["tool_input"],
            cwd,
            session: call["session_id"].as_str(),
            limits,
        }
    }

    /// Why the call may not run, or how it passes.
    pub(crate) fn check(&self) -> Result<Pass, Error> {
        match self.tool {
            "Bash" | "Monitor" => {
                let command = self.input["command"].as_str().unwrap_or_default();
                let words = Words::split(command).map_err(|why| self.job_log_hint(command, why))?;
                BashCall { call: self, words }.check()
            }
            t if READERS.contains(&t) => self.read().map(|()| Pass::Plain),
            t if WRITERS.contains(&t) => self.write().map(|()| Pass::Plain),
            t if t.starts_with("mcp__") => self.server().map(|()| Pass::Plain),
            _ => Ok(Pass::Plain),
        }
    }

    /// A shell refusal of a command that saves a CI job's log also names the word that does it, where the kind has it.
    fn job_log_hint(&self, command: &str, why: Error) -> Error {
        let saves_a_log = command.contains("/actions/jobs/") && command.contains("/logs");
        match why {
            Error::Shell(line) if saves_a_log && self.limits.spec.has_form(Word::Read, "job") => {
                Error::Shell(format!(
                    "{line}; save a job's log with prw read job <repo> <job-id> <file in your scratchpad>"
                ))
            }
            other => other,
        }
    }

    fn read(&self) -> Result<(), Error> {
        let path = self.input["file_path"]
            .as_str()
            .or(self.input["path"].as_str())
            .unwrap_or(".");
        let (limits, cwd) = (self.limits, &self.cwd);
        if limits.may_read(path, cwd) || limits.is_own_tool_output(path, cwd, self.session) {
            Ok(())
        } else {
            Err(Error::Refused(format!(
                "{path} is outside your folders; read only inside them"
            )))
        }
    }

    fn write(&self) -> Result<(), Error> {
        let path = self.input["file_path"]
            .as_str()
            .or(self.input["notebook_path"].as_str())
            .unwrap_or_default();
        let (limits, cwd) = (self.limits, &self.cwd);
        if !path.is_empty()
            && (limits.may_write(path, cwd)
                || limits.is_own_scratchpad(path, cwd, self.session)
                || limits.is_own_memory(path, cwd))
        {
            Ok(())
        } else {
            Err(Error::Refused(format!(
                "{path} is outside your folders; write only inside them"
            )))
        }
    }

    fn server(&self) -> Result<(), Error> {
        let name = self.tool.to_lowercase();
        let verb = name.rsplit("__").next().unwrap_or_default();
        let github =
            name.contains("github") && GITHUB_WRITES.iter().any(|word| verb.contains(word));
        let jira = name.contains("jira") && JIRA_WRITES.iter().any(|word| verb.contains(word));
        if github || jira {
            return Err("that tool changes GitHub or Jira; PR Watch does that".into());
        }
        Ok(())
    }
}
