// A runner's Claude session followed live, in lines (the maintainer, 2026-10-13: "a [ Session ] button for inflight that
// opens a terminal window that I can watch, how it thinks, what it does"): one transcript entry in lines. Its words, its
// thinking when the transcript keeps it (Claude Code mostly keeps it empty), each tool in one line (an edit with its
// change), each result cut after its first lines. follow.rs reads the transcript and draws the window.
//
//   18:31 claude  I will fix the read.
//   18:31 run     tests/run.sh test_x
//                 ok
//   18:32 edit    /w/a.py
//                 - a = 1
//                 + a = 2
use serde_json::Value;

pub const DIM: &str = "\x1b[2m";
pub const BOLD: &str = "\x1b[1m";
pub const CYAN: &str = "\x1b[36m";
pub const RED: &str = "\x1b[31m";
pub const END: &str = "\x1b[0m";
const PAD: &str = "              "; // under the time and the word: "18:31 claude  "
const RESULT_LINES: usize = 6; // a result's first lines; the rest counted
const EDIT_LINES: usize = 12; // an edit's lines on each side
pub const IDLE: f64 = 3.0; // seconds with nothing new before the end is said

/// A value as the line shows it: a text as it is, nothing as "", true and false as "True" and "False", else its JSON
fn text(v: &Value) -> String {
    match v {
        Value::Null => String::new(),
        Value::String(s) => s.clone(),
        Value::Bool(b) => (if *b { "True" } else { "False" }).to_string(),
        other => serde_json::to_string(other).unwrap_or_default(),
    }
}

/// Whether a value counts as given, as JavaScript's `||` reads it: not null, false, 0 or ""
fn given(v: &Value) -> bool {
    match v {
        Value::Null | Value::Bool(false) => false,
        Value::String(s) => !s.is_empty(),
        Value::Number(n) => n.as_f64().is_some_and(|f| f != 0.0),
        _ => true,
    }
}

/// The step's time, this Mac's: "18:31"; "" when the entry has none
fn clock(entry: &Value) -> String {
    entry["timestamp"].as_str().and_then(|t| t.parse::<jiff::Timestamp>().ok()).map_or(String::new(), crate::progress::lines::hm)
}

/// Lines of `said`: the first after the time and the word, the rest under it; `colour` wraps each
fn block(at: &str, word: &str, said: &str, colour: &str) -> Vec<String> {
    let close = if colour.is_empty() { "" } else { END };
    let mut rows = said.trim_end_matches('\n').split('\n');
    let first = format!("{at:<5} {word:<7} {colour}{}{close}", rows.next().unwrap_or(""));
    std::iter::once(first).chain(rows.map(|r| format!("{PAD}{colour}{r}{close}"))).collect()
}

fn more(n: usize) -> String {
    format!("{PAD}{DIM}… {n} more lines{END}")
}

/// A tool's word (the same as the devboard's Watch): its own, else its name, small, its first 7 letters
fn word(name: &str) -> String {
    let own = match name {
        "Read" => "read",
        "Edit" | "MultiEdit" => "edit",
        "Write" => "write",
        "Bash" => "run",
        "Grep" => "search",
        "Glob" => "find",
        "Agent" | "Task" => "agent",
        "TodoWrite" => "plan",
        "WebFetch" => "fetch",
        _ => return name.to_lowercase().chars().take(7).collect(),
    };
    own.to_string()
}

/// A tool's line: its word and what it works on; an edit with its change
fn tool(at: &str, name: &str, args: &Value) -> Vec<String> {
    let word = word(name);
    if name == "Bash" {
        return block(at, &word, &text(&args["command"]), BOLD);
    }
    if ["Read", "Write", "Edit", "MultiEdit", "NotebookEdit"].contains(&name) {
        let path = if args.get("file_path").is_some() { &args["file_path"] } else { &args["notebook_path"] };
        let mut lines = block(at, &word, &text(path), BOLD);
        if name == "Edit" {
            for (sign, colour, said) in [("- ", RED, text(&args["old_string"])), ("+ ", CYAN, text(&args["new_string"]))] {
                let rows: Vec<&str> = said.split('\n').collect();
                lines.extend(rows.iter().take(EDIT_LINES).map(|r| format!("{PAD}{colour}{sign}{r}{END}")));
                if rows.len() > EDIT_LINES {
                    lines.push(more(rows.len() - EDIT_LINES));
                }
            }
        }
        if name == "Write" {
            let n = text(&args["content"]).split('\n').count();
            lines.last_mut().expect("a block has a line").push_str(&format!("{DIM} ({n} lines){END}"));
        }
        return lines;
    }
    let what = ["pattern", "description", "url", "query"].iter().map(|k| &args[*k]).find(|v| given(v));
    let json = if args.is_object() { args.to_string() } else { "{}".to_string() };
    let said = what.map_or_else(|| json.chars().take(200).collect(), text);
    block(at, &word, &said, BOLD)
}

/// A result's first lines, dim (an error red, led by ✕), and how many more
fn result(content: &Value, error: &Value) -> Vec<String> {
    let said = match content {
        Value::String(s) => s.clone(),
        Value::Array(parts) => parts.iter().filter(|c| c["type"] == "text").map(|c| text(&c["text"])).collect::<Vec<_>>().join("\n"),
        _ => String::new(),
    };
    let rows: Vec<&str> = if said.trim().is_empty() { vec![] } else { said.trim_end_matches('\n').split('\n').collect() };
    if given(error) {
        let red: Vec<String> = rows.iter().take(RESULT_LINES).map(|r| format!("{PAD}{RED}✕ {r}{END}")).collect();
        return if red.is_empty() { vec![format!("{PAD}{RED}✕{END}")] } else { red };
    }
    let mut lines: Vec<String> = rows.iter().take(RESULT_LINES).map(|r| format!("{PAD}{DIM}{r}{END}")).collect();
    if rows.len() > RESULT_LINES {
        lines.push(more(rows.len() - RESULT_LINES));
    }
    lines
}

/// One transcript entry in lines: the prompt (one line), Claude's words and thinking, each tool and each result
pub fn lines_of(entry: &Value) -> Vec<String> {
    let content = &entry["message"]["content"];
    let at = clock(entry);
    if let (Some("user"), Some(said)) = (entry["type"].as_str(), content.as_str()) {
        let rows: Vec<&str> = said.trim_end_matches('\n').split('\n').collect();
        return vec![format!("{at:<5} prompt  {}{DIM} ({} lines){END}", rows[0], rows.len())];
    }
    let mut out = Vec::new();
    for part in content.as_array().into_iter().flatten() {
        let (words, thought) = (text(&part["text"]), text(&part["thinking"]));
        match part["type"].as_str() {
            Some("text") if !words.trim().is_empty() => out.extend(block(&at, "claude", &words, CYAN)),
            Some("thinking") if !thought.trim().is_empty() => out.extend(block(&at, "think", &thought, DIM)),
            Some("tool_use") => out.extend(tool(&at, &text(&part["name"]), &part["input"])),
            Some("tool_result") => out.extend(result(&part["content"], &part["is_error"])),
            _ => {}
        }
    }
    out
}

/// The window's title, set by the terminal's own escape (OSC 0): "Session · build · pid 97811"
pub fn title(pid: &str, label: &str) -> String {
    let label = if label.is_empty() { String::new() } else { format!("{label} · ") };
    format!("\x1b]0;Session · {label}pid {pid}\x07")
}
