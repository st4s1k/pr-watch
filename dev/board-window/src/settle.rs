// `board-window settle save|stop|send <tools>`: /settle's own part (skills/settle/SKILL.md). The maintainer
// (2026-11-01): "a single command that does handover+clear+resume", "we don't need to clear based on chat size, but
// based on topic lifecycle, then persist the decisions before clear"; "Lessons become checks".
//
//     settle save <tools>   the topic as JSON on stdin: refused (exit 1, nothing written) when a lesson seen twice has
//                           no check a point is no path, or a carried "[Image #N]" has no saved copy; else the hand-over, the lessons' table, the done topic, the flag
//     settle stop <tools>   the Stop hook: only when the flag is there, it drops it and starts `settle send`, detached,
//                           for the chat named in the hook's JSON (its session_id, topics::own_name); no name: nothing typed
//     settle send <text> <name>   waits SETTLE_DELAY s (2), then types the text into the Ghostty terminal titled with
//                           the name; topics.rs types "resume" the same way after /clear
//
// SETTLE_SENT=<file> makes `send` write "<text> <name>\n" there instead of typing (the tests): no osascript in a test.
use serde::{Deserialize, Serialize};
use std::fs;
use std::io::Read;
use std::path::Path;
use std::process::{Command, Stdio};

use crate::topics;

/// The topic as /settle hands it over; a mistyped field is refused, never dropped
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Settle {
    pub topic: String,
    #[serde(default)]
    pub done: bool,
    #[serde(default)]
    pub points: Vec<String>, // paths only: DECISIONS.md:<line>, the topic file, the queued items
    #[serde(default)]
    pub carried: String, // the maintainer's message that opened a new topic, word for word
    #[serde(default)]
    pub lessons: Vec<Lesson>,
}

/// One lesson of the topic and what keeps it from happening again
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Lesson {
    pub rule: String,
    pub seen: u32,
    pub fix: Fix,
    pub by: String, // what enforces it: the check's file, or the DECISIONS or memory line
    pub mistake: String,
}

#[derive(Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum Fix {
    Check,
    Decision,
    Memory,
}

const FLAG: &str = "state/.settle-clear";
const STALE_SECS: u64 = 300; // a flag older than this (its reply ended with no Stop hook, an Esc) types nothing
const TABLE: &str = "| Rule | Enforced by | The past mistake |\n|---|---|---|\n";

// Types text (argv 1) + Enter into the Ghostty terminal titled with the session's name (argv 2), if exactly one is
const SEND_SCRIPT: &str = "on run argv\n tell application \"Ghostty\"\n set hits to {}\n repeat with t in terminals\n \
     if name of t contains (item 2 of argv) then set end of hits to t\n end repeat\n \
     if (count of hits) is not 1 then return\n set t to item 1 of hits\n \
     input text (item 1 of argv) to t\n delay 0.3\n send key \"enter\" to t\n end tell\nend run";

/// A point is `path[:line|#anchor]`, no spaces, its file there under the repo
fn is_path(point: &str, repo: &Path) -> bool {
    let file = point.split([':', '#']).next().unwrap_or("");
    !file.is_empty() && !point.contains(char::is_whitespace) && repo.join(file).exists()
}

/// Why the save is refused, one line each; none: it may save
pub fn refusals(s: &Settle, repo: &Path) -> Vec<String> {
    let mut said = Vec::new();
    if s.topic.is_empty() || s.topic.contains(['/', '\\']) || s.topic.starts_with('.') {
        said.push(format!("{:?}: not a topic name; one word for dev/topics/<name>.md", s.topic));
    }
    if s.points.is_empty() {
        said.push("no points: name the DECISIONS line and the queued items".to_string());
    }
    for l in &s.lessons {
        if l.seen >= 2 && (l.fix != Fix::Check || !is_path(&l.by, repo)) {
            said.push(format!(
                "{}: seen twice, needs a check (design, types, a lint or hook, a test) shown failing on {}",
                l.rule, l.mistake
            ));
        }
    }
    for p in s.points.iter().filter(|p| !is_path(p, repo)) {
        said.push(format!("{p}: not a path; point at the file, never copy it"));
    }
    let own = format!("topics/{}.md", s.topic);
    for p in s.points.iter().filter(|p| s.done && p.split([':', '#']).next().unwrap_or("").ends_with(&own)) {
        said.push(format!("{p}: moves to topics/done/ as the topic is done; point at its DECISIONS line and items"));
    }
    for n in image_numbers(&s.carried) {
        let copy = format!("topics/images/{n}.png");
        if !s.points.iter().any(|p| p.ends_with(&copy) && is_path(p, repo)) {
            said.push(format!("[Image #{n}]: no saved copy; copy it to dev/{copy} and put that path in points"));
        }
    }
    said
}

/// The N of each "[Image #N]" in the text, once each
fn image_numbers(text: &str) -> Vec<u32> {
    let mut found = Vec::new();
    for part in text.split("[Image #").skip(1) {
        let digits: String = part.chars().take_while(char::is_ascii_digit).collect();
        if let Ok(n) = digits.parse() {
            if !found.contains(&n) {
                found.push(n);
            }
        }
    }
    found
}

