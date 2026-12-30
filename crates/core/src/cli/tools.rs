use std::path::PathBuf;

use serde_json::Value;

use crate::cli::agy::Agy;
use crate::cli::call::Call;
use crate::cli::globerror::GlobError;
use crate::cli::globpattern::GlobPattern;
use crate::cli::Cli;

const CLAUDE_WRITES: [&str; 4] = ["Write", "Edit", "MultiEdit", "NotebookEdit"];
const CLAUDE_TASKS: [&str; 10] = [
    "Skill",
    "ToolSearch",
    "TodoWrite",
    "TaskCreate",
    "TaskUpdate",
    "TaskList",
    "TaskGet",
    "TaskOutput",
    "TaskStop",
    "ExitPlanMode",
];
const CLAUDE_HELPERS: [&str; 4] = ["Agent", "Task", "SendMessage", "EnterPlanMode"];

const AGY_READS: [&str; 5] = [
    "read_file",
    "view_file",
    "list_dir",
    "grep_search",
    "find_by_name",
];
const AGY_GLOB_READS: [&str; 2] = ["grep_search", "find_by_name"];
const AGY_WRITES: [&str; 6] = [
    "write_file",
    "edit_file",
    "write_to_file",
    "replace_file_content",
    "multi_replace_file_content",
    "sed_file",
];
const AGY_HELPERS: [&str; 5] = [
    "invoke_subagent",
    "define_subagent",
    "manage_subagents",
    "send_message",
    "enter_plan_mode",
];
const AGY_PATH_KEYS: [&str; 7] = [
    "Path",
    "AbsolutePath",
    "TargetFile",
    "File",
    "DirectoryPath",
    "SearchPath",
    "SearchDirectory",
];

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Tools {
    pub cwd: PathBuf,
    pub session: Option<String>,
    pub name: String,
    pub call: Call,
}

impl Tools {
    pub fn is_tree_search(&self) -> bool {
        matches!(
            self.name.as_str(),
            "Grep" | "Glob" | "grep_search" | "find_by_name"
        )
    }

    pub fn parse(cli: Cli, payload: &Value) -> Tools {
        let cwd = payload["cwd"]
            .as_str()
            .filter(|dir| !dir.is_empty())
            .map(PathBuf::from)
            .or_else(|| std::env::current_dir().ok())
            .unwrap_or_else(|| PathBuf::from("/"));
        cli.provider().parse_tool(payload, cwd)
    }

    pub(crate) fn parse_claude(payload: &Value, cwd: PathBuf) -> Tools {
        let name = payload["tool_name"]
            .as_str()
            .unwrap_or_default()
            .to_string();
        let input = &payload["tool_input"];
        let call = match name.as_str() {
            "Bash" | "Monitor" => {
                Call::Shell(input["command"].as_str().unwrap_or_default().to_string())
            }
            "ScheduleWakeup" | "CronCreate" | "CronDelete" => Call::KeptOff,
            "Read" => Self::read_keys(input, &["file_path", "path"], None),
            "LS" => Self::read_keys(input, &["path", "file_path"], Some(".")),
            "Glob" => GlobPattern::claude_read(input, true),
            "Grep" => GlobPattern::claude_read(input, false),
            t if CLAUDE_WRITES.contains(&t) => {
                Self::write_keys(input, &["file_path", "notebook_path"])
            }
            "WebFetch" => Call::WebFetch(input["url"].as_str().unwrap_or_default().to_string()),
            "AskUserQuestion" => Call::Asks,
            t if CLAUDE_TASKS.contains(&t) => Call::Task,
            t if CLAUDE_HELPERS.contains(&t) => Call::Helper,
            t if t.starts_with("mcp__") => Call::Server(t.to_string()),
            other => Call::Other(other.to_string()),
        };
        Tools {
            cwd,
            session: payload["session_id"].as_str().map(String::from),
            name,
            call,
        }
    }

    pub(crate) fn parse_agy(payload: &Value, cwd: PathBuf) -> Tools {
        let tool = &payload["toolCall"];
        let name = tool["name"].as_str().unwrap_or_default().to_string();
        let args = &tool["args"];
        let call = match name.as_str() {
            "run_command" => {
                Call::Shell(args["CommandLine"].as_str().unwrap_or_default().to_string())
            }
            t if AGY_READS.contains(&t) => Self::agy_read(t, args),
            t if AGY_WRITES.contains(&t) => Self::agy_write(args),
            "call_mcp_tool" => {
                let server = args["ServerName"].as_str().unwrap_or_default();
                let tool_name = args["ToolName"].as_str().unwrap_or_default();
                Call::Server(format!("mcp__{server}__{tool_name}"))
            }
            t if t.starts_with("mcp_") => Call::Server(t.to_string()),
            "ask_question" => Call::Asks,
            "manage_task" | "exit_plan_mode" => Call::Task,
            "schedule" | "search_web" | "update_steps" => Call::KeptOff,
            t if AGY_HELPERS.contains(&t) => Call::Helper,
            other => Call::Other(other.to_string()),
        };
        Tools {
            cwd,
            session: Agy::hook_conversation_id(payload).map(|id| id.as_str().to_string()),
            name,
            call,
        }
    }

