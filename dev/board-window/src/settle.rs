use crate::cmds::devhome::DevHome;
use crate::devchat::DevChat;
use crate::error::IoAt;
use crate::topics;
use crate::Error;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::fmt::Write as _;
use std::fs;
use std::io::Read;
use std::path::Path;
use std::time::Duration;

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Settle {
    pub topic: String,
    #[serde(default)]
    pub done: bool,
    #[serde(default)]
    pub points: Vec<String>,
    #[serde(default)]
    pub carried: String,
    #[serde(default)]
    pub from: String,
    #[serde(default)]
    pub lessons: Vec<Lesson>,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Lesson {
    pub rule: String,
    pub seen: u32,
    pub fix: Fix,
    pub by: String,
    pub mistake: String,
}

#[derive(Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum Fix {
    Check,
    Decision,
    Memory,
}

pub const FLAG: &str = "state/.settle-clear";
pub const HANDOVER: &str = "state/settle-handover.md";
pub const STALE_SECS: u64 = 300;
const GRANTS: &str = "state/.settle-grant";
const LOG: &str = "state/settle-resume.log";
const GRANT_WAIT_MS: u64 = 2000;
const GRANT_STEP_MS: u64 = 50;
const CHECKS_LIMIT: usize = 46_080;
const BLOCK_LIMIT: usize = 6_000;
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

fn thousands(n: usize) -> String {
    if n < 1000 {
        return n.to_string();
    }
    format!("{},{:03}", thousands(n / 1000), n % 1000)
}

fn state_block_chars(text: &str) -> usize {
    let mut lines = text
        .split_inclusive('\n')
        .skip_while(|l| l.trim_end() != "## State");
    let head = lines.next().map_or(0, |l| l.chars().count());
    let body: usize = lines
        .take_while(|l| !l.starts_with("## "))
        .map(|l| l.chars().count())
        .sum();
    head + body
}

