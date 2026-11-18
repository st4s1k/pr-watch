// `prw-dev topics start <tools>`: the SessionStart hook (startup|clear) for chats in the pr-watch clone. It hands
// Claude the open topics, one line each (dev/topics/*.md), and /settle's hand-over once. After /clear the settle
// mod (dev/settle-mod) sends "resume", so the maintainer types only /clear. The chat is never renamed by a topic
// (the maintainer, 2026-11-06: "never rename this session, you're pr-watch-dev"). The maintainer (2026-11-01): "notes could be split in separate files by
// topics/threads"; (2026-11-02) "Cut it to what /settle lacks". Any error: nothing printed, exit 0.
use serde_json::{json, Value};
use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};

/// One open topic: its file name, its one line and its state
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Topic {
    pub stem: String, // the file's name without .md: dev/topics/<stem>.md
    pub name: String,
    pub line: String,
    pub state: String,
}

/// The notes file of the away mode (dev/topics/away.md): it is no topic
const MODE_NOTES: [&str; 1] = ["away"];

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
    // a bold title or line reads without its stars, as the hook and the Topics list show it
    let bare = |s: String| s.replace("**", "");
    Topic { stem: stem.to_string(), name: bare(name), line: bare(line), state }
}

/// The open topics: dev/topics/*.md, never done/ nor the notes files of the modes, sorted by name
pub fn open(tools: &Path) -> Vec<Topic> {
    let mut files: Vec<PathBuf> = fs::read_dir(tools.join("topics"))
        .map(|d| d.flatten().map(|e| e.path()).collect())
        .unwrap_or_default();
    files.retain(|p| p.is_file() && p.extension().is_some_and(|e| e == "md"));
    files.retain(|p| !p.file_stem().and_then(|s| s.to_str()).is_some_and(|s| MODE_NOTES.contains(&s)));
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

impl Topic {
    pub fn settled(&self) -> bool {
        self.state.starts_with("settled")
    }
}

/// The topics told apart as /topics and the devboard show them: the unsettled ones, waiting first and the rest after
/// (name order kept inside each group), then the settled ones. `open` gives the name order.
pub fn grouped(topics: Vec<Topic>) -> (Vec<Topic>, Vec<Topic>) {
    let (settled, mut live): (Vec<Topic>, Vec<Topic>) = topics.into_iter().partition(Topic::settled);
    live.sort_by_key(|t| state_word(&t.state) != "waiting"); // stable: name order stays inside each group
    (live, settled)
}

/// The most characters of a topic's line /topics shows
const CUT: usize = 90;

/// The state's first word ("follow-up" of "follow-up (dug; next a picture)")
pub fn state_word(state: &str) -> &str {
    state.split(|c: char| !(c.is_alphanumeric() || c == '-')).next().unwrap_or(state)
}

fn cut(line: &str) -> String {
    if line.chars().count() <= CUT {
        return line.to_string();
    }
    let head: String = line.chars().take(CUT).collect();
    format!("{}\u{2026}", head.trim_end())
}

/// `prw-dev topics list`, the text /topics shows as one chat message: "Open (N)", then each unsettled topic as
/// "name \u{b7} state word" over its line cut to 90 characters, a blank line between topics, then "Settled (N): names".
/// `only_open`: no Settled line, for `/topics open` (the maintainer, 2026-11-08: "/topics open to filter out settled topics").
pub fn overview(topics: Vec<Topic>, only_open: bool) -> String {
    if topics.is_empty() {
        return "No open topics.".to_string();
    }
    let (live, settled) = grouped(topics);
    let mut blocks = Vec::new();
    if !live.is_empty() {
        blocks.push(format!("Open ({})", live.len()));
        blocks.extend(live.iter().map(|t| format!("{} \u{b7} {}\n{}", t.name, state_word(&t.state), cut(&t.line))));
    }
    if !settled.is_empty() && !only_open {
        let names: Vec<&str> = settled.iter().map(|t| t.name.as_str()).collect();
        blocks.push(format!("Settled ({}): {}", settled.len(), names.join(", ")));
    }
    blocks.join("\n\n")
}

const CHECK_WORDS: &str = "is this message about another thing than the topic in hand (a new bug, screen, setting or question), \
even without the word topic? Then run /settle first and carry the message word for word. A time you write in a note \
comes from date, run just before.";
const RESUME_WORDS: &str = "The maintainer ran /clear, or /settle did; the settle mod sends \"resume\" in a moment. This chat's \
crons outlive /clear (CronList shows them): what they check needs no checking again now. Answer in a few short lines, \
then go on.";

/// The dev mode, its notes file and the quiz rule, for a chat that cleared in an away mode. The chat has kept no
/// notes after a clear that did not say the mode (2026-11-07 05:17).
fn mode_line(mode: &str) -> String {
    format!(
        "Dev mode is {mode}. Its notes go in dev/topics/away.md. A blocker becomes a topic in dev/topics/, raised when the mode goes back to normal: no quiz, no push."
    )
}

/// What the hook hands Claude, in order: the /clear words, the dev mode when away, the hand-over, the list, how to pick
pub fn context(source: &str, mode: Option<&str>, handover: &str, topics: &[Topic]) -> String {
    let mut parts = Vec::new();
    if source == "clear" {
        parts.push(RESUME_WORDS.to_string());
        parts.extend(mode.map(mode_line));
    }
    if !handover.trim().is_empty() {
        parts.push(format!("The hand-over of /settle (answer the maintainer's message in it first):\n\n{handover}"));
    }
    parts.push(format!("Open topics:\n{}", list(topics)));
    parts.push("Name one: read only dev/topics/<name>.md.".to_string());
    parts.join("\n\n")
}

fn start(tools: &Path) -> Option<()> {
    let mut input = String::new();
    std::io::stdin().read_to_string(&mut input).ok()?;
    let hook: Value = serde_json::from_str(&input).ok()?;
    let source = hook["source"].as_str().unwrap_or("");
    let dev_chat = crate::devchat::DevChat::is(&hook); // only it gets /settle's hand-over
    if source == "clear" && !dev_chat {
        return Some(()); // another tab's clear starts empty and waits for its message
    }
    if source == "clear" {
        crate::settle::grant(tools, hook["session_id"].as_str().unwrap_or("")); // `settle resume` takes it: one resume
    }
    let handover_file = tools.join("state/settle-handover.md");
    let handover = if dev_chat { fs::read_to_string(&handover_file).unwrap_or_default() } else { String::new() };
    let mode = crate::away::Away::here().mode();
    let text = context(source, mode.as_deref(), &handover, &open(tools));
    println!("{}", json!({ "hookSpecificOutput": { "hookEventName": "SessionStart", "additionalContext": text } }));
    if dev_chat {
        let _ = fs::remove_file(&handover_file);
    }
    Some(())
}

/// The UserPromptSubmit hook: the topic check's words with the clock's time, in the dev chat only
fn check() -> Option<()> {
    let mut input = String::new();
    std::io::stdin().read_to_string(&mut input).ok()?;
    let hook: Value = serde_json::from_str(&input).ok()?;
    if crate::devchat::DevChat::is(&hook) {
        println!("Topic check ({}): {CHECK_WORDS}", jiff::Zoned::now().strftime("%H:%M"));
    }
    Some(())
}

pub fn main(args: &[String]) -> i32 {
    if let (Some("start"), Some(tools)) = (args.first().map(String::as_str), args.get(1)) {
        let _ = start(Path::new(tools));
    } else if args.first().is_some_and(|a| a == "check") {
        let _ = check();
    } else if let (Some("list"), Some(tools)) = (args.first().map(String::as_str), args.get(1)) {
        println!("{}", overview(open(Path::new(tools)), args.get(2).is_some_and(|a| a == "open")));
    } else {
        eprintln!("usage: prw-dev topics start <tools> | check <tools> | list <tools> [open]| list <tools> [open]|list <tools>");
        return 2;
    }
    0
}
