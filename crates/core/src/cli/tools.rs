use std::path::PathBuf;

use serde_json::Value;

use crate::cli::agy::Agy;
use crate::cli::call::Call;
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
            "Read" => Call::Read(
                input["file_path"]
                    .as_str()
                    .or(input["path"].as_str())
                    .unwrap_or_default()
                    .to_string(),
            ),
            "LS" => Call::Read(
                input["path"]
                    .as_str()
                    .or(input["file_path"].as_str())
                    .filter(|p| !p.is_empty())
                    .unwrap_or(".")
                    .to_string(),
            ),
            "Glob" => GlobPattern::claude_read(input, true),
            "Grep" => GlobPattern::claude_read(input, false),
            t if CLAUDE_WRITES.contains(&t) => Call::Write(
                input["file_path"]
                    .as_str()
                    .or(input["notebook_path"].as_str())
                    .unwrap_or_default()
                    .to_string(),
            ),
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
            t if AGY_READS.contains(&t) => {
                Call::Read(Self::agy_path(args).unwrap_or_default().to_string())
            }
            t if AGY_WRITES.contains(&t) => {
                Call::Write(Self::agy_path(args).unwrap_or_default().to_string())
            }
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

    fn agy_path(args: &Value) -> Option<&str> {
        AGY_PATH_KEYS
            .iter()
            .find_map(|key| args[*key].as_str())
            .filter(|path| !path.is_empty())
    }
}
