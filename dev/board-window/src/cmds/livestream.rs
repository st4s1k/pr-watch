use super::streamspan::StreamSpan;
use super::switches::Switches;
use crate::cmds::devhome::DevHome;
use crate::whole::Whole;
use prw_core::cli::Cli;
use serde_json::Value;
use std::fmt::Write as _;
use std::fs::{self, OpenOptions};
use std::io::{BufRead, Write};
use std::path::{Path, PathBuf};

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
    let span = StreamSpan::over(answer_file);
    let mut answer = String::new();
    let mut sid = String::new();
    let mut tokens = 0.0;
    let mut keyed = false;
    for raw in lines {
        let Some((cli, event)) = Cli::ALL.into_iter().find_map(|cli| {
            cli.provider()
                .parse_stream_line(&raw, parent)
                .map(|ev| (cli, ev))
        }) else {
            continue;
        };
        span.take(&event);
        if let Some(id) = event.session_id.as_deref().filter(|id| *id != sid.as_str()) {
            sid = id.to_string();
            let _ = fs::write(beside(answer_file, ".sid"), format!("{sid}\n"));
        }
        if event.init {
            if cli == Cli::Agy {
                let _ = fs::write(beside(answer_file, ".tokens"), "0\n");
            } else {
                keyed = by_token || event.api_key_source.as_deref() == Some("ANTHROPIC_API_KEY");
                for (part, val) in [
                    ("model", &event.model),
                    ("effort", &event.effort),
                    ("apikeysource", &event.api_key_source),
                ] {
                    if let Some(v) = val {
                        let _ =
                            fs::write(beside(answer_file, &format!(".{part}")), format!("{v}\n"));
                    }
                }
            }
        }
        for step in &event.steps {
            say(&step.kind, &step.text);
        }
        if let Some(used) = event.tokens_delta {
            tokens += used;
            let _ = fs::write(
                beside(answer_file, ".tokens"),
                format!("{}\n", number(tokens)),
            );
        }
        if let Some(total) = event.tokens_total {
            let _ = fs::write(
                beside(answer_file, ".tokens"),
                format!("{}\n", number(total)),
            );
        }
        if let Some(res) = event.result {
            answer = res;
            if let (true, Some(usd)) = (keyed, event.cost_usd) {
                let _ = fs::write(beside(answer_file, ".usd"), format!("{usd}\n"));
                spend(usd);
            }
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
