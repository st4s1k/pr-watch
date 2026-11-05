// `prw-dev topics prompt <tools>`: the UserPromptSubmit hook, a prompt naming one open topic titles the chat.
// `prw-dev topics start <tools>`: the SessionStart hook (startup|clear) for chats in the pr-watch clone. It hands
// Claude the open topics, one line each (dev/topics/*.md), and /settle's hand-over once. After /clear the settle
// mod (dev/settle-mod) sends "resume", so the maintainer types only /clear. Reading a topic file names the
// chat after it (the devboard hook). The maintainer (2026-11-01): "notes could be split in separate files by
// topics/threads"; (2026-11-02) "Cut it to what /settle lacks". Any error: nothing printed, exit 0.
use serde_json::{json, Value};
use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};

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

const RESUME_WORDS: &str = "The maintainer ran /clear, or /settle did; the settle mod sends \"resume\" in a moment. This chat's \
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
        eprintln!("usage: prw-dev topics start|prompt <tools>");
        return 2;
    }
    0
}
