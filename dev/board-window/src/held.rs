// The dev chat's second guard (`dev-guard`): a quiz or a message to a PR Watch session is held once, with the DECISIONS
// lines on its words, the pictures it names that the session never read or never opened and the refusals of that session's own guard. The same call sent again passes
// (the maintainer, 2026-11-03: "Queue it").
use regex::Regex;
use serde_json::{json, Value};
use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

/// Words whose DECISIONS lines the maintainer has already settled, found plain in a quiz or a message
const WORDS: &[&str] = &["draft", "ready", "merge", "rebase", "approve", "park"];
const MOST_LINES: usize = 6;

/// Where things are; the binary fills it from the machine, a test from a made-up world
pub struct World {
    pub decisions: PathBuf,
    pub held_dir: PathBuf,
    /// `prw sessions --json`'s text
    pub sessions: String,
}

impl World {
    pub fn live() -> World {
        let exe = std::env::current_exe().unwrap_or_default();
        let decisions = exe.ancestors().map(|d| d.join("DECISIONS.md")).find(|p| p.exists()).unwrap_or_default();
        let sessions = Command::new("prw").args(["sessions", "--json"]).output().map(|o| o.stdout).unwrap_or_default();
        World { decisions, held_dir: std::env::temp_dir().join("dev-guard-held"), sessions: String::from_utf8_lossy(&sessions).into() }
    }

    /// The hold's text for this call, or None to let it pass (a call already held once passes)
    pub fn hold(&self, hook: &Value) -> Option<String> {
        let input = hook.get("tool_input")?;
        let (text, session) = match hook.get("tool_name")?.as_str()? {
            "AskUserQuestion" => (strings(input), None),
            "SendMessage" => {
                let to = input.get("to")?.as_str()?.trim_start_matches("uds:");
                (input.get("message")?.as_str()?.to_string(), Some(session_guard(&self.sessions, to)?))
            }
            _ => return None,
        };
        let seen = seen_file(hook, &self.held_dir);
        let shown = std::fs::read_to_string(&seen).unwrap_or_default();
        let mut lines = decisions_lines(&text, &self.decisions); // a line shown in this session is not shown again
        lines.retain(|l| !shown.lines().any(|s| s == l));
        lines.truncate(MOST_LINES);
        let fresh = lines.clone();
        if hook["tool_name"] == "AskUserQuestion" {
            lines.extend(letters(input));
        }
        if session.is_none() {
            let transcript = hook["transcript_path"].as_str().and_then(|p| std::fs::read_to_string(p).ok()).unwrap_or_default();
            if text.to_lowercase().contains(".png") {
                lines.extend(png_unread(&text, &transcript));
            }
            lines.extend(png_unopened(&text, &transcript));
        }
        if let Some(guard) = session.flatten() {
            lines.extend(session_refusals(&text, &guard));
        }
        if lines.is_empty() || already_held(hook, &self.held_dir) {
            return None;
        }
        if !fresh.is_empty() {
            let _ = std::fs::create_dir_all(&self.held_dir).and_then(|_| std::fs::write(&seen, shown + &fresh.join("\n") + "\n"));
        }
        Some(format!("held once: check these, then send the same call again.\n{}", lines.join("\n")))
    }
}

// Every string of a quiz: questions, headers, option labels and descriptions
fn strings(v: &Value) -> String {
    match v {
        Value::String(s) => format!("{s}\n"),
        Value::Array(a) => a.iter().map(strings).collect(),
        Value::Object(o) => o.values().map(strings).collect(),
        _ => String::new(),
    }
}

// The telling words in the text: the word after each `prw`, and the settled words above
fn telling(text: &str) -> Vec<String> {
    let low = text.to_lowercase();
    let words: Vec<&str> = low.split(|c: char| !c.is_alphanumeric() && c != '-').filter(|w| !w.is_empty()).collect();
    let mut out: Vec<String> = Vec::new();
    for (i, w) in words.iter().enumerate() {
        let hit = if *w == "prw" { words.get(i + 1).map(|n| format!("prw {n}")) } else { WORDS.contains(w).then(|| w.to_string()) };
        out.extend(hit.filter(|h| !out.contains(h)));
    }
    out
}

