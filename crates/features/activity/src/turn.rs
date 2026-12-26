use prw_core::cli::log::SessionLog;
use prw_core::cli::logcall::LogCall;
use prw_core::cli::logentry::LogEntry;
use prw_core::cli::logwho::LogWho;
use prw_core::cli::Cli;
use prw_core::redact::Redact;

const RESULT_LINES: usize = 6;

pub struct Turn {
    pub who: &'static str,
    pub at: String,
    pub text: String,
}

impl Turn {
    pub fn all_for(cli: Cli, log: &str) -> Vec<Self> {
        let agent = match cli {
            Cli::Claude => "Claude",
            Cli::Agy => "Antigravity",
        };
        let mut found: Vec<Self> = Vec::new();
        let mut prompted = false;
        for entry in SessionLog::parse(cli, log) {
            if entry.who == LogWho::Other || entry.meta || entry.sidechain {
                continue;
            }
            let parts = parts_of(&entry);
            if parts.is_empty() {
                continue;
            }
            let who = match entry.who {
                LogWho::Model | LogWho::Result => agent,
                LogWho::User => {
                    let who = if prompted { "You" } else { "pr-watch" };
                    prompted = true;
                    who
                }
                LogWho::Other => continue,
            };
            let text = parts.join("\n\n");
            match found.last_mut() {
                Some(last) if last.who == agent && who == agent => {
                    last.text.push_str("\n\n");
                    last.text.push_str(&text);
                }
                _ => found.push(Self {
                    who,
                    at: entry.at_raw,
                    text,
                }),
            }
        }
        found
    }
}

fn fenced(text: &str, info: &str) -> String {
    let mut fence = "```".to_string();
    while text.contains(&fence) {
        fence.push('`');
    }
    format!("{fence}{info}\n{text}\n{fence}")
}

fn folded(text: &str) -> String {
    if text.trim().is_empty() {
        return "_(no output)_".to_string();
    }
    let lines: Vec<&str> = text.trim_end_matches('\n').split('\n').collect();
    let more = lines.len().saturating_sub(RESULT_LINES);
    let shown = fenced(&lines[..lines.len() - more].join("\n"), "");
    match more {
        0 => shown,
        1 => format!("{shown}\n\n_… 1 more line_"),
        many => format!("{shown}\n\n_… {many} more lines_"),
    }
}

fn tool_line(call: &LogCall) -> String {
    let given = &call.input;
    let field = |key: &str| given[key].as_str().unwrap_or("");
    let name = if call.name.is_empty() {
        "a tool"
    } else {
        call.name.as_str()
    };
    if matches!(name, "Bash" | "run_command") {
        let said = ["description", "toolSummary"]
            .iter()
            .map(|key| field(key).trim())
            .find(|value| !value.is_empty())
            .map(|value| Redact(value).text())
            .unwrap_or_default();
        let note = if said.is_empty() {
            String::new()
        } else {
            format!(": {said}")
        };
        let command = ["command", "CommandLine"]
            .iter()
            .map(|key| field(key))
            .find(|value| !value.is_empty())
            .map(|value| Redact(value).text())
            .unwrap_or_default();
        return format!("**Command**{note}\n\n{}", fenced(&command, "sh"));
    }
    let what = [
        "file_path",
        "pattern",
        "path",
        "skill",
        "description",
        "Path",
        "AbsolutePath",
        "TargetFile",
        "File",
        "Query",
        "Pattern",
        "toolSummary",
    ]
    .iter()
    .map(|key| field(key))
    .find(|value| !value.is_empty())
    .map(|value| Redact(value).text())
    .unwrap_or_default();
    if what.is_empty() {
        format!("**{name}**")
    } else {
        format!("**{name}** `{what}`")
    }
}

fn parts_of(entry: &LogEntry) -> Vec<String> {
    let mut parts = Vec::new();
    let text = entry.text.trim();
    if !text.is_empty() {
        parts.push(Redact(text).text());
    }
    for call in &entry.calls {
        parts.push(tool_line(call));
    }
    for result in &entry.results {
        let head = if result.error {
            "**Result (error)**"
        } else {
            "**Result**"
        };
        let clean = Redact(&result.text).text();
        parts.push(format!("{head}\n\n{}", folded(&clean)));
    }
    parts
}

#[cfg(test)]
#[path = "tests/turn.rs"]
mod tests;
