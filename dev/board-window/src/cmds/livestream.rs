// prw-dev run live <answer file> [<label>]: a headless Claude or Antigravity session's stream, read from stdin, as one line
// per step on the screen, in state/live.log and in <answer file>.live; its session id (conversation id) in <answer file>.sid,
// the model, effort and key source of Claude's init event in .model, .effort and .apikeysource, Antigravity's tokens so far
// in .tokens (the total at the end), and its final answer in <answer file>. session/world.rs runs it beside claude
// as `prw-dev run live <answer> <label>`, the command line the board and the watchdog find a runner session by (reader/procs).
//
//   00:31 read   WORK.md
//   00:32 run    TEST_JOBS=4 tests/run.sh test_sessions
//   00:35 note   The skill now says to use Glob for the tickets folder…
//   00:36 think  Which of the two files holds it…   (a thinking block, when the stream carries one)
//
// An Antigravity stream (init, step_update and a last result event, told from Claude's by their shape) gives the same: a step
// line per tool call, the answer, and its tokens (the sum of the steps' so far, the result's total at the end).
// Every answer passes through here: a field the stream lacks counts as empty, nothing in it can stop the run.
use super::switches::Switches;
use crate::cmds::devhome::DevHome;
use serde_json::{Map, Value};
use std::fs::{self, OpenOptions};
use std::io::{BufRead, Write};
use std::path::{Path, PathBuf};

type Given = Map<String, Value>;

/// A Claude tool's word (a tool not here: its first 6 letters)
const KIND: &[(&str, &str)] = &[
    ("Read", "read"),
    ("Edit", "edit"),
    ("Write", "write"),
    ("MultiEdit", "edit"),
    ("Bash", "run"),
    ("Grep", "search"),
    ("Glob", "find"),
    ("Agent", "agent"),
    ("Task", "agent"),
    ("TodoWrite", "plan"),
    ("WebFetch", "fetch"),
];
const FILES: &[&str] = &["Read", "Edit", "Write", "MultiEdit"];
/// Antigravity's tools by their words
const AGY_KIND: &[(&str, &str)] = &[
    ("run_command", "run"),
    ("view_file", "read"),
    ("read_file", "read"),
    ("list_dir", "read"),
    ("replace_file_content", "edit"),
    ("multi_replace_file_content", "edit"),
    ("write_to_file", "edit"),
    ("sed_file", "edit"),
    ("grep_search", "search"),
    ("find_by_name", "find"),
];
const AGY_WHAT: &[&str] = &[
    "CommandLine",
    "Path",
    "AbsolutePath",
    "TargetFile",
    "File",
    "Query",
    "Pattern",
]; // what a call works on

// Python's ways of printing (runner/ts/pyform.ts): where a person or a test reads the exact text

/// str.split() splits at these
fn py_space(c: char) -> bool {
    matches!(c, '\t'..='\r' | '\x1c'..='\x1f' | ' ' | '\u{85}' | '\u{a0}' | '\u{1680}' | '\u{2000}'..='\u{200a}' | '\u{2028}' | '\u{2029}' | '\u{202f}' | '\u{205f}' | '\u{3000}')
}

/// " ".join(text.split()): its words, one space between them
pub(crate) fn words(text: &str) -> String {
    text.split(py_space)
        .filter(|w| !w.is_empty())
        .collect::<Vec<_>>()
        .join(" ")
}

/// The lines of text.splitlines()
fn splitlines(text: &str) -> Vec<String> {
    let mut lines = vec![String::new()];
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        if matches!(
            c,
            '\n' | '\r' | '\x0b' | '\x0c' | '\x1c'..='\x1e' | '\u{85}' | '\u{2028}' | '\u{2029}'
        ) {
            if c == '\r' && chars.peek() == Some(&'\n') {
                chars.next();
            }
            lines.push(String::new());
        } else {
            lines.last_mut().expect("one line at least").push(c);
        }
    }
    if lines.last().is_some_and(String::is_empty) {
        lines.pop();
    }
    lines
}

/// JavaScript's trim (what the answer's emptiness is judged by)
fn js_trim(text: &str) -> &str {
    text.trim_matches(|c: char| (c.is_whitespace() && c != '\u{85}') || c == '\u{feff}')
}