fn too_long(s: &Settle, repo: &Path) -> Vec<String> {
    let tools = repo.join("dev");
    let mut said: Vec<String> = topics::open(&tools)
        .iter()
        .filter(|t| !(s.done && t.stem == s.topic))
        .map(|t| (&t.stem, t.state.chars().count()))
        .filter(|(_, chars)| *chars > topics::STATE_LIMIT)
        .map(|(stem, chars)| {
            format!(
                "{stem}.md: its State line has {} characters, at most {}: say what is open now, git and the chat logs keep the history",
                thousands(chars),
                topics::STATE_LIMIT
            )
        })
        .collect();
    let own = DevHome::of(tools).join(format!("topics/{}.md", s.topic));
    let block = fs::read_to_string(own).map_or(0, |t| state_block_chars(&t));
    if !s.done && block > BLOCK_LIMIT {
        said.push(format!(
            "{}.md: its State block has {} characters, at most {}: keep what is in flight, what waits and for whom, and the next step",
            s.topic,
            thousands(block),
            thousands(BLOCK_LIMIT)
        ));
    }
    said
}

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
    let own_file = DevHome::of(repo.join("dev")).join(format!("topics/{}.md", s.topic));
    let states = fs::read_to_string(&own_file).map_or(0, |t| {
        t.lines().filter(|l| l.trim_end() == "## State").count()
    });
    if states > 1 {
        said.push(format!(
            "{}: {states} \"## State\" headings; rewrite the file whole with one",
            own_file.display()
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
        said.push(format!(
            "{p}: deleted as the topic is done; point at its decisions/<name>.md file and items"
        ));
    }
    let owner = if s.from.is_empty() { &s.topic } else { &s.from };
    if !s.from.is_empty() {
        let file = DevHome::of(repo.join("dev")).join(format!("topics/{}.md", s.from));
        match fs::read_to_string(&file) {
            Err(_) => said.push(format!(
                "from {}: no ~/.pr-watch-dev/topics/{}.md",
                s.from, s.from
            )),
            Ok(t) if !t.contains("State: open") && !t.contains("State: asking") => {
                said.push(format!(
                    "from {}: not \"State: open\" or \"State: asking\"",
                    s.from
                ));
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
    said.extend(too_long(s, repo));
    said
}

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
        let _ = writeln!(text, "- {p}");
    }
    if !s.carried.trim().is_empty() {
        let _ = if s.from.is_empty() {
            writeln!(text, "\nThe maintainer's message, answer it first:")
        } else {
            writeln!(text, "\nNo new message. The waiting topic {0} opens now (~/.pr-watch-dev/topics/{0}.md). Its message, answer it first:", s.from)
        };
        let _ = writeln!(text, "{}", s.carried);
    }
    text
}

fn cell(text: &str) -> String {
    text.replace('|', "\\|").replace(['\n', '\r'], " ")
}

fn holds_row(l: &Lesson, repo: &Path) -> bool {
    match l.fix {
        Fix::Check => true,
        Fix::Decision => false,
        Fix::Memory => {
            let file = l.by.split([':', '#']).next().unwrap_or("");
            file.is_empty()
                || file.ends_with("memory/checks.md")
                || (!is_path(&l.by, repo) && !is_path(&format!("dev/{}", l.by), repo))
        }
    }
}

fn table_text(tools: &Path, s: &Settle) -> Option<String> {
    let repo = tools.parent().unwrap_or(tools);
    let rows: Vec<&Lesson> = s.lessons.iter().filter(|l| holds_row(l, repo)).collect();
    if rows.is_empty() {
        return None;
    }
    let mut text =
        fs::read_to_string(tools.join("memory/checks.md")).unwrap_or_else(|_| TABLE.to_string());
    if !text.is_empty() && !text.ends_with('\n') {
        text.push('\n');
    }
    for l in rows {
        let _ = writeln!(
            text,
            "| {} | {} | {} |",
            cell(&l.rule),
            cell(&l.by),
            cell(&l.mistake)
        );
    }
    Some(text)
}

fn save(tools: &Path) -> Result<(), Error> {
    let tools = &tools.canonicalize().at(tools.display().to_string())?;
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
    let table = table_text(tools, &s);
    if let Some(text) = table.as_ref().filter(|t| t.len() > CHECKS_LIMIT) {
        return Err(Error::Refused(format!(
            "memory/checks.md would be {} bytes, over the limit of {CHECKS_LIMIT}; drop the rows a code enforcer already holds (the file's head rule), then save again",
            text.len()
        )));
    }
    write(&DevHome::of(tools).join(HANDOVER), &handover(&s))?;
    if let Some(text) = table {
        write(&tools.join("memory/checks.md"), &text)?;
    }
    let topic = DevHome::of(tools)
        .join("topics")
        .join(format!("{}.md", s.topic));
    if s.done && topic.exists() {
        fs::remove_file(&topic).at(topic.display().to_string())?;
    }
    write(&DevHome::of(tools).join(FLAG), &flag_owner())
}

fn flag_owner() -> String {
    std::env::var("PR_WATCH_BACKGROUND").unwrap_or_default()
}

fn dock_owned(flag: &Path) -> bool {
    fs::read_to_string(flag).is_ok_and(|owner| DevChat::is_name(owner.trim()))
}

pub fn clear_started(tools: &Path) {
    let flag = DevHome::of(tools).join(FLAG);
    if !dock_owned(&flag) {
        let _ = fs::remove_file(&flag);
    }
}

fn clear_waits(tools: &Path) -> bool {
    fs::metadata(DevHome::of(tools).join(HANDOVER))
        .and_then(|m| m.modified())
        .ok()
        .and_then(|t| t.elapsed().ok())
        .is_some_and(|age| age.as_secs() <= STALE_SECS)
}

fn stop(tools: &Path, hook: &Value) -> Option<&'static str> {
    let flag = DevHome::of(tools).join(FLAG);
    let age = fs::metadata(&flag)
        .and_then(|m| m.modified())
        .ok()
        .and_then(|t| t.elapsed().ok());
    if !dock_owned(&flag)
        && fs::remove_file(&flag).is_ok()
        && age.is_some_and(|a| a.as_secs() <= STALE_SECS)
    {
        return Some("clear");
    }
    ask(tools, hook)
}

fn ask(tools: &Path, hook: &Value) -> Option<&'static str> {
    if clear_waits(tools) || !DevChat::is(hook) {
        return None;
    }
    topics::all(tools)
        .iter()
        .any(|t| topics::state_word(&t.state) == "settled")
        .then_some("settle")
}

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

fn resume(tools: &Path, session: &str) -> bool {
    let file = grant_file(tools, session);
    let asked = std::time::Instant::now();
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

pub fn flag_modified(tools: &Path) -> Option<std::time::SystemTime> {
    let flag = DevHome::of(tools).join(FLAG);
    let made = fs::metadata(&flag).and_then(|meta| meta.modified()).ok()?;
    dock_owned(&flag).then_some(made)
}

pub fn clear_flag(tools: &Path) {
    let flag = DevHome::of(tools).join(FLAG);
    let _ = fs::remove_file(&flag);
}

pub fn is_fresh(
    made: std::time::SystemTime,
    busy_at: std::time::SystemTime,
    now: std::time::SystemTime,
) -> bool {
    let young = now
        .duration_since(made)
        .map_or(true, |age| age.as_secs() <= STALE_SECS);
    made >= busy_at && young
}

pub fn fresh_flag(
    tools: &Path,
    busy_at: std::time::SystemTime,
    now: std::time::SystemTime,
) -> bool {
    let flag = DevHome::of(tools).join(FLAG);
    let Some(made) = flag_modified(tools) else {
        return false;
    };
    is_fresh(made, busy_at, now) && fs::remove_file(&flag).is_ok()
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