/// The hand-over the fresh chat reads after /clear: the points, then the carried message
pub fn handover(s: &Settle) -> String {
    let mut text = format!("# Settled: {}\n\nRead when needed:\n", s.topic);
    for p in &s.points {
        text += &format!("- {p}\n");
    }
    if !s.carried.trim().is_empty() {
        text += &format!("\nThe maintainer's message, answer it first:\n{}\n", s.carried);
    }
    text
}

/// A table cell: a | or a line break would split the row
fn cell(text: &str) -> String {
    text.replace('|', "\\|").replace(['\n', '\r'], " ")
}

fn save(tools: &Path) -> Result<(), String> {
    let tools = &tools.canonicalize().map_err(|e| format!("{}: {e}", tools.display()))?; // the repo is its parent
    let mut input = String::new();
    std::io::stdin().read_to_string(&mut input).map_err(|e| e.to_string())?;
    let s: Settle = serde_json::from_str(&input).map_err(|e| format!("not the topic's JSON: {e}"))?;
    let said = refusals(&s, tools.parent().unwrap_or(tools));
    if !said.is_empty() {
        return Err(said.join("\n"));
    }
    let write = |path: &Path, text: &str| -> Result<(), String> {
        fs::create_dir_all(path.parent().unwrap_or(tools)).map_err(|e| e.to_string())?;
        fs::write(path, text).map_err(|e| format!("{}: {e}", path.display()))
    };
    write(&tools.join("state/settle-handover.md"), &handover(&s))?;
    if !s.lessons.is_empty() {
        let table = tools.join("memory/checks.md");
        let mut text = fs::read_to_string(&table).unwrap_or_else(|_| TABLE.to_string());
        for l in &s.lessons {
            text += &format!("| {} | {} | {} |\n", cell(&l.rule), cell(&l.by), cell(&l.mistake));
        }
        write(&table, &text)?;
    }
    let topic = tools.join("topics").join(format!("{}.md", s.topic));
    if s.done && topic.exists() {
        let done = tools.join("topics/done");
        fs::create_dir_all(&done).map_err(|e| e.to_string())?;
        fs::rename(&topic, done.join(format!("{}.md", s.topic))).map_err(|e| e.to_string())?;
    }
    write(&tools.join(FLAG), "")
}

/// The Stop hook: the flag, set by `save`, is taken once; a detached `send` types /clear after the reply ends
fn stop(tools: &Path) {
    let mut input = String::new();
    let _ = std::io::stdin().read_to_string(&mut input); // the hook's JSON: the chat's session_id
    let flag = tools.join(FLAG);
    let age = fs::metadata(&flag).and_then(|m| m.modified()).ok().and_then(|t| t.elapsed().ok());
    if fs::remove_file(&flag).is_err() || age.is_none_or(|a| a.as_secs() > STALE_SECS) {
        return;
    }
    let id = serde_json::from_str::<serde_json::Value>(&input).ok().and_then(|h| h["session_id"].as_str().map(String::from));
    let name = topics::own_name(&topics::sessions_dir(), &id.unwrap_or_default(), &topics::ancestors());
    if !name.is_empty() {
        spawn_send("/clear", &name);
    }
}

/// Starts `settle send <text> <name>` detached: it outlives the hook
pub fn spawn_send(text: &str, name: &str) {
    if let Ok(me) = std::env::current_exe() {
        use std::os::unix::process::CommandExt;
        let _ = Command::new(me)
            .args(["settle", "send", text, name])
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .process_group(0) // its own group: it outlives the hook
            .spawn();
    }
}

fn send(text: &str, name: &str) {
    let delay = std::env::var("SETTLE_DELAY").ok().and_then(|d| d.parse::<f64>().ok()).unwrap_or(2.0);
    std::thread::sleep(std::time::Duration::from_secs_f64(delay.max(0.0)));
    if let Ok(file) = std::env::var("SETTLE_SENT") {
        use std::io::Write;
        if let Ok(mut f) = fs::OpenOptions::new().create(true).append(true).open(file) {
            let _ = f.write_all(format!("{text} {name}\n").as_bytes());
        }
        return;
    }
    let _ = Command::new("/usr/bin/osascript")
        .args(["-e", SEND_SCRIPT, text, name])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status();
}

pub fn main(args: &[String]) -> i32 {
    let tools = args.get(1).map(Path::new);
    match (args.first().map(String::as_str), tools) {
        (Some("save"), Some(tools)) => match save(tools) {
            Ok(()) => {
                println!("saved; the chat clears after this reply");
                0
            }
            Err(why) => {
                println!("{why}");
                1
            }
        },
        (Some("stop"), Some(tools)) => {
            stop(tools);
            0
        }
        (Some("send"), Some(_)) if args.len() > 2 => {
            send(&args[1], &args[2]);
            0
        }
        _ => {
            eprintln!("usage: board-window settle save|stop <tools> | settle send <text> <name>");
            2
        }
    }
}
