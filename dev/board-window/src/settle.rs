// `prw-dev settle save|stop|resume <tools> [session id]`: the save of /handover (skills/handover/SKILL.md), which
// /settle ends with. The maintainer
// (2026-11-01): "a single command that does handover+clear+resume", "we don't need to clear based on chat size, but
// based on topic lifecycle, then persist the decisions before clear"; "Lessons become checks".
//
//     settle save <tools>   the topic as JSON on stdin: refused (exit 1, nothing written) when a lesson seen twice has
//                           no check, another topic still says "State: open" (one is open at a time), a point
//                           is no path, or a carried "[Image #N]" has no saved copy (named for `from`, the waiting
//                           topic it came from, when set); else the hand-over, the lessons' table, the done topic, the flag
//     settle stop <tools>   run at each reply's end by the settle mod (dev/settle-mod), the hook's JSON on stdin
//                           (session_title, transcript_path): with the flag there, it drops it and prints clear; the
//                           mod then runs /clear (no key is typed). With no flag it reads the topic files and prints
//                           settle for the first settled topic not yet asked (kept in state/.settle-asked), in the dev
//                           chat only; the mod then submits /settle
//     settle resume <tools> <session id>
//                           run by the mod at each start after a clear: prints resume only when it takes the grant
//                           `topics start` left for that session id (the dev chat's clear only), waiting up to 2 s
//                           for it; of handlers asking at once one takes it; the mod then sends "resume". A word
//                           after the id (a mod loaded before 2026-11-10 passes the chat's name) is ignored
//     state/settle-resume.log  one line per grant and per ask
use crate::cmds::devhome::DevHome;
use crate::devchat::DevChat;
use crate::error::IoAt;
use crate::topics;
use crate::Error;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::fs;
use std::io::Read;
use std::path::Path;
use std::time::Duration;