/// json.dumps(value): ", " between items, ": " after a key, every character past ASCII as \uXXXX (per UTF-16 unit)
pub(crate) fn py_json(value: &Value) -> String {
    match value {
        Value::Null => "null".into(),
        Value::String(s) => {
            let mut out = String::from("\"");
            for c in s.chars() {
                match c {
                    '"' => out.push_str("\\\""),
                    '\\' => out.push_str("\\\\"),
                    '\n' => out.push_str("\\n"),
                    '\r' => out.push_str("\\r"),
                    '\t' => out.push_str("\\t"),
                    '\x08' => out.push_str("\\b"),
                    '\x0c' => out.push_str("\\f"),
                    ' '..='~' => out.push(c),
                    _ => {
                        let mut units = [0u16; 2];
                        for u in c.encode_utf16(&mut units) {
                            out.push_str(&format!("\\u{u:04x}"));
                        }
                    }
                }
            }
            out + "\""
        }
        Value::Array(a) => format!("[{}]", a.iter().map(py_json).collect::<Vec<_>>().join(", ")),
        Value::Object(o) => format!(
            "{{{}}}",
            o.iter()
                .map(|(k, v)| format!("{}: {}", py_json(&Value::String(k.clone())), py_json(v)))
                .collect::<Vec<_>>()
                .join(", ")
        ),
        other => other.to_string(),
    }
}

/// str(value): a text as it is, True and False, None, a number as written; a list or a record as JSON
pub(crate) fn py_str(value: &Value) -> String {
    match value {
        Value::String(s) => s.clone(),
        Value::Bool(b) => if *b { "True" } else { "False" }.into(),
        Value::Null => "None".into(),
        Value::Number(n) => n.to_string(),
        other => py_json(other),
    }
}

/// Whether JavaScript counts the value as true (a text, number or flag that is not empty, zero or false)
pub(crate) fn truthy(v: Option<&Value>) -> bool {
    match v {
        None | Some(Value::Null) | Some(Value::Bool(false)) => false,
        Some(Value::String(s)) => !s.is_empty(),
        Some(Value::Number(n)) => n.as_f64().is_some_and(|f| f != 0.0),
        Some(_) => true,
    }
}

/// A field's text: none for a field that is missing
fn text(v: Option<&Value>) -> String {
    match v {
        None | Some(Value::Null) => String::new(),
        Some(v) => py_str(v),
    }
}

/// The record in a field; an empty one when it is not there or not a record
fn record<'a>(v: Option<&'a Value>) -> &'a Given {
    static NONE: std::sync::LazyLock<Given> = std::sync::LazyLock::new(Map::new);
    v.and_then(Value::as_object).unwrap_or(&NONE)
}

/// The first `n` characters
fn cut(text: &str, n: usize) -> String {
    text.chars().take(n).collect()
}

/// Its words on one line, cut at 150 characters with "…"
fn short(said: &str) -> String {
    let t = words(said);
    if t.chars().count() <= 150 {
        t
    } else {
        cut(&t, 149) + "…"
    }
}

/// What a tool works on: a file (its path from the folder that holds the clone), a command's description, a search, an
/// agent's task; `parent`: the folder that holds the clone
fn what(tool: &str, given: &Given, parent: &str) -> String {
    let field = |k: &str| text(given.get(k));
    if FILES.contains(&tool) {
        return field("file_path").replace(&format!("{parent}/"), "");
    }
    let either = |first: String, second: String| if first.is_empty() { second } else { first };
    match tool {
        "Bash" => either(field("description"), field("command")),
        "Grep" | "Glob" => {
            let path = if truthy(given.get("path")) {
                field("path")
            } else {
                String::new()
            };
            format!("{} {}", field("pattern"), path).trim().to_string()
        }
        "Agent" | "Task" => either(field("description"), cut(&field("prompt"), 80)),
        _ => cut(&py_json(&Value::Object(given.clone())), 120),
    }
}

/// A tool's word: its own, else its name, small, its first 6 letters
fn kind_of(table: &[(&str, &str)], name: &str) -> String {
    table
        .iter()
        .find(|(n, _)| *n == name)
        .map_or_else(|| cut(&name.to_lowercase(), 6), |(_, k)| k.to_string())
}

/// A step's line: "00:31 read   WORK.md"
fn step_line(at: &str, kind: &str, said: &str) -> String {
    format!("{at} {kind:<6} {}", short(said))
}

/// A step line read back: its time, its word and its headline ("17:16", "read", "pr-watch/BUILDING.md"); none for a line that
/// starts with no time
pub fn parse_step(line: &str) -> Option<(&str, &str, &str)> {
    let at = line.get(..5).filter(|t| {
        t.bytes().enumerate().all(|(i, c)| {
            if i == 2 {
                c == b':'
            } else {
                c.is_ascii_digit()
            }
        })
    })?;
    let (kind, said) = line[5..]
        .strip_prefix(' ')?
        .split_once(' ')
        .unwrap_or((&line[6..], ""));
    Some((at, kind, said.trim()))
}