    fn read_keys(args: &Value, keys: &[&'static str], fallback: Option<&str>) -> Call {
        match Self::collect_keys(args, keys) {
            Ok(paths) => Self::read_call(paths, fallback),
            Err(err) => Call::Refused(err.to_string()),
        }
    }

    fn write_keys(args: &Value, keys: &[&'static str]) -> Call {
        match Self::collect_keys(args, keys) {
            Ok(paths) => Self::write_call(paths),
            Err(err) => Call::Refused(err.to_string()),
        }
    }

    fn agy_read(tool: &str, args: &Value) -> Call {
        let base_paths = match Self::collect_agy_paths(args) {
            Ok(paths) => paths,
            Err(err) => return Call::Refused(err.to_string()),
        };
        let mut targets = base_paths.clone();
        if AGY_GLOB_READS.contains(&tool) {
            let globs = match Self::collect_agy_globs(args) {
                Ok(globs) => globs,
                Err(err) => return Call::Refused(err.to_string()),
            };
            if base_paths.is_empty() {
                for raw in &globs {
                    if let Err(err) = GlobPattern::expand_against(raw, ".") {
                        return Call::Refused(err.to_string());
                    }
                }
                return Call::Read(String::new());
            }
            for raw in &globs {
                for base in &base_paths {
                    let expanded = match GlobPattern::expand_against(raw, base) {
                        Ok(expanded) => expanded,
                        Err(err) => return Call::Refused(err.to_string()),
                    };
                    for target in expanded {
                        Self::push_unique(&mut targets, target);
                    }
                }
            }
        }
        Self::read_call(targets, None)
    }

    fn agy_write(args: &Value) -> Call {
        match Self::collect_agy_paths(args) {
            Ok(paths) => Self::write_call(paths),
            Err(err) => Call::Refused(err.to_string()),
        }
    }

    fn collect_agy_paths(args: &Value) -> Result<Vec<String>, GlobError> {
        let mut paths = Self::collect_keys(args, &AGY_PATH_KEYS)?;
        for path in Self::collect_string_or_list(args, "Paths")? {
            Self::push_unique(&mut paths, path);
        }
        Ok(paths)
    }

    fn collect_agy_globs(args: &Value) -> Result<Vec<String>, GlobError> {
        let mut globs = Self::collect_keys(args, &["Pattern"])?;
        for glob in Self::collect_string_or_list(args, "Includes")? {
            Self::push_unique(&mut globs, glob);
        }
        Ok(globs)
    }

    fn collect_keys(args: &Value, keys: &[&'static str]) -> Result<Vec<String>, GlobError> {
        let mut out = Vec::new();
        for &key in keys {
            let value = &args[key];
            if value.is_null() {
                continue;
            }
            let raw = value.as_str().ok_or(GlobError::NotString(key))?;
            if !raw.is_empty() {
                Self::push_unique(&mut out, raw.to_string());
            }
        }
        Ok(out)
    }

    fn collect_string_or_list(args: &Value, key: &'static str) -> Result<Vec<String>, GlobError> {
        let value = &args[key];
        match value {
            Value::Null => Ok(Vec::new()),
            Value::String(raw) => {
                if raw.is_empty() {
                    Ok(Vec::new())
                } else {
                    Ok(vec![raw.clone()])
                }
            }
            Value::Array(items) => {
                let mut out = Vec::new();
                for item in items {
                    let raw = item.as_str().ok_or(GlobError::NotStrings(key))?;
                    if !raw.is_empty() {
                        Self::push_unique(&mut out, raw.to_string());
                    }
                }
                Ok(out)
            }
            _ => Err(GlobError::NotStrings(key)),
        }
    }

    fn read_call(mut paths: Vec<String>, fallback: Option<&str>) -> Call {
        match paths.len() {
            0 => Call::Read(fallback.unwrap_or_default().to_string()),
            1 => Call::Read(paths.pop().unwrap_or_default()),
            _ => Call::ReadMany(paths),
        }
    }

    fn write_call(mut paths: Vec<String>) -> Call {
        match paths.len() {
            0 => Call::Write(String::new()),
            1 => Call::Write(paths.pop().unwrap_or_default()),
            _ => Call::WriteMany(paths),
        }
    }

    fn push_unique(out: &mut Vec<String>, item: String) {
        if !out.contains(&item) {
            out.push(item);
        }
    }
}
