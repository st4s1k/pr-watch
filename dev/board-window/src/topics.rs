use crate::cmds::devhome::DevHome;
use crate::cmds::digadd::DigAdd;
use crate::error::IoAt;
use crate::loops::digs::Dig;
use crate::reader::items::Priority;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::cmp::Reverse;
use std::fs;
use std::io::{self, Read};
use std::path::{Path, PathBuf};

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum TopicBucket {
    NeedsYou,
    Open,
}

impl TopicBucket {
    pub const ALL: [TopicBucket; 2] = [TopicBucket::NeedsYou, TopicBucket::Open];

    pub fn of(state: &str) -> Option<Self> {
        match state_word(state) {
            "asking" => Some(Self::NeedsYou),
            "open" => Some(Self::Open),
            _ => None,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::NeedsYou => "Needs you",
            Self::Open => "Open",
        }
    }

    pub fn key_word(self) -> &'static str {
        match self {
            Self::NeedsYou => "asking",
            Self::Open => "open",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Topic {
    pub stem: String,
    pub name: String,
    pub line: String,
    pub state: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub picture: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub tracks: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct TopicScan {
    pub topics: Vec<Topic>,
    pub bad: Vec<String>,
}

const NOT_TOPICS: [&str; 2] = ["away", "handover-agy"];

fn is_atx_heading(l: &str) -> bool {
    let hashes = l.bytes().take_while(|&b| b == b'#').count();
    (1..=6).contains(&hashes) && l[hashes..].chars().next().is_none_or(char::is_whitespace)
}

fn parse(stem: &str, text: &str) -> Topic {
    let (mut name, mut line, mut state) = (stem.to_string(), String::new(), String::new());
    let mut tracks = Vec::new();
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
        } else if let Some(rest) = l.strip_prefix("Tracks:") {
            tracks.extend(
                rest.split(|c: char| c == ',' || c.is_whitespace())
                    .filter(|s| !s.is_empty())
                    .map(str::to_string),
            );
        } else if line.is_empty() && l != DigAdd::MARK && !is_atx_heading(l) {
            line = l.to_string();
        }
    }
    let bare = |s: String| s.replace("**", "");
    Topic {
        stem: stem.to_string(),
        name: bare(name),
        line: bare(line),
        state,
        picture: crate::queue::pictures::first_written(text),
        tracks,
    }
}

fn queue_root(tools: &Path) -> PathBuf {
    DevHome::of(tools).join(crate::queue::BRANCH)
}

fn has_active_dig(queue: &Path, stem: &str) -> bool {
    let Ok(text) = fs::read_to_string(Dig::file(queue, stem)) else {
        return false;
    };
    serde_json::from_str::<Dig>(&text).is_ok_and(|d| d.state != Dig::PARKED)
}

fn item_is_active(queue: &Path, id: &str) -> bool {
    let id = id.trim_end_matches(".json");
    if id.is_empty() {
        return false;
    }
    crate::reader::items::lanes().any(|(lane, _)| {
        queue.join(lane).join(format!("{id}.json")).is_file()
            || queue
                .join("parked")
                .join(lane)
                .join(format!("{id}.json"))
                .is_file()
    })
}

fn has_active_owner(queue: &Path, topic: &Topic) -> bool {
    has_active_dig(queue, &topic.stem) || topic.tracks.iter().any(|id| item_is_active(queue, id))
}

fn split_eol(line: &str) -> (&str, &str) {
    if let Some(body) = line.strip_suffix("\r\n") {
        (body, "\r\n")
    } else if let Some(body) = line.strip_suffix('\n') {
        (body, "\n")
    } else {
        (line, "")
    }
}

fn append_note(rest: &str, note: &str) -> String {
    let (before_opened, opened_tail) = match rest.find(". Opened") {
        Some(i) => (&rest[..i], &rest[i..]),
        None => (rest, ""),
    };
    let trimmed = before_opened.trim_end();
    let (core, dot) = if opened_tail.is_empty() {
        match trimmed.strip_suffix('.') {
            Some(c) => (c, "."),
            None => (trimmed, ""),
        }
    } else {
        (trimmed, "")
    };
    let noted = if let Some(inner) = core.strip_suffix(')') {
        format!("{inner}; {note})")
    } else {
        format!("{core} ({note})")
    };
    format!("{noted}{dot}{opened_tail}")
}

pub fn promote_open_text(text: &str, note: Option<&str>) -> Option<String> {
    let mut out = String::with_capacity(text.len() + 32);
    let mut changed = false;
    let mut seen_state = false;
    for raw in text.split_inclusive('\n') {
        if !seen_state {
            let (line, eol) = split_eol(raw);
            if let Some(at) = line.find("State:") {
                seen_state = true;
                let prefix = &line[..at];
                let after_colon = &line[at + 6..];
                let body = after_colon.trim_start();
                let ws = &after_colon[..after_colon.len() - body.len()];
                if state_word(body) == "open" {
                    let rest = &body["open".len()..];
                    let tail = match note {
                        Some(n) if !n.is_empty() => append_note(rest, n),
                        _ => rest.to_string(),
                    };
                    out.push_str(prefix);
                    out.push_str("State:");
                    out.push_str(ws);
                    out.push_str("asking");
                    out.push_str(&tail);
                    out.push_str(eol);
                    changed = true;
                    continue;
                }
            }
        }
        out.push_str(raw);
    }
    changed.then_some(out)
}

pub fn promote_open(path: &Path, note: Option<&str>) -> io::Result<bool> {
    let text = fs::read_to_string(path)?;
    let Some(next) = promote_open_text(&text, note) else {
        return Ok(false);
    };
    fs::write(path, next)?;
    Ok(true)
}

pub fn on_item_done(tools: &Path, item_id: &str) -> Result<Vec<String>, crate::Error> {
    let id = item_id.trim_end_matches(".json");
    if id.is_empty() {
        return Ok(Vec::new());
    }
    let home = DevHome::of(tools);
    let topics_dir = home.join("topics");
    let queue = home.join(crate::queue::BRANCH);
    let mut promoted = Vec::new();
    for topic in all(tools) {
        if topic.bucket() != Some(TopicBucket::Open) {
            continue;
        }
        if !topic
            .tracks
            .iter()
            .any(|t| t.trim_end_matches(".json") == id)
        {
            continue;
        }
        if topic.tracks.iter().any(|t| item_is_active(&queue, t)) {
            continue;
        }
        let path = topics_dir.join(format!("{}.md", topic.stem));
        if promote_open(&path, Some("tracked items shipped")).at(path.display().to_string())? {
            promoted.push(topic.stem);
        }
    }
    Ok(promoted)
}

pub fn all(tools: &Path) -> Vec<Topic> {
    let mut files: Vec<PathBuf> = fs::read_dir(DevHome::of(tools).join("topics"))
        .map(|d| d.flatten().map(|e| e.path()).collect())
        .unwrap_or_default();
    files.retain(|p| p.is_file() && p.extension().is_some_and(|e| e == "md"));
    files.retain(|p| {
        !p.file_stem()
            .and_then(|s| s.to_str())
            .is_some_and(|s| NOT_TOPICS.contains(&s))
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
    topics.sort_by_key(|t| Reverse(t.rank()));
    topics
}

pub fn scan(tools: &Path) -> TopicScan {
    let mut scan = TopicScan::default();
    let queue = queue_root(tools);
    for topic in all(tools) {
        match topic.bucket() {
            Some(TopicBucket::NeedsYou) => scan.topics.push(topic),
            Some(TopicBucket::Open) => {
                if !has_active_owner(&queue, &topic) {
                    scan.bad.push(format!(
                        "Topic {}.md: open topic has no active dig or tracked item",
                        topic.stem
                    ));
                }
                scan.topics.push(topic);
            }
            None if topic.state.is_empty() => {
                scan.bad.push(format!(
                    "Topic {}.md: missing State line (expected \"State: asking\" or \"State: open\")",
                    topic.stem
                ));
            }
            None => {
                scan.bad.push(format!(
                    "Topic {}.md: unrecognized state \"{}\" (expected \"asking\" or \"open\")",
                    topic.stem,
                    state_word(&topic.state)
                ));
            }
        }
    }
    scan
}

pub fn open(tools: &Path) -> Vec<Topic> {
    scan(tools).topics
}

pub fn invalid_states(tools: &Path) -> Vec<String> {
    scan(tools).bad
}

pub fn valid_slug(slug: &str) -> bool {
    !slug.is_empty()
        && slug != "."
        && slug != ".."
        && !slug.contains("..")
        && !slug.contains('/')
        && !slug.contains('\\')
        && !slug.contains('\0')
}

pub fn read(tools: &Path, name: &str) -> Option<Topic> {
    if !valid_slug(name) {
        return None;
    }
    let path = DevHome::of(tools).join("topics").join(format!("{name}.md"));
    Some(parse(name, &fs::read_to_string(path).ok()?))
}

pub fn list(topics: &[Topic]) -> String {
    if topics.is_empty() {
        return "No open topics.".to_string();
    }
    let lines: Vec<String> = topics
        .iter()
        .map(|t| {
            let (line, state) = (cut(&t.line, STATE_LIMIT), cut(&t.state, STATE_LIMIT));
            format!("- {}: {line} ({state})", t.name)
        })
        .collect();
    lines.join("\n")
}

impl Topic {
    pub fn bucket(&self) -> Option<TopicBucket> {
        TopicBucket::of(&self.state)
    }

    pub fn level(&self) -> Option<Priority> {
        let rest = self.state[state_word(&self.state).len()..].strip_prefix(", ")?;
        let word: String = rest.chars().take_while(|c| c.is_alphanumeric()).collect();
        if word == "VIP" {
            return Some(Priority::High);
        }
        Priority::of_word(&word)
    }

    fn rank(&self) -> Priority {
        self.level()
            .filter(|_| self.bucket().is_some())
            .unwrap_or_default()
    }
}

pub fn grouped(topics: Vec<Topic>) -> Vec<(TopicBucket, Vec<Topic>)> {
    let mut needs_you = Vec::new();
    let mut open_bucket = Vec::new();
    for topic in topics {
        match topic.bucket() {
            Some(TopicBucket::NeedsYou) => needs_you.push(topic),
            Some(TopicBucket::Open) => open_bucket.push(topic),
            None => {}
        }
    }
    let mut groups = Vec::new();
    for (bucket, mut items) in [
        (TopicBucket::NeedsYou, needs_you),
        (TopicBucket::Open, open_bucket),
    ] {
        if items.is_empty() {
            continue;
        }
        items.sort_by(|a, b| {
            Reverse(a.rank())
                .cmp(&Reverse(b.rank()))
                .then_with(|| a.name.cmp(&b.name))
        });
        groups.push((bucket, items));
    }
    groups
}

const CUT: usize = 90;
pub const STATE_LIMIT: usize = 200;

pub fn state_word(state: &str) -> &str {
    state
        .split(|c: char| !(c.is_alphanumeric() || c == '-'))
        .next()
        .unwrap_or(state)
}

fn cut(line: &str, limit: usize) -> String {
    if line.chars().count() <= limit {
        return line.to_string();
    }
    let head: String = line.chars().take(limit).collect();
    format!("{}\u{2026}", head.trim_end())
}

pub fn overview(topics: Vec<Topic>, _only_open: bool) -> String {
    let groups = grouped(topics);
    if groups.is_empty() {
        return "No open topics.".to_string();
    }
    let mut blocks = Vec::new();
    for (bucket, items) in groups {
        blocks.push(format!("{} ({})", bucket.label(), items.len()));
        blocks.extend(items.iter().map(|t| {
            format!(
                "{} \u{b7} {}\n{}",
                t.name,
                bucket.label(),
                cut(&t.line, CUT)
            )
        }));
    }
    blocks.join("\n\n")
}

const RESUME_WORDS: &str = "/clear ran (maintainer or /settle); settle mod sends \"resume\" soon. this chat's crons outlive /clear (CronList): \
what they watch needs no recheck now. reply: few short lines, then go on.";

pub fn mode_line(mode: &str, topics: &Path) -> String {
    let topics = topics.display();
    format!("Dev mode: {mode}. notes → {topics}/away.md. blocker → new topic in {topics}/, raised when mode back to normal; no quiz, no push.")
}

const RECAP_LINE: &str =
    "Dev mode: back to normal → recap away notes in `~/.pr-watch-dev/topics/away.md`.";

pub(crate) fn mode_note(now: Option<&str>, told: Option<&str>, topics: &Path) -> Option<String> {
    match (now, told) {
        (Some(mode), _) => Some(mode_line(mode, topics)),
        (None, Some(_)) => Some(RECAP_LINE.to_string()),
        (None, None) => None,
    }
}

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
            "/settle hand-over (answer maintainer's msg in it first):\n\n{handover}"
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
    let dev_chat = crate::devchat::DevChat::is(&hook);
    if !dev_chat && std::env::var_os("PRW_RUNNER").is_some_and(|v| v == "1") {
        return Some(());
    }
    let agy = crate::devchat::DevChat::is_agy(&hook);
    if source == "clear" && !dev_chat {
        return Some(());
    }
    if source == "clear" {
        let session = crate::devchat::DevChat::session_id(&hook);
        crate::settle::grant(
            tools,
            session
                .as_ref()
                .map_or("", prw_types::ConversationId::as_str),
        );
    }
    let handover_file = DevHome::of(tools).join(crate::settle::HANDOVER);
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
    let out = crate::devchat::DevChat::context_output(agy, "SessionStart", &text);
    println!("{out}");
    if dev_chat {
        let _ = fs::remove_file(&handover_file);
        if source == "clear" {
            crate::settle::clear_started(tools);
        }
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
