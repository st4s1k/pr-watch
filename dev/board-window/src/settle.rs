// `prw-dev settle save|usage: prw-dev settle save|stop|resume <tools> [session id] [session name] <tools>`: the save of /handover (skills/handover/SKILL.md), which /settle ends with. The maintainer
// (2026-11-01): "a single command that does handover+clear+resume", "we don't need to clear based on chat size, but
// based on topic lifecycle, then persist the decisions before clear"; "Lessons become checks".
//
//     settle save <tools>   the topic as JSON on stdin: refused (exit 1, nothing written) when a lesson seen twice has
//                           no check, another topic still says "State: open" (one is open at a time), a point
//                           is no path, or a carried "[Image #N]" has no saved copy (named for `from`, the waiting
//                           topic it came from, when set); else the hand-over, the lessons' table, the done topic, the flag
//     settle stop <tools>   run at each reply's end by the settle mod (dev/settle-mod): only when the flag is there, it
//                           drops it and prints clear; the mod then runs /clear (no key is typed)
//     settle resume <tools> <session id> <session name>
//                           run at each start after a clear: prints resume once per session id, however many
//                           handlers ask at once (create-new is atomic), and only for the dev chat (its name,
//                           devchat::NAME); the mod then sends "resume"
use crate::topics;
use serde::{Deserialize, Serialize};
use std::fs;
use std::io::Read;
use std::path::Path;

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
    pub from: String, // no new message: the waiting topic whose message is carried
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
const STALE_SECS: u64 = 300; // a flag older than this (its reply never ended) clears nothing
const RESUMED: &str = "state/.settle-resumed"; // one empty file per session id that has had its resume
const RESUMED_KEEP_SECS: u64 = 600; // a second ask for the same start comes within moments; older files are swept
const TABLE: &str = "| Rule | Enforced by | The past mistake |\n|---|---|---|\n";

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
    for other in topics::open(&repo.join("dev")).iter().filter(|t| t.name != s.topic && t.state.starts_with("open")) {
        said.push(format!("{}: still \"State: open\"; set it settled, follow-up or waiting (after {})", other.name, s.topic));
    }
    for p in s.points.iter().filter(|p| !is_path(p, repo)) {
        said.push(format!("{p}: not a path; point at the file, never copy it"));
    }
    let own = format!("topics/{}.md", s.topic);
    for p in s.points.iter().filter(|p| s.done && p.split([':', '#']).next().unwrap_or("").ends_with(&own)) {
        said.push(format!("{p}: moves to topics/done/ as the topic is done; point at its DECISIONS line and items"));
    }
    let owner = if s.from.is_empty() { &s.topic } else { &s.from }; // a carried picture belongs to the topic whose message it is
    if !s.from.is_empty() {
        let file = repo.join(format!("dev/topics/{}.md", s.from));
        match fs::read_to_string(&file) {
            Err(_) => said.push(format!("from {}: no dev/topics/{}.md", s.from, s.from)),
            Ok(t) if !t.contains("State: waiting") => said.push(format!("from {}: not \"State: waiting\"", s.from)),
            Ok(_) => {}
        }
        if s.carried.trim().is_empty() {
            said.push(format!("from {}: carried is empty; carry that topic's message", s.from));
        }
    }
    for n in image_numbers(&s.carried) {
        let copy = format!("topics/images/{owner}-{n}.png");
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

/// The hand-over the fresh chat reads after /clear: settled, or handed over with its topic still open; the points,
/// then the carried message
pub fn handover(s: &Settle) -> String {
    let mut text = if s.done {
        format!("# Settled: {}\n\nRead when needed:\n", s.topic)
    } else {
        format!(
            "# Handed over: {0} (still open)\n\nGo on with dev/topics/{0}.md first. Read when needed:\n",
            s.topic
        )
    };
    for p in &s.points {
        text += &format!("- {p}\n");
    }
    if !s.carried.trim().is_empty() {
        text += &if s.from.is_empty() {
            "\nThe maintainer's message, answer it first:\n".to_string()
        } else {
            format!(
                "\nNo new message. The waiting topic {0} opens now (dev/topics/{0}.md). Its message, answer it first:\n",
                s.from
            )
        };
        text += &format!("{}\n", s.carried);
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

/// Run at each reply's end: the flag, set by `save`, is taken once and clear is printed; the mod runs /clear
fn stop(tools: &Path) {
    let flag = tools.join(FLAG);
    let age = fs::metadata(&flag).and_then(|m| m.modified()).ok().and_then(|t| t.elapsed().ok());
    if fs::remove_file(&flag).is_ok() && age.is_some_and(|a| a.as_secs() <= STALE_SECS) {
        println!("clear");
    }
}

/// Run at each start after a clear: true for the first ask of a session id, false for every later one. The file is made
/// with create-new, so of handlers asking at the same moment exactly one wins
fn resume(tools: &Path, session: &str) -> bool {
    let dir = tools.join(RESUMED);
    let name: String = session.chars().filter(|c| c.is_ascii_alphanumeric() || *c == '-').collect();
    let name = if name.is_empty() { "unknown".to_string() } else { name };
    if fs::create_dir_all(&dir).is_err() {
        return false;
    }
    for old in fs::read_dir(&dir).into_iter().flatten().flatten() {
        let age = old.metadata().and_then(|m| m.modified()).ok().and_then(|t| t.elapsed().ok());
        if age.is_some_and(|a| a.as_secs() > RESUMED_KEEP_SECS) {
            let _ = fs::remove_file(old.path());
        }
    }
    fs::OpenOptions::new().write(true).create_new(true).open(dir.join(name)).is_ok()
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
        (Some("resume"), Some(tools)) => {
            let dev_chat = args.get(3).is_some_and(|name| name == crate::devchat::NAME);
            if dev_chat && resume(tools, args.get(2).map_or("", String::as_str)) {
                println!("resume");
            }
            0
        }
        _ => {
            eprintln!("usage: prw-dev settle save|stop|resume <tools> [session id]");
            2
        }
    }
}
