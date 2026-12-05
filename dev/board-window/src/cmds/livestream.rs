use super::switches::Switches;
use crate::cmds::devhome::DevHome;
use crate::whole::Whole;
use serde_json::{Map, Value};
use std::fmt::Write as _;
use std::fs::{self, OpenOptions};
use std::io::{BufRead, Write};
use std::path::{Path, PathBuf};

type Given = Map<String, Value>;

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
pub const AGY_RUN: &str = "run_command";
pub const AGY_SCHEDULE: &str = "schedule";
pub const AGY_KIND: &[(&str, &str)] = &[
    (AGY_RUN, "run"),
    (AGY_SCHEDULE, "schedule"),
    ("view_file", "read"),
    ("read_file", "read"),
    ("list_dir", "read"),
    ("edit_file", "edit"),
    ("write_file", "edit"),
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
];

fn py_space(c: char) -> bool {
    matches!(c, '\t'..='\r' | '\x1c'..='\x1f' | ' ' | '\u{85}' | '\u{a0}' | '\u{1680}' | '\u{2000}'..='\u{200a}' | '\u{2028}' | '\u{2029}' | '\u{202f}' | '\u{205f}' | '\u{3000}')
}

pub(crate) fn words(text: &str) -> String {
    text.split(py_space)
        .filter(|w| !w.is_empty())
        .collect::<Vec<_>>()
        .join(" ")
}

fn splitlines(text: &str) -> Vec<String> {
    let mut lines = Vec::new();
    let mut current = String::new();
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        if matches!(
            c,
            '\n' | '\r' | '\x0b' | '\x0c' | '\x1c'..='\x1e' | '\u{85}' | '\u{2028}' | '\u{2029}'
        ) {
            if c == '\r' && chars.peek() == Some(&'\n') {
                chars.next();
            }
            lines.push(std::mem::take(&mut current));
        } else {
            current.push(c);
        }
    }
    if !current.is_empty() {
        lines.push(current);
    }
    lines
}

fn js_trim(text: &str) -> &str {
    text.trim_matches(|c: char| (c.is_whitespace() && c != '\u{85}') || c == '\u{feff}')
}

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
                            let _ = write!(out, "\\u{u:04x}");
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

pub(crate) fn py_str(value: &Value) -> String {
    match value {
        Value::String(s) => s.clone(),
        Value::Bool(b) => if *b { "True" } else { "False" }.into(),
        Value::Null => "None".into(),
        Value::Number(n) => n.to_string(),
        other => py_json(other),
    }
}

pub(crate) fn truthy(v: Option<&Value>) -> bool {
    match v {
        None | Some(Value::Null | Value::Bool(false)) => false,
        Some(Value::String(s)) => !s.is_empty(),
        Some(Value::Number(n)) => n.as_f64().is_some_and(|f| f != 0.0),
        Some(_) => true,
    }
}

fn text(v: Option<&Value>) -> String {
    match v {
        None | Some(Value::Null) => String::new(),
        Some(v) => py_str(v),
    }
}

fn record(v: Option<&Value>) -> &Given {
    static NONE: std::sync::LazyLock<Given> = std::sync::LazyLock::new(Map::new);
    v.and_then(Value::as_object).unwrap_or(&NONE)
}

fn cut(text: &str, n: usize) -> String {
    text.chars().take(n).collect()
}

fn short(said: &str) -> String {
    let t = words(said);
    if t.chars().count() <= 150 {
        t
    } else {
        cut(&t, 149) + "…"
    }
}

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

fn kind_of(table: &[(&str, &str)], name: &str) -> String {
    table
        .iter()
        .find(|(n, _)| *n == name)
        .map_or_else(|| cut(&name.to_lowercase(), 6), |(_, k)| k.to_string())
}

pub(crate) fn step_line(at: &str, kind: &str, said: &str) -> String {
    format!("{at} {kind:<6} {}", short(said))
}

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
                steps.push(("think".into(), text(block.get("thinking"))));
            }
            Some("text") if !js_trim(&text(block.get("text"))).is_empty() => {
                steps.push(("note".into(), text(block.get("text"))));
            }
            _ => {}
        }
    }
    steps
}

fn is_agy(event: &Given) -> bool {
    event.get("event").is_some_and(Value::is_string) && !event.contains_key("type")
}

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

fn last_line(answer: &str) -> String {
    let trimmed = js_trim(answer);
    if trimmed.is_empty() {
        "no answer".into()
    } else {
        splitlines(trimmed).pop().unwrap_or_default()
    }
}

pub struct To<'a> {
    pub live: &'a Path,
    pub parent: &'a str,
    pub at: &'a dyn Fn() -> String,
    pub by_token: bool,
    pub print: &'a mut dyn FnMut(&str),
    pub spend: &'a mut dyn FnMut(f64),
}

pub(crate) fn append(file: &Path, line: &str) {
    if let Ok(mut f) = OpenOptions::new().create(true).append(true).open(file) {
        let _ = writeln!(f, "{line}");
    }
}

fn number(n: f64) -> String {
    if n.fract() == 0.0 && n.abs() < 1e15 {
        format!("{}", Whole::of(n))
    } else {
        n.to_string()
    }
}

fn beside(answer: &Path, suffix: &str) -> PathBuf {
    PathBuf::from(format!("{}{suffix}", answer.display()))
}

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
        let _ = fs::write(beside(answer, ".tokens"), "0\n");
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
    let mut tokens = 0.0;
    let mut keyed = false;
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
            sid = id.to_string();
            let _ = fs::write(beside(answer_file, ".sid"), format!("{sid}\n"));
        }
        let kind = (
            event.get("type").and_then(Value::as_str),
            event.get("subtype").and_then(Value::as_str),
        );
        if kind == (Some("system"), Some("init")) {
            keyed = by_token
                || event.get("apiKeySource").and_then(Value::as_str) == Some("ANTHROPIC_API_KEY");
            for part in ["model", "effort", "apiKeySource"] {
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
                    let _ = fs::write(beside(answer_file, ".usd"), format!("{usd}\n"));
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
    let state = DevHome::of(tools).join("state");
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
