use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};

use prw_core::cli::guardreply::GuardReply;
use prw_core::cli::Cli;
use prw_errors::Record;
use prw_store::store;
use prw_types::statedir::StateDir;
use serde_json::{json, Value};

use crate::limits::{Limits, Locate, Place};
use crate::pass::{Hook, Pass};
use crate::refused::Refused;
use crate::tools::ToolCall;
use crate::Error;

pub(crate) const KINDS: [&str; 6] = ["review", "fix", "conflict", "check", "plan", "build"];

static WORLDS: AtomicUsize = AtomicUsize::new(0);

pub(crate) struct World {
    root: PathBuf,
    pub state_dir: StateDir,
}

pub(crate) struct Said {
    pub code: i32,
    pub err: String,
}

impl Drop for World {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.root);
    }
}

pub(crate) fn no_cache(_: &str, _: &str, _: &Path) -> Option<&'static str> {
    None
}

pub(crate) fn nowhere(_: &Path) -> Option<Place> {
    None
}

fn placed(path: &Path) -> Option<Place> {
    let parts: Vec<_> = path
        .components()
        .map(std::path::Component::as_os_str)
        .collect();
    let has = |name: &str| parts.iter().any(|part| *part == name);
    if has("checkouts") {
        Some(Place::Checkouts)
    } else if parts.windows(2).any(|two| two == [".pr-watch", "tickets"]) {
        Some(Place::TicketNotes)
    } else {
        has("team-repo-auth").then(|| Place::Watched("acme/team-repo-auth".into()))
    }
}

pub(crate) fn untracked(_: &Path) -> bool {
    false
}

pub(crate) fn no_wait(_: &StateDir, _: &str) {}

fn tracked_only(path: &Path) -> bool {
    path.file_name()
        .is_some_and(|name| name.to_str().is_some_and(|n| n.starts_with("tracked.")))
}

pub(crate) fn bash_path(path: &str) -> String {
    path.replace('\\', "/")
}

