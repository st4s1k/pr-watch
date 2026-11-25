// `prw-dev topics start <tools>`: the SessionStart hook (startup|clear) for chats in the pr-watch clone. It hands
// Claude the open topics, one line each (~/.pr-watch-dev/topics/*.md), and /settle's hand-over once. After /clear the settle
// mod (dev/settle-mod) sends "resume", so the maintainer types only /clear. The chat is never renamed by a topic
// (the maintainer, 2026-11-06: "never rename this session, you're pr-watch-dev"). The maintainer (2026-11-01): "notes could be split in separate files by
// topics/threads"; (2026-11-02) "Cut it to what /settle lacks". Any error: nothing printed, exit 0.
use crate::cmds::devhome::DevHome;
use serde_json::{json, Value};
use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};

/// One open topic: its file name, its one line and its state
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Topic {
    pub stem: String, // the file's name without .md: ~/.pr-watch-dev/topics/<stem>.md
    pub name: String,
    pub line: String,
    pub state: String,
}

/// The notes file of the away mode (~/.pr-watch-dev/topics/away.md): it is no topic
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
    Topic {
        stem: stem.to_string(),
        name: bare(name),
        line: bare(line),
        state,
    }
}

/// The open topics: ~/.pr-watch-dev/topics/*.md, never done/ nor the notes files of the modes, sorted by name, a live VIP topic first
pub fn open(tools: &Path) -> Vec<Topic> {
    let mut files: Vec<PathBuf> = fs::read_dir(DevHome::of(&tools).join("topics"))
        .map(|d| d.flatten().map(|e| e.path()).collect())
        .unwrap_or_default();
    files.retain(|p| p.is_file() && p.extension().is_some_and(|e| e == "md"));
    files.retain(|p| {
        !p.file_stem()
            .and_then(|s| s.to_str())
            .is_some_and(|s| MODE_NOTES.contains(&s))
    });
    files.sort();
    let mut topics: Vec<Topic> = files
        .iter()
        .filter_map(|p| {
            Some(parse(
                p.file_stem()?.to_str()?,
                &fs::read_to_string(p).ok()?,
            ))
        })
        .collect();
    topics.sort_by_key(|t| !(t.vip() && !t.closed())); // stable: a live VIP topic first, name order inside
    topics
}

/// One topic by its file name: ~/.pr-watch-dev/topics/<name>.md, else ~/.pr-watch-dev/topics/done/<name>.md
pub fn read(tools: &Path, name: &str) -> Option<Topic> {
    let dirs = [
        DevHome::of(&tools).join("topics"),
        DevHome::of(&tools).join("topics/done"),
    ];
    dirs.iter().find_map(|d| {
        Some(parse(
            name,
            &fs::read_to_string(d.join(format!("{name}.md"))).ok()?,
        ))
    })
}

pub fn list(topics: &[Topic]) -> String {
    if topics.is_empty() {
        return "No open topics.".to_string();
    }
    let lines: Vec<String> = topics
        .iter()
        .map(|t| format!("- {}: {} ({})", t.name, t.line, t.state))
        .collect();
    lines.join("\n")
}

impl Topic {
    /// /settle ran on it: its decision and item are checked and the topic is handed over. A topic that is only
    /// "settled" (its fix picked, its item queued or built) is not closed yet.
    pub fn closed(&self) -> bool {
        self.state.starts_with("closed")
    }

    /// The word VIP after the state's first word ("waiting, VIP (the release is red)"): the topic blocks work and goes first
    pub fn vip(&self) -> bool {
        let rest = &self.state[state_word(&self.state).len()..];
        rest.strip_prefix(", VIP")
            .is_some_and(|after| !after.starts_with(|c: char| c.is_alphanumeric()))
    }
}

/// The topics told apart as /topics and the devboard show them: the ones not closed, waiting first and the rest after
/// (name order kept inside each group), then the closed ones. `open` gives a live VIP topic first, then the name order.
pub fn grouped(topics: Vec<Topic>) -> (Vec<Topic>, Vec<Topic>) {
    let (closed, mut live): (Vec<Topic>, Vec<Topic>) = topics.into_iter().partition(Topic::closed);
    live.sort_by_key(|t| (!t.vip(), state_word(&t.state) != "waiting")); // stable: VIP first, then waiting; name order stays inside each group
    (live, closed)
}

/// The most characters of a topic's line /topics shows
const CUT: usize = 90;