// `DECISIONS.md:<line>` and its first 120 characters, for each bullet title or "Then (" line on a telling word
fn decisions_lines(text: &str, decisions: &Path) -> Vec<String> {
    let (words, file) = (telling(text), std::fs::read_to_string(decisions).unwrap_or_default());
    let mut out = Vec::new();
    for (n, line) in file.lines().enumerate() {
        let t = line.trim_start();
        if !(t.starts_with("- **") || t.contains("Then (")) {
            continue;
        }
        let low = line.to_lowercase();
        if words.iter().any(|w| contains_word(&low, w)) {
            out.push(format!("DECISIONS.md:{}  {}", n + 1, t.chars().take(120).collect::<String>()));
        }
    }
    out
}

fn contains_word(line: &str, word: &str) -> bool {
    line.match_indices(word).any(|(i, _)| {
        let before = line[..i].chars().next_back();
        let after = line[i + word.len()..].chars().next();
        !before.is_some_and(char::is_alphanumeric) && !after.is_some_and(char::is_alphanumeric)
    })
}

// The session's guard hook command out of its live launch, by the session's id
// None: no such session. Some(None): a session with no guard hook
fn session_guard(sessions: &str, id: &str) -> Option<Option<String>> {
    let all: Value = serde_json::from_str(sessions).ok()?;
    let session = all.get("sessions")?.as_array()?.iter().find(|s| s["id"] == id)?;
    let args = session["command"].as_array().cloned().unwrap_or_default();
    let settings = args.iter().position(|a| a == "--settings").and_then(|i| args.get(i + 1)).and_then(Value::as_str);
    let settings: Value = settings.and_then(|s| serde_json::from_str(s).ok()).unwrap_or(Value::Null);
    let hooks = settings["hooks"]["PreToolUse"].as_array().cloned().unwrap_or_default();
    Some(hooks.iter().flat_map(|e| e["hooks"].as_array().into_iter().flatten()).find_map(|h| {
        h["command"].as_str().filter(|c| c.contains(" guard ")).map(String::from)
    }))
}

// A `command` in backticks is tried as a Bash call, a path as a Write; the guard's reason for each refusal
fn session_refusals(message: &str, guard: &str) -> Vec<String> {
    let mut calls: Vec<Value> = message
        .split('`')
        .skip(1)
        .step_by(2)
        .filter(|c| !c.contains('\n') && !has_placeholder(c))
        .map(|c| json!({"tool_name": "Bash", "tool_input": {"command": c}}))
        .collect();
    let paths = message.split(|c: char| c.is_whitespace() || "`'\",;()".contains(c)).filter(|w| w.contains('/') && w.starts_with(['/', '~', '$']));
    calls.extend(paths.map(|p| json!({"tool_name": "Write", "tool_input": {"file_path": p}})));
    calls.iter().filter_map(|call| try_guard(guard, call)).collect()
}

// A `<word>` is a blank for the reader to fill in, not a redirect: such a text is not a command to try
fn has_placeholder(text: &str) -> bool {
    Regex::new(r"<[A-Za-z][\w .-]*>").expect("pattern").is_match(text)
}

// The trial runs on a state folder of its own, so the guard's refusal record never reaches the installed PR Watch.
// The one file the guard reads for its answer (`lent.json`, the handed changes) is copied in.
fn try_guard(guard: &str, call: &Value) -> Option<String> {
    let trial = std::env::temp_dir().join(format!("dev-guard-trial-{}-{:?}", std::process::id(), std::thread::current().id()).replace(['(', ')'], ""));
    std::fs::create_dir_all(&trial).ok()?;
    let real = std::env::var_os("PRW_STATE_DIR").map(PathBuf::from).or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".pr-watch")));
    if let Some(real) = real {
        let _ = std::fs::copy(real.join("lent.json"), trial.join("lent.json"));
    }
    let out = run_guard(guard, call, &trial);
    let _ = std::fs::remove_dir_all(&trial);
    let out = out?;
    (out.status.code() == Some(2)).then(|| format!("session guard: {}", String::from_utf8_lossy(&out.stderr).trim()))
}