/// The steps of an assistant event: each tool it calls, each thing it says
fn steps_of(event: &Given, parent: &str) -> Vec<(String, String)> {
    let blocks = record(event.get("message"))
        .get("content")
        .and_then(Value::as_array)
        .map_or(&[][..], Vec::as_slice);
    let mut steps = Vec::new();
    for block in blocks.iter().filter_map(Value::as_object) {
        match block.get("type").and_then(Value::as_str) {
            Some("tool_use") => {
                let name = block
                    .get("name")
                    .filter(|n| !n.is_null())
                    .map_or("tool".to_string(), py_str);
                steps.push((
                    kind_of(KIND, &name),
                    what(&text(block.get("name")), record(block.get("input")), parent),
                ));
            }
            Some("thinking") if !js_trim(&text(block.get("thinking"))).is_empty() => {
                steps.push(("think".into(), text(block.get("thinking"))))
            }
            Some("text") if !js_trim(&text(block.get("text"))).is_empty() => {
                steps.push(("note".into(), text(block.get("text"))))
            }
            _ => {}
        }
    }
    steps
}

/// An Antigravity event told from Claude's: it has "event" and no "type"
fn is_agy(event: &Given) -> bool {
    event.get("event").is_some_and(Value::is_string) && !event.contains_key("type")
}

/// The step of a step_update event: a tool call when it starts (it comes again when it is done), else none
fn agy_step(event: &Given, parent: &str) -> Option<(String, String)> {
    let u = record(event.get("step_update"));
    if u.get("step_type").and_then(Value::as_str) != Some("tool")
        || u.get("state").and_then(Value::as_str) != Some("ACTIVE")
    {
        return None;
    }
    let given = record(record(u.get("tool_info")).get("parameters"));
    let name = text(u.get("tool_name"));
    let said = match AGY_WHAT.iter().find(|k| truthy(given.get(**k))) {
        Some(k) => text(given.get(*k))
            .replacen("file://", "", 1)
            .replace(&format!("{parent}/"), ""),
        None => cut(&py_json(&Value::Object(given.clone())), 120),
    };
    Some((kind_of(AGY_KIND, &name), said))
}

/// The answer's last line, for the end step; "no answer" when it has none
fn last_line(answer: &str) -> String {
    let trimmed = js_trim(answer);
    if trimmed.is_empty() {
        "no answer".into()
    } else {
        splitlines(trimmed).pop().unwrap_or_default()
    }
}

/// Where a follow writes: `live`: live.log, `parent`: the folder that holds the clone, `at`: the time of a step, `print`:
/// the screen, `spend`: a keyed session's cost, `by_token`: the session runs on the ant sign-in's token
pub struct To<'a> {
    pub live: &'a Path,
    pub parent: &'a str,
    pub at: &'a dyn Fn() -> String,
    pub by_token: bool,
    pub print: &'a mut dyn FnMut(&str),
    pub spend: &'a mut dyn FnMut(f64),
}

/// `line` and a new line at the end of `file`; a failure is not the stream's
fn append(file: &Path, line: &str) {
    if let Ok(mut f) = OpenOptions::new().create(true).append(true).open(file) {
        let _ = writeln!(f, "{line}");
    }
}

/// A number as JavaScript writes it: a whole one without a point
fn number(n: f64) -> String {
    if n.fract() == 0.0 && n.abs() < 1e15 {
        format!("{}", n as i64)
    } else {
        n.to_string()
    }
}

/// The file beside the answer: `<answer><suffix>`
fn beside(answer: &Path, suffix: &str) -> PathBuf {
    PathBuf::from(format!("{}{suffix}", answer.display()))
}

/// What an Antigravity event adds: its conversation id in .sid, a step, the tokens so far, the answer at the result.
/// Returns the answer when the event is the result
fn agy_event(
    event: &Given,
    answer: &Path,
    sid: &mut String,
    tokens: &mut f64,
    parent: &str,
    say: &mut dyn FnMut(&str, &str),
) -> Option<String> {
    let kind = event.get("event").and_then(Value::as_str).unwrap_or("");
    let got = match kind {
        "result" => record(event.get("result")),
        "init" => event,
        _ => record(event.get("step_update")),
    };
    if let Some(id) = got
        .get("conversation_id")
        .and_then(Value::as_str)
        .filter(|i| !i.is_empty() && *i != sid.as_str())
    {
        *sid = id.to_string();
        let _ = fs::write(beside(answer, ".sid"), format!("{sid}\n"));
    }
    if kind == "step_update" {
        if let Some((k, said)) = agy_step(event, parent) {
            say(&k, &said);
        }
    }
    if kind == "init" {
        let _ = fs::write(beside(answer, ".tokens"), "0\n"); // the board's row: tokens so far
    }
    if let Some(used) = record(event.get("step_update"))
        .get("usage")
        .and_then(|u| u.get("total_tokens"))
        .and_then(Value::as_f64)
    {
        *tokens += used;
        let _ = fs::write(beside(answer, ".tokens"), format!("{}\n", number(*tokens)));
    }
    if kind == "result" {
        let total = got
            .get("usage")
            .and_then(|u| u.get("total_tokens"))
            .and_then(Value::as_f64)
            .unwrap_or(0.0);
        let _ = fs::write(beside(answer, ".tokens"), format!("{}\n", number(total)));
        return Some(if truthy(got.get("response")) {
            text(got.get("response"))
        } else {
            String::new()
        });
    }
    None
}