/// The state's first word ("follow-up" of "follow-up (dug; next a picture)")
pub fn state_word(state: &str) -> &str {
    state
        .split(|c: char| !(c.is_alphanumeric() || c == '-'))
        .next()
        .unwrap_or(state)
}

fn cut(line: &str) -> String {
    if line.chars().count() <= CUT {
        return line.to_string();
    }
    let head: String = line.chars().take(CUT).collect();
    format!("{}\u{2026}", head.trim_end())
}

/// `prw-dev topics list`, the text /topics shows as one chat message: "Open (N)", then each topic not closed as
/// "name \u{b7} state word" over its line cut to 90 characters, a blank line between topics, then "Closed (N): names".
/// `only_open`: no Closed line, for `/topics open` (the maintainer, 2026-11-08: "/topics open to filter out settled
/// topics"; that was before 2026-11-19, when the old "settled" became "closed").
pub fn overview(topics: Vec<Topic>, only_open: bool) -> String {
    if topics.is_empty() {
        return "No open topics.".to_string();
    }
    let (live, closed) = grouped(topics);
    let mut blocks = Vec::new();
    if !live.is_empty() {
        blocks.push(format!("Open ({})", live.len()));
        blocks.extend(live.iter().map(|t| {
            format!(
                "{} \u{b7} {}\n{}",
                t.name,
                state_word(&t.state),
                cut(&t.line)
            )
        }));
    }
    if !closed.is_empty() && !only_open {
        let names: Vec<&str> = closed.iter().map(|t| t.name.as_str()).collect();
        blocks.push(format!("Closed ({}): {}", closed.len(), names.join(", ")));
    }
    blocks.join("\n\n")
}

const RESUME_WORDS: &str = "The maintainer ran /clear, or /settle did; the settle mod sends \"resume\" in a moment. This chat's \
crons outlive /clear (CronList shows them): what they check needs no checking again now. Answer in a few short lines, \
then go on.";

/// The dev mode, its notes file and the quiz rule, for a chat that cleared in an away mode. The chat has kept no
/// notes after a clear that did not say the mode (2026-11-07 05:17).
fn mode_line(mode: &str, topics: &Path) -> String {
    let topics = topics.display();
    format!("Dev mode is {mode}. Its notes go in {topics}/away.md. A blocker becomes a topic in {topics}/, raised when the mode goes back to normal: no quiz, no push.")
}

/// What the hook hands Claude, in order: the /clear words, the dev mode when away, the hand-over, the list, how to pick
pub fn context(
    source: &str,
    mode: Option<&str>,
    handover: &str,
    topics: &[Topic],
    folder: &Path,
) -> String {
    let mut parts = Vec::new();
    if source == "clear" {
        parts.push(RESUME_WORDS.to_string());
        parts.extend(mode.map(|m| mode_line(m, folder)));
    }
    if !handover.trim().is_empty() {
        parts.push(format!(
            "The hand-over of /settle (answer the maintainer's message in it first):\n\n{handover}"
        ));
    }
    parts.push(format!("Open topics:\n{}", list(topics)));
    parts.push(format!(
        "Name one: read only {}/<name>.md.",
        folder.display()
    ));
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
    let handover_file = DevHome::of(&tools).join("state/settle-handover.md");
    let handover = if dev_chat {
        fs::read_to_string(&handover_file).unwrap_or_default()
    } else {
        String::new()
    };
    let mode = crate::away::Away::here().mode();
    let text = context(
        source,
        mode.as_deref(),
        &handover,
        &open(tools),
        &DevHome::of(tools).join("topics"),
    );
    println!(
        "{}",
        json!({ "hookSpecificOutput": { "hookEventName": "SessionStart", "additionalContext": text } })
    );
    if dev_chat {
        let _ = fs::remove_file(&handover_file);
    }
    Some(())
}

pub fn main(args: &[String]) -> i32 {
    if let (Some("start"), Some(tools)) = (args.first().map(String::as_str), args.get(1)) {
        let _ = start(Path::new(tools));
    } else if let (Some("list"), Some(tools)) = (args.first().map(String::as_str), args.get(1)) {
        println!(
            "{}",
            overview(
                open(Path::new(tools)),
                args.get(2).is_some_and(|a| a == "open")
            )
        );
    } else {
        eprintln!("usage: prw-dev topics start <tools> | list <tools> [open]");
        return 2;
    }
    0
}
