// `board-window topics prompt <tools>`: the UserPromptSubmit hook, a prompt naming one open topic titles the chat.
// `board-window topics start <tools>`: the SessionStart hook (startup|clear) for chats in the pr-watch clone. It hands
// Claude the open topics, one line each (dev/topics/*.md), and /settle's hand-over once. After /clear it also has
// "resume" typed into the chat (settle.rs send), so the maintainer types only /clear. Reading a topic file names the
// chat after it (the devboard hook). The maintainer (2026-11-01): "notes could be split in separate files by
// topics/threads"; (2026-11-02) "Cut it to what /settle lacks". Any error: nothing printed, exit 0.
use serde_json::{json, Value};
use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::Command;

/// One open topic: its file name, its one line and its state
pub struct Topic {
    pub name: String,
    pub line: String,
    pub state: String,
}

/// The topic files as /settle writes them: "# <name>", one line, "State: <s>. Opened: <date>"
fn parse(stem: &str, text: &str) -> Topic {
    let (mut name, mut line, mut state) = (stem.to_string(), String::new(), String::new());
    let mut named = false;
    for l in text.lines().map(str::trim).filter(|l| !l.is_empty()) {
        if let Some(n) = l.strip_prefix("# ").filter(|_| !named) {
            name = n.trim().to_string();
            named = true;
        } else if let Some(at) = l.find("State:").filter(|_| state.is_empty()) {
            let s = &l[at + 6..];
            state = s.split(". Opened").next().unwrap_or(s).trim().to_string();
            if line.is_empty() && at > 0 {
                line = l[..at].trim().to_string();
            }
        } else if line.is_empty() {
            line = l.to_string();
        }
    }
    Topic { name, line, state }
}

/// The open topics: dev/topics/*.md, never done/, sorted by name
pub fn open(tools: &Path) -> Vec<Topic> {
    let mut files: Vec<PathBuf> = fs::read_dir(tools.join("topics"))
        .map(|d| d.flatten().map(|e| e.path()).collect())
        .unwrap_or_default();
    files.retain(|p| p.is_file() && p.extension().is_some_and(|e| e == "md"));
    files.sort();
    files
        .iter()
        .filter_map(|p| Some(parse(p.file_stem()?.to_str()?, &fs::read_to_string(p).ok()?)))
        .collect()
}

pub fn list(topics: &[Topic]) -> String {
    if topics.is_empty() {
        return "No open topics.".to_string();
    }
    let lines: Vec<String> = topics.iter().map(|t| format!("- {}: {} ({})", t.name, t.line, t.state)).collect();
    lines.join("\n")
}

/// The chat's name from Claude Code's records: by its id, else the record of the nearest parent process
pub fn own_name(sessions_dir: &Path, session_id: &str, ancestors: &[u32]) -> String {
    let records: Vec<Value> = fs::read_dir(sessions_dir)
        .map(|d| d.flatten().filter_map(|e| serde_json::from_str(&fs::read_to_string(e.path()).ok()?).ok()).collect())
        .unwrap_or_default();
    let name_of = |r: &Value| r["name"].as_str().unwrap_or("").to_string();
    if let Some(r) = records.iter().find(|r| !session_id.is_empty() && r["sessionId"] == session_id) {
        return name_of(r);
    }
    ancestors
        .iter()
        .find_map(|pid| records.iter().find(|r| r["pid"].as_u64() == Some(*pid as u64)))
        .map(name_of)
        .unwrap_or_default()
}

/// Claude Code's session records folder
pub fn sessions_dir() -> PathBuf {
    let base = std::env::var("CLAUDE_CONFIG_DIR").map(PathBuf::from).unwrap_or_else(|_| {
        PathBuf::from(std::env::var("HOME").unwrap_or_default()).join(".claude")
    });
    base.join("sessions")
}

/// This hook's parent processes, nearest first: the Claude chat that ran it is one of them
pub fn ancestors() -> Vec<u32> {
    let mut found = Vec::new();
    let mut pid = unsafe { libc::getppid() } as u32;
    while pid > 1 && found.len() < 12 {
        found.push(pid);
        let out = Command::new("/bin/ps").args(["-o", "ppid=", "-p", &pid.to_string()]).output();
        pid = out.ok().and_then(|o| String::from_utf8_lossy(&o.stdout).trim().parse().ok()).unwrap_or(0);
    }
    found
}

const RESUME_WORDS: &str = "The maintainer ran /clear; this hook types \"resume\" for them in a moment. This chat's \
crons outlive /clear (CronList shows them): what they check needs no checking again now. Answer in a few short lines, \
then go on.";

/// What the hook hands Claude, in order: the /clear words, the hand-over, the list, how to pick
pub fn context(source: &str, handover: &str, topics: &[Topic]) -> String {
    let mut parts = Vec::new();
    if source == "clear" {
        parts.push(RESUME_WORDS.to_string());
    }
    if !handover.trim().is_empty() {
        parts.push(format!("The hand-over of /settle (answer the maintainer's message in it first):\n\n{handover}"));
    }
    parts.push(format!("Open topics:\n{}", list(topics)));
    parts.push("Name one, and this chat takes its name: read only dev/topics/<name>.md.".to_string());
    parts.join("\n\n")
}

fn start(tools: &Path) -> Option<()> {
    let mut input = String::new();
    std::io::stdin().read_to_string(&mut input).ok()?;
    let hook: Value = serde_json::from_str(&input).ok()?;
    let source = hook["source"].as_str().unwrap_or("");
    let handover_file = tools.join("state/settle-handover.md");
    let handover = fs::read_to_string(&handover_file).unwrap_or_default();
    let text = context(source, &handover, &open(tools));
    println!("{}", json!({ "hookSpecificOutput": { "hookEventName": "SessionStart", "additionalContext": text } }));
    let _ = fs::remove_file(&handover_file);
    if source == "clear" {
        let name = own_name(&sessions_dir(), hook["session_id"].as_str().unwrap_or(""), &ancestors());
        if !name.is_empty() {
            crate::settle::spawn_send("resume", &name);
        }
    }
    Some(())
}

/// The one open topic a prompt names as a whole word; none when it names none or several
pub fn named_in<'a>(prompt: &str, topics: &'a [Topic]) -> Option<&'a str> {
    let word = |c: char| c.is_alphanumeric() || c == '-';
    let words: Vec<&str> = prompt.split(|c: char| !word(c)).collect();
    let mut hits = topics.iter().filter(|t| words.contains(&t.name.as_str()));
    let first = hits.next()?;
    hits.next().is_none().then_some(first.name.as_str())
}

/// The UserPromptSubmit hook: a prompt naming one open topic titles the chat after it, as /rename does
fn prompt(tools: &Path) -> Option<()> {
    let mut input = String::new();
    std::io::stdin().read_to_string(&mut input).ok()?;
    let hook: Value = serde_json::from_str(&input).ok()?;
    let topics = open(tools);
    let name = named_in(hook["prompt"].as_str()?, &topics)?;
    println!("{}", json!({ "hookSpecificOutput": { "hookEventName": "UserPromptSubmit", "sessionTitle": name } }));
    Some(())
}

pub fn main(args: &[String]) -> i32 {
    if let (Some("start"), Some(tools)) = (args.first().map(String::as_str), args.get(1)) {
        let _ = start(Path::new(tools));
    } else if let (Some("prompt"), Some(tools)) = (args.first().map(String::as_str), args.get(1)) {
        let _ = prompt(Path::new(tools));
    } else {
        eprintln!("usage: board-window topics start|prompt <tools>");
        return 2;
    }
    0
}