/// The topic as /settle hands it over; a mistyped field is refused, never dropped
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Settle {
    pub topic: String,
    #[serde(default)]
    pub done: bool,
    #[serde(default)]
    pub points: Vec<String>, // paths only: decisions/<name>.md, the topic file, the queued items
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
const ASKED: &str = "state/.settle-asked"; // the settled topics /settle was asked for, one stem a line
const STALE_SECS: u64 = 300; // a flag older than this (its reply never ended) clears nothing
const GRANTS: &str = "state/.settle-grant"; // one empty file per session id whose clear may have its resume
const LOG: &str = "state/settle-resume.log"; // each grant and each ask, so a missed resume is read, not dug
const GRANT_WAIT_MS: u64 = 2000; // the maintainer (2026-11-10): "Yes, wait up to 2 s"; the hook runs in its own process
const GRANT_STEP_MS: u64 = 50;
const TABLE: &str = "| Rule | Enforced by | The past mistake |\n|---|---|---|\n";

fn is_path(point: &str, repo: &Path) -> bool {
    let file = point.split([':', '#']).next().unwrap_or("");
    if file.is_empty() || point.contains(char::is_whitespace) {
        return false;
    }
    let local = [
        "dev/topics/",
        "dev/queue/",
        "dev/sessions/",
        "dev/state/",
        "~/.pr-watch-dev/",
    ]
    .iter()
    .find_map(|d| {
        file.strip_prefix(d).map(|rest| {
            (
                d.trim_start_matches("dev/")
                    .trim_start_matches("~/.pr-watch-dev/"),
                rest,
            )
        })
    });
    match local {
        Some((folder, rest)) => DevHome::of(repo.join("dev"))
            .join(folder)
            .join(rest)
            .exists(),
        None => repo.join(file).exists(),
    }
}

/// Why the save is refused, one line each; none: it may save
pub fn refusals(s: &Settle, repo: &Path) -> Vec<String> {
    let mut said = Vec::new();
    if s.topic.is_empty() || s.topic.contains(['/', '\\']) || s.topic.starts_with('.') {
        said.push(format!(
            "{:?}: not a topic name; one word for ~/.pr-watch-dev/topics/<name>.md",
            s.topic
        ));
    }
    if s.points.is_empty() {
        said.push("no points: name the decisions/<name>.md file and the queued items".to_string());
    }
    for l in &s.lessons {
        if l.seen >= 2 && (l.fix != Fix::Check || !is_path(&l.by, repo)) {
            said.push(format!(
                "{}: seen twice, needs a check (design, types, a lint or hook, a test) shown failing on {}",
                l.rule, l.mistake
            ));
        }
    }
    for other in topics::open(&repo.join("dev"))
        .iter()
        .filter(|t| t.name != s.topic && t.state.starts_with("open"))
    {
        said.push(format!(
            "{}: still \"State: open\"; set it settled, follow-up or waiting (after {})",
            other.name, s.topic
        ));
    }
    for p in s.points.iter().filter(|p| !is_path(p, repo)) {
        said.push(format!("{p}: not a path; point at the file, never copy it"));
    }
    let own = format!("topics/{}.md", s.topic);
    for p in s
        .points
        .iter()
        .filter(|p| s.done && p.split([':', '#']).next().unwrap_or("").ends_with(&own))
    {
        said.push(format!("{p}: moves to topics/done/ as the topic is done; point at its decisions/<name>.md file and items"));
    }
    let owner = if s.from.is_empty() { &s.topic } else { &s.from }; // a carried picture belongs to the topic whose message it is
    if !s.from.is_empty() {
        let file = DevHome::of(repo.join("dev")).join(format!("topics/{}.md", s.from));
        match fs::read_to_string(&file) {
            Err(_) => said.push(format!(
                "from {}: no ~/.pr-watch-dev/topics/{}.md",
                s.from, s.from
            )),
            Ok(t) if !t.contains("State: waiting") => {
                said.push(format!("from {}: not \"State: waiting\"", s.from))
            }
            Ok(_) => {}
        }
        if s.carried.trim().is_empty() {
            said.push(format!(
                "from {}: carried is empty; carry that topic's message",
                s.from
            ));
        }
    }
    for n in image_numbers(&s.carried) {
        let copy = format!("topics/images/{owner}-{n}.png");
        if !s
            .points
            .iter()
            .any(|p| p.ends_with(&copy) && is_path(p, repo))
        {
            said.push(format!("[Image #{n}]: no saved copy; copy it to ~/.pr-watch-dev/{copy} and put that path in points"));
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

/// The hand-over the fresh chat reads after /clear: closed, or handed over with its topic still open; the points,
/// then the carried message
pub fn handover(s: &Settle) -> String {
    let mut text = if s.done {
        format!("# Closed: {}\n\nRead when needed:\n", s.topic)
    } else {
        format!(
            "# Handed over: {0} (still open)\n\nGo on with ~/.pr-watch-dev/topics/{0}.md first. Read when needed:\n",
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
                "\nNo new message. The waiting topic {0} opens now (~/.pr-watch-dev/topics/{0}.md). Its message, answer it first:\n",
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

fn save(tools: &Path) -> Result<(), Error> {
    let tools = &tools.canonicalize().at(tools.display().to_string())?; // the repo is its parent
    let mut input = String::new();
    std::io::stdin().read_to_string(&mut input)?;
    let s: Settle = serde_json::from_str(&input)
        .map_err(|e| Error::Unread(format!("not the topic's JSON: {e}")))?;
    let said = refusals(&s, tools.parent().unwrap_or(tools));
    if !said.is_empty() {
        return Err(Error::Refused(said.join("\n")));
    }
    let write = |path: &Path, text: &str| -> Result<(), Error> {
        fs::create_dir_all(path.parent().unwrap_or(tools))?;
        fs::write(path, text).at(path.display().to_string())
    };
    write(
        &DevHome::of(tools).join("state/settle-handover.md"),
        &handover(&s),
    )?;
    if !s.lessons.is_empty() {
        let table = tools.join("memory/checks.md");
        let mut text = fs::read_to_string(&table).unwrap_or_else(|_| TABLE.to_string());
        for l in &s.lessons {
            text += &format!(
                "| {} | {} | {} |\n",
                cell(&l.rule),
                cell(&l.by),
                cell(&l.mistake)
            );
        }
        write(&table, &text)?;
    }
    let topic = DevHome::of(tools)
        .join("topics")
        .join(format!("{}.md", s.topic));
    if s.done && topic.exists() {
        let done = DevHome::of(tools).join("topics/done");
        fs::create_dir_all(&done)?;
        fs::rename(&topic, done.join(format!("{}.md", s.topic)))?;
    }
    write(&DevHome::of(tools).join(FLAG), "")
}

/// Run at each reply's end: the flag, set by `save`, is taken once and clear is printed; else a settled topic, once
fn stop(tools: &Path, hook: &Value) -> Option<&'static str> {
    let flag = DevHome::of(tools).join(FLAG);
    let age = fs::metadata(&flag)
        .and_then(|m| m.modified())
        .ok()
        .and_then(|t| t.elapsed().ok());
    if fs::remove_file(&flag).is_ok() && age.is_some_and(|a| a.as_secs() <= STALE_SECS) {
        return Some("clear");
    }
    ask(tools, hook)
}

/// settle for the first settled topic not yet asked, in the dev chat only; the asked list drops topics that are no
/// longer settled, so a reopened one is asked again
fn ask(tools: &Path, hook: &Value) -> Option<&'static str> {
    let mut settled: Vec<String> = topics::open(tools)
        .into_iter()
        .filter(|t| topics::state_word(&t.state) == "settled")
        .map(|t| t.stem)
        .collect();
    settled.sort(); // `open` puts a VIP topic first
    let file = DevHome::of(tools).join(ASKED);
    let before = fs::read_to_string(&file).unwrap_or_default();
    let mut asked: Vec<&str> = before
        .lines()
        .filter(|l| settled.iter().any(|s| s == l))
        .collect();
    let next = if DevChat::is(hook) {
        settled.iter().find(|s| !asked.contains(&s.as_str()))
    } else {
        None
    };
    if let Some(next) = next {
        asked.push(next);
    }
    let text: String = asked.iter().map(|a| format!("{a}\n")).collect();
    if text != before {
        let _ = fs::write(&file, text); // a list that cannot be written asks again next time, nothing worse
    }
    next.map(|_| "settle")
}

/// The grant's file of a session id; the id's letters, digits and dashes only, as it names a file
fn grant_file(tools: &Path, session: &str) -> std::path::PathBuf {
    let name: String = session
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || *c == '-')
        .collect();
    DevHome::of(tools).join(GRANTS).join(if name.is_empty() {
        "unknown".to_string()
    } else {
        name
    })
}

/// One line of the resume log: the time, the session id, what happened; a log that cannot be written stops nothing
fn log(tools: &Path, session: &str, what: &str) {
    use std::io::Write;
    let line = format!(
        "{} {session} {what}
",
        jiff::Zoned::now().strftime("%Y-%m-%d %H:%M:%S")
    );
    if let Ok(mut file) = fs::OpenOptions::new()
        .append(true)
        .create(true)
        .open(DevHome::of(tools).join(LOG))
    {
        let _ = file.write_all(line.as_bytes());
    }
}

/// Left by the start hook (`topics start`) after a clear in the dev chat: that session id may have one resume
pub fn grant(tools: &Path, session: &str) {
    let file = grant_file(tools, session);
    let made =
        fs::create_dir_all(DevHome::of(tools).join(GRANTS)).and_then(|()| fs::write(&file, ""));
    log(
        tools,
        session,
        if made.is_ok() {
            "grant left by the start hook"
        } else {
            "grant not written"
        },
    );
}

fn take(file: &Path) -> bool {
    fs::File::open(file).is_ok_and(|held| held.lock().is_ok() && fs::remove_file(file).is_ok())
}

/// Run by the mod at each start after a clear: true when it takes the session's grant, waiting a moment for the hook
/// to leave it. One of two handlers wins: [take] locks first, as macOS can say two removes of one file worked
fn resume(tools: &Path, session: &str) -> bool {
    let file = grant_file(tools, session);
    let asked = std::time::Instant::now(); // by the clock: a busy Mac stretches each step
    let took = loop {
        if take(&file) {
            break true;
        }
        if asked.elapsed() >= Duration::from_millis(GRANT_WAIT_MS) {
            break false;
        }
        std::thread::sleep(Duration::from_millis(GRANT_STEP_MS));
    };
    log(
        tools,
        session,
        if took {
            "asked: resume"
        } else {
            "asked: no resume, no grant waiting"
        },
    );
    took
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
            let mut input = String::new();
            let _ = std::io::stdin().read_to_string(&mut input);
            let hook = serde_json::from_str(&input).unwrap_or(Value::Null);
            if let Some(word) = stop(tools, &hook) {
                println!("{word}");
            }
            0
        }
        (Some("resume"), Some(tools)) => {
            if resume(tools, args.get(2).map_or("", String::as_str)) {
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