fn run_guard(guard: &str, call: &Value, state: &Path) -> Option<std::process::Output> {
    let mut child = Command::new("sh").args(["-c", guard]).env("PRW_STATE_DIR", state).stdin(Stdio::piped()).stdout(Stdio::null()).stderr(Stdio::piped()).spawn().ok()?;
    child.stdin.take()?.write_all(call.to_string().as_bytes()).ok()?;
    child.wait_with_output().ok()
}

// The file of the DECISIONS lines already shown in this hook's session
fn seen_file(hook: &Value, dir: &Path) -> PathBuf {
    let id: String = hook["session_id"].as_str().unwrap_or("").chars().filter(|c| c.is_alphanumeric() || *c == '-').collect();
    dir.join(format!("seen-{id}"))
}

// True when this exact call was held before; else it is marked held
fn already_held(hook: &Value, dir: &Path) -> bool {
    let mut h = DefaultHasher::new();
    hook["tool_name"].hash(&mut h);
    hook["tool_input"].to_string().hash(&mut h);
    let mark = dir.join(format!("{:016x}", h.finish()));
    let seen = mark.exists();
    if !seen {
        let _ = std::fs::create_dir_all(dir).and_then(|_| std::fs::write(&mark, ""));
    }
    seen
}

// Option labels named by a dig's letters ("A+D", "B: hide button", "Option C"): the maintainer reads none of them
// (2026-11-09 12:28: "I don't know what A B C D means"). Each option says what the press does.
fn letters(input: &Value) -> Vec<String> {
    let named = Regex::new(r"^(Option )?[A-F]\d?(\+[A-F]\d?)*([:)]| \(|$)").expect("pattern");
    let labels = input["questions"].as_array().into_iter().flatten().flat_map(|q| q["options"].as_array().into_iter().flatten());
    labels
        .filter_map(|o| o["label"].as_str())
        .filter(|l| named.is_match(l))
        .map(|l| format!("option \"{l}\" is named by a letter: say what the press does instead"))
        .collect()
}

// The picture rule that holds a quiz about a picture unless `open <png>` ran in the same turn (since the maintainer's last real
// message) and every .png path in the turn's words is absolute. The dev chat quizzed on mockups it never opened, or gave a
// path the maintainer cannot click: 2026-10-27, 10-31, 11-07 02:16, 11-08 02:13 (talking-to-the-maintainer.md, "Pictures
// come with full paths").
const PICTURE_WORDS: &[&str] = &["picture", "mockup", "screenshot"];

/// Held lines for a quiz whose text is `quiz`: what the turn in `transcript` (the session's JSONL) did not do
fn png_unopened(quiz: &str, transcript: &str) -> Vec<String> {
    let (said, commands) = turn(transcript);
    let words = format!("{said}\n{quiz}");
    let re = Regex::new(r"(?i)[\w./~@+-]+\.png\b").expect("png pattern");
    let mut pngs: Vec<&str> = re.find_iter(&words).map(|m| m.as_str()).collect();
    pngs.dedup();
    if pngs.is_empty() && !names_a_picture(&words) {
        return Vec::new();
    }
    let mut lines = Vec::new();
    if !commands.iter().any(|c| opens_a_png(c)) {
        let target = pngs.first().map_or("<the picture's absolute path>", |p| *p);
        lines.push(format!("png-not-opened: no `open <png>` ran since the maintainer's last message. Run `open {target}` before the quiz."));
    }
    for p in pngs.iter().filter(|p| !p.starts_with(['/', '~'])) {
        lines.push(format!("png-not-absolute: {p} is not absolute, so it cannot be clicked. Write the full path."));
    }
    lines
}

// The picture words and a path-like word (a slash and an extension, or a leading slash) on one line
fn names_a_picture(text: &str) -> bool {
    text.lines().any(|l| {
        let low = l.to_lowercase();
        PICTURE_WORDS.iter().any(|w| low.contains(w))
            && l.split_whitespace().any(|t| t.starts_with(['/', '~']) || (t.contains('/') && !t.contains("://") && t.rsplit('/').next().is_some_and(|f| f.contains('.'))))
    })
}