pub(crate) fn world() -> (World, String) {
    let n = WORLDS.fetch_add(1, Ordering::Relaxed);
    let root = std::env::temp_dir().join(format!("prw-guard-{}-{n}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let work = root.join("work");
    std::fs::create_dir_all(&work).unwrap();
    std::fs::write(work.join("a.txt"), "a\n").unwrap();
    let state_dir = StateDir::new(root.join("state"));
    std::fs::create_dir_all(root.join("state")).unwrap();
    std::fs::write(
        state_dir.config(),
        json!({"notifications": false}).to_string(),
    )
    .unwrap();
    let folder = work.to_string_lossy().into_owned();
    (World { root, state_dir }, folder)
}

pub(crate) fn limits(kind: &str, folder: &str, jira_keys: &[&str]) -> String {
    json!({"kind": kind, "folders": [folder], "jira_keys": jira_keys}).to_string()
}

pub(crate) fn pass(s: &World, limits: &str, folder: &str, command: &str) -> Result<Pass, Error> {
    pass_call(s, limits, &bash_call(folder, command))
}

pub(crate) fn pass_call(s: &World, limits: &str, call: &Value) -> Result<Pass, Error> {
    let limits = Limits::parse(Cli::Claude, limits, no_cache, nowhere, untracked).unwrap();
    ToolCall::of(call, &limits, Some(&s.state_dir)).check()
}

fn bash_call(folder: &str, command: &str) -> Value {
    json!({"tool_name": "Bash", "tool_input": {"command": command}, "cwd": folder})
}

fn hook_for(cli: Cli, locate: Locate, s: &World, limits: &str, call: &Value) -> Said {
    let limits = Limits::parse(cli, limits, no_cache, locate, untracked).unwrap();
    let state_dir = Some(&s.state_dir);
    match ToolCall::of(call, &limits, state_dir).check() {
        Ok(_) => Said {
            code: 0,
            err: String::new(),
        },
        Err(line) => {
            Refused {
                kind: limits.kind.word(),
                call,
                line: &line,
                state_dir,
            }
            .told(&prw_errors::ErrorLog);
            Said {
                code: 2,
                err: format!("PR Watch's guard: {line}.\n"),
            }
        }
    }
}

pub(crate) fn hook(s: &World, limits: &str, call: &Value) -> Said {
    hook_for(Cli::Claude, nowhere, s, limits, call)
}

pub(crate) fn agy_hook(s: &World, limits: &str, call: &Value) -> Said {
    hook_for(Cli::Agy, nowhere, s, limits, call)
}

pub(crate) fn bash(s: &World, limits: &str, folder: &str, command: &str) -> Said {
    hook(s, limits, &bash_call(folder, command))
}

pub(crate) fn bash_placed(s: &World, limits: &str, folder: &str, command: &str) -> Said {
    hook_for(Cli::Claude, placed, s, limits, &bash_call(folder, command))
}

pub(crate) fn bash_tracking(s: &World, limits: &str, folder: &str, command: &str) -> Said {
    let limits = Limits::parse(Cli::Claude, limits, no_cache, nowhere, tracked_only).unwrap();
    let call = bash_call(folder, command);
    match ToolCall::of(&call, &limits, Some(&s.state_dir)).check() {
        Ok(_) => Said {
            code: 0,
            err: String::new(),
        },
        Err(line) => Said {
            code: 2,
            err: format!("PR Watch's guard: {line}.\n"),
        },
    }
}

pub(crate) fn refused(said: &Said) -> bool {
    said.code == 2 && said.err.lines().count() == 1 && !said.err.trim().is_empty()
}

pub(crate) fn raw_hook(
    cli: Cli,
    s: &World,
    limits: &str,
    reader: &mut dyn std::io::Read,
) -> GuardReply {
    Hook {
        cli,
        limits,
        in_cache: no_cache,
        locate: nowhere,
        tracked: untracked,
        wait: no_wait,
        errors: &prw_errors::ErrorLog,
    }
    .run(reader, Some(&s.state_dir))
}

pub(crate) fn raw_hook_panicking(
    cli: Cli,
    s: &World,
    limits: &str,
    reader: &mut dyn std::io::Read,
) -> GuardReply {
    Hook {
        cli,
        limits,
        in_cache: no_cache,
        locate: nowhere,
        tracked: untracked,
        wait: no_wait,
        errors: &prw_errors::ErrorLog,
    }
    .run_with_judge(reader, Some(&s.state_dir), |_, _, _| {
        panic!("judge blew up");
    })
}

pub(crate) fn records(s: &World) -> Vec<Value> {
    let conn = store::open(&s.state_dir.db()).unwrap();
    Record::list(&conn, true)
        .unwrap()
        .into_iter()
        .map(|record| {
            json!({
                "severity": record.severity,
                "source": record.source,
                "message": record.message,
                "detail": record.detail,
                "fixHint": record.fix_hint,
                "count": record.count,
                "notice": record.notice,
            })
        })
        .collect()
}

pub(crate) fn refusal_records(s: &World) -> usize {
    records(s)
        .into_iter()
        .filter(|record| {
            !record["message"]
                .as_str()
                .is_some_and(|message| message.starts_with("Steps the guard refused"))
        })
        .count()
}

pub(crate) fn week_records(s: &World) -> Vec<Value> {
    records(s)
        .into_iter()
        .filter(|record| {
            record["message"]
                .as_str()
                .is_some_and(|message| message.starts_with("Steps the guard refused"))
        })
        .collect()
}

pub(crate) fn refusal_record(s: &World, step: &str) -> Value {
    records(s)
        .into_iter()
        .filter(|record| {
            !record["message"]
                .as_str()
                .is_some_and(|message| message.starts_with("Steps the guard refused"))
        })
        .find(|record| {
            record["message"]
                .as_str()
                .is_some_and(|message| message.contains(step))
        })
        .unwrap_or_else(|| panic!("no record of {step}"))
}

pub(crate) fn nothing_to_add(s: &World, step: &str) -> String {
    let record = refusal_record(s, step);
    assert_eq!(record["severity"], "info", "{record}");
    let hint = record["fixHint"].as_str().unwrap_or_default().to_string();
    assert!(hint.contains("nothing is to add"), "{hint}");
    assert!(!hint.contains("lacks it"), "{hint}");
    hint
}

impl World {
    pub(crate) fn work_dir(&self) -> PathBuf {
        self.root.join("work")
    }

    pub(crate) fn job_dir(&self) -> PathBuf {
        let dir = self.state_dir.join("jobs").join("job-1");
        let _ = std::fs::create_dir_all(&dir);
        dir
    }

    pub(crate) fn other_job_dir(&self) -> PathBuf {
        let dir = self.state_dir.join("jobs").join("job-2");
        let _ = std::fs::create_dir_all(&dir);
        dir
    }

    pub(crate) fn scratchpad_for(cli: Cli, cwd: &Path, session: &str) -> PathBuf {
        cli.provider()
            .scratchpad_folder(cwd, session.parse::<prw_types::ConversationId>().ok())
            .expect("scratchpad folder")
    }

    pub(crate) fn target_dir(&self) -> PathBuf {
        let dir = self.work_dir().join("target");
        let _ = std::fs::create_dir_all(&dir);
        dir
    }
}

pub(crate) fn outside_dir() -> String {
    if cfg!(windows) {
        "C:/prw-guard-outside".into()
    } else {
        "/var/prw-guard-outside".into()
    }
}

pub(crate) fn read_dir() -> String {
    if cfg!(windows) {
        "C:/prw-guard-read".into()
    } else {
        "/var/prw-guard-read".into()
    }
}

pub(crate) fn notes_dir() -> String {
    if cfg!(windows) {
        "C:/prw-guard-notes".into()
    } else {
        "/var/prw-guard-notes".into()
    }
}

pub(crate) fn home_dir() -> String {
    "~/prw-guard-home".into()
}

pub(crate) fn limits_full(s: &World, kind: &str) -> String {
    let work = s.work_dir().to_string_lossy().into_owned();
    let job = s.job_dir().to_string_lossy().into_owned();
    let read_only = read_dir();
    let notes = notes_dir();
    let prw = if kind == "review" {
        "pr-watch"
    } else {
        "ticket-workflow"
    };
    let (folders, read, jira_keys, tickets_dir): (Vec<String>, Vec<String>, Vec<&str>, String) =
        match kind {
            "review" => (vec![job], vec![work, read_only], vec![], notes),
            "fix" => (
                vec![work],
                vec![read_only, notes],
                vec!["PRJ-1"],
                String::new(),
            ),
            "plan" | "build" | "local" => (
                vec![work, notes],
                vec![read_only],
                vec!["PRJ-1"],
                String::new(),
            ),
            "conflict" | "check" => (vec![work], vec![read_only], vec!["PRJ-1"], String::new()),
            _ => (vec![work], vec![read_only], vec![], String::new()),
        };
    json!({
        "kind": kind,
        "folders": folders,
        "read": read,
        "jira_keys": jira_keys,
        "tickets_dir": tickets_dir,
        "prw": prw,
    })
    .to_string()
}

pub(crate) fn claude_tool(tool: &str, arg: &str, cwd: &str, session: &str) -> Value {
    let input = match tool {
        "Bash" | "Monitor" => json!({"command": arg}),
        "Read" | "Write" | "Edit" => json!({"file_path": arg}),
        _ => json!({"arg": arg}),
    };
    json!({
        "tool_name": tool,
        "tool_input": input,
        "cwd": cwd,
        "session_id": session,
    })
}

pub(crate) fn agy_tool(tool: &str, arg: &str, cwd: &str, session: &str) -> Value {
    let input = match tool {
        "run_command" => json!({"CommandLine": arg, "Cwd": cwd}),
        "read_file" => json!({"AbsolutePath": arg}),
        "edit_file" | "write_file" => json!({"TargetFile": arg}),
        "call_mcp_tool" => {
            let (server, name) = arg.split_once(' ').unwrap_or((arg, "call"));
            json!({"ServerName": server, "ToolName": name})
        }
        _ => serde_json::from_str::<Value>(arg).unwrap_or_else(|_| json!({"arg": arg})),
    };
    json!({
        "toolCall": {"name": tool, "args": input},
        "conversationId": session,
        "cwd": cwd,
    })
}

pub(crate) fn mcp_call(cli: Cli, server: &str, tool_name: &str, cwd: &str, session: &str) -> Value {
    match cli {
        Cli::Claude => claude_tool(&format!("mcp__{server}__{tool_name}"), "", cwd, session),
        Cli::Agy => agy_tool(
            "call_mcp_tool",
            &format!("{server} {tool_name}"),
            cwd,
            session,
        ),
    }
}

pub(crate) fn tool_call_for(cli: Cli, tool: &str, arg: &str, cwd: &str, session: &str) -> Value {
    match cli {
        Cli::Claude => claude_tool(tool, arg, cwd, session),
        Cli::Agy => agy_tool(tool, arg, cwd, session),
    }
}

pub(crate) fn check_for(cli: Cli, s: &World, limits: &str, call: &Value) -> Said {
    let limits = Limits::parse(cli, limits, no_cache, nowhere, untracked).unwrap();
    match ToolCall::of(call, &limits, Some(&s.state_dir)).check() {
        Ok(_) => Said {
            code: 0,
            err: String::new(),
        },
        Err(line) => Said {
            code: 2,
            err: format!("PR Watch's guard: {line}.\n"),
        },
    }
}