/// The stream's `lines` read to their end, a step line each, then the answer file and the `end` step. A line that is no
/// JSON record is skipped
pub fn follow(lines: impl Iterator<Item = String>, answer_file: &Path, label: &str, to: To) {
    let To {
        live,
        parent,
        at,
        by_token,
        print,
        spend,
    } = to;
    let mut say = |kind: &str, said: &str| {
        let line = step_line(&at(), kind, said);
        print(&line);
        append(live, &line);
        append(&beside(answer_file, ".live"), &line);
    };
    say("start", &format!("{label} session"));
    let mut answer = String::new();
    let mut sid = String::new();
    let mut tokens = 0.0; // Antigravity's, summed over the steps (the result gives the total)
    let mut keyed = false; // the session runs on the API credit: its cost is counted
    for raw in lines {
        let Ok(Value::Object(event)) = serde_json::from_str::<Value>(&raw) else {
            continue;
        };
        if is_agy(&event) {
            if let Some(result) =
                agy_event(&event, answer_file, &mut sid, &mut tokens, parent, &mut say)
            {
                answer = result;
            }
            continue;
        }
        if let Some(id) = event
            .get("session_id")
            .and_then(Value::as_str)
            .filter(|i| !i.is_empty() && *i != sid)
        {
            sid = id.to_string(); // <answer file>.sid: the runner resumes a session the network or a pause cut off
            let _ = fs::write(beside(answer_file, ".sid"), format!("{sid}\n"));
        }
        let kind = (
            event.get("type").and_then(Value::as_str),
            event.get("subtype").and_then(Value::as_str),
        );
        if kind == (Some("system"), Some("init")) {
            keyed = by_token
                || event.get("apiKeySource").and_then(Value::as_str) == Some("ANTHROPIC_API_KEY"); // a bearer token says "none"
            for part in ["model", "effort", "apiKeySource"] {
                // <answer file>.model, .effort: what "default" runs on, at what effort
                if let Some(v) = event
                    .get(part)
                    .filter(|v| !v.is_null() && v.as_str() != Some(""))
                {
                    let _ = fs::write(
                        beside(answer_file, &format!(".{}", part.to_lowercase())),
                        format!("{}\n", py_str(v)),
                    );
                }
            }
        }
        match kind.0 {
            Some("assistant") => steps_of(&event, parent)
                .iter()
                .for_each(|(k, said)| say(k, said)),
            Some("result") => {
                answer = if truthy(event.get("result")) {
                    text(event.get("result"))
                } else {
                    String::new()
                };
                if let (true, Some(usd)) =
                    (keyed, event.get("total_cost_usd").and_then(Value::as_f64))
                {
                    spend(usd);
                }
            }
            _ => {}
        }
    }
    let _ = fs::write(answer_file, format!("{answer}\n"));
    say("end", &last_line(&answer));
}

const USAGE: &str = "live: usage: prw-dev run live <answer file> [<label>]";

/// `prw-dev run live <answer file> [<label>]`: the stream on stdin followed to its end; exit 0, 1 on a wrong call
pub fn main(tools: &Path, args: &[String]) -> i32 {
    let Some(answer) = args.first() else {
        eprintln!("{USAGE}");
        return 1;
    };
    let label = args.get(1).map_or("session", String::as_str);
    let repo = std::env::var_os("PR_WATCH_REPO")
        .filter(|r| !r.is_empty())
        .map(PathBuf::from)
        .or_else(|| tools.parent().map(Path::to_path_buf))
        .unwrap_or_default();
    let parent = repo
        .parent()
        .map(|p| p.display().to_string())
        .unwrap_or_default();
    let state = DevHome::of(&tools).join("state");
    let at = || jiff::Zoned::now().strftime("%H:%M").to_string();
    let mut print = |l: &str| {
        let _ = writeln!(std::io::stdout(), "{l}");
    };
    let mut spend = |usd: f64| Switches::spend(&state, usd, jiff::Timestamp::now());
    let lines = std::io::stdin()
        .lock()
        .split(b'\n')
        .map_while(Result::ok)
        .map(|b| String::from_utf8_lossy(&b).into_owned());
    follow(
        lines,
        Path::new(answer),
        label,
        To {
            live: &state.join("live.log"),
            parent: &parent,
            at: &at,
            by_token: std::env::var_os("PRW_API_TOKEN").is_some(),
            print: &mut print,
            spend: &mut spend,
        },
    );
    0
}