// Some segment of the command is `open ... <something>.png`
fn opens_a_png(cmd: &str) -> bool {
    cmd.split(|c| matches!(c, ';' | '&' | '|' | '\n'))
        .any(|s| s.split_whitespace().next() == Some("open") && s.to_lowercase().contains(".png"))
}

// The assistant's words and the Bash commands since the last real user message
fn turn(transcript: &str) -> (String, Vec<String>) {
    let (mut said, mut commands) = (String::new(), Vec::new());
    for line in transcript.lines().filter_map(|l| serde_json::from_str::<Value>(l).ok()) {
        if real_user_message(&line) {
            (said, commands) = (String::new(), Vec::new());
            continue;
        }
        for b in line["message"]["content"].as_array().into_iter().flatten() {
            if line["type"] != "assistant" {
                continue;
            }
            match b["type"].as_str() {
                Some("text") => said.extend(b["text"].as_str().map(|t| format!("{t}\n"))),
                Some("tool_use") if b["name"] == "Bash" => commands.extend(b["input"]["command"].as_str().map(String::from)),
                _ => {}
            }
        }
    }
    (said, commands)
}

// A user line with text the maintainer typed: not a tool result, not a meta line
fn real_user_message(line: &Value) -> bool {
    if line["type"] != "user" || line["isMeta"] == true {
        return false;
    }
    match &line["message"]["content"] {
        Value::String(s) => !s.is_empty(),
        Value::Array(a) => a.iter().any(|b| b["type"] == "text"),
        _ => false,
    }
}

// The picture rule that holds a quiz that names a .png unless the session read that picture first (the maintainer's dev chat
// quizzed on mockups it had not looked at, three times; 2026-11-07). A Read of the png counts, and so does a Read of an image
// whose name holds the png's stem when a Bash command of the session names both (a resized copy).
const IMAGES: &[&str] = &["png", "jpg", "jpeg", "webp"];

/// One held line per png path in `text` that the transcript (the session's JSONL) shows no Read of
fn png_unread(text: &str, transcript: &str) -> Vec<String> {
    let re = Regex::new(r"(?i)[\w./~@+-]+\.png\b").expect("png pattern");
    let mut paths: Vec<&str> = re.find_iter(text).map(|m| m.as_str()).collect();
    paths.dedup();
    if paths.is_empty() {
        return Vec::new();
    }
    let (reads, bashes) = tool_calls(transcript);
    paths
        .into_iter()
        .filter(|p| !was_read(p, &reads, &bashes))
        .map(|p| format!("png-unread: {p} was not read in this session. Read the picture and open it (`open {p}`) before the quiz."))
        .collect()
}

fn file_name(path: &str) -> &str {
    path.rsplit('/').next().unwrap_or(path)
}

fn stem(file: &str) -> &str {
    file.rsplit_once('.').map_or(file, |(s, _)| s)
}

fn is_image(file: &str) -> bool {
    file.rsplit_once('.').is_some_and(|(_, e)| IMAGES.contains(&e.to_lowercase().as_str()))
}

fn was_read(png: &str, reads: &[String], bashes: &[String]) -> bool {
    let (file, stem) = (file_name(png), stem(file_name(png)));
    reads.iter().map(|r| file_name(r)).any(|r| {
        r == file || (r.contains(stem) && is_image(r) && bashes.iter().any(|b| b.contains(file) && b.contains(r)))
    })
}

// The file paths of the transcript's Read calls, and the commands of its Bash calls
fn tool_calls(transcript: &str) -> (Vec<String>, Vec<String>) {
    let (mut reads, mut bashes) = (Vec::new(), Vec::new());
    for line in transcript.lines().filter_map(|l| serde_json::from_str::<Value>(l).ok()) {
        for b in line["message"]["content"].as_array().into_iter().flatten().filter(|b| b["type"] == "tool_use") {
            match b["name"].as_str() {
                Some("Read") => reads.extend(b["input"]["file_path"].as_str().map(String::from)),
                Some("Bash") => bashes.extend(b["input"]["command"].as_str().map(String::from)),
                _ => {}
            }
        }
    }
    (reads, bashes)
}
