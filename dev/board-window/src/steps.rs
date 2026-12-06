use prw_core::cli::log::SessionLog;
use prw_core::cli::logcall::LogCall;
use prw_core::cli::logentry::LogEntry;
use prw_core::cli::logwho::LogWho;
use regex::Regex;
use serde_json::Value;
use std::sync::LazyLock;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Tone {
    Plain,
    Minus,
    Plus,
}

#[derive(Clone, Debug, Default)]
pub struct Step {
    pub id: String,
    pub at: String,
    pub word: String,
    pub head: String,
    pub whole: String,
    pub lines: Vec<(Tone, String)>,
    pub error: bool,
}

fn text(v: &Value) -> String {
    match v {
        Value::Null => String::new(),
        Value::String(s) => s.clone(),
        Value::Bool(b) => (if *b { "True" } else { "False" }).to_string(),
        other => serde_json::to_string(other).unwrap_or_default(),
    }
}

fn clock(at_raw: &str) -> String {
    at_raw
        .parse::<jiff::Timestamp>()
        .ok()
        .map_or(String::new(), crate::progress::lines::Lines::hm)
}

static CD: LazyLock<&'static Regex> = LazyLock::new(|| lazy_regex::regex!(r"^cd +\S+ *&& *"));

fn rows(said: &str) -> Vec<&str> {
    said.trim_end_matches('\n').split('\n').collect()
}

fn of_words(at_raw: &str, word: &str, said: &str) -> Step {
    let all = rows(said);
    let lines = all[1..]
        .iter()
        .map(|r| (Tone::Plain, r.to_string()))
        .collect();
    Step {
        at: clock(at_raw),
        word: word.into(),
        head: all[0].into(),
        whole: all[0].into(),
        lines,
        ..Step::default()
    }
}

fn tool(at_raw: &str, call: &LogCall) -> Step {
    let mut step = Step {
        id: call.id.clone(),
        at: clock(at_raw),
        word: call.kind(),
        ..Step::default()
    };
    if let Some(command) = call.shell_command() {
        let first = command.trim().lines().next().unwrap_or("");
        step.head = call
            .shell_description()
            .map_or_else(|| CD.replace(first, "").into_owned(), str::to_string);
        step.whole = command.to_string();
        return step;
    }
    if call.is_file_tool() {
        step.head = call.file_path().map_or_else(String::new, text);
        if call.is_edit_diff() {
            for (tone, sign, said) in [
                (
                    Tone::Minus,
                    "- ",
                    call.old_text().map_or_else(String::new, text),
                ),
                (
                    Tone::Plus,
                    "+ ",
                    call.new_text().map_or_else(String::new, text),
                ),
            ] {
                step.lines
                    .extend(said.split('\n').map(|r| (tone, format!("{sign}{r}"))));
            }
        }
        if call.is_write() {
            let count = call
                .write_content()
                .map_or_else(String::new, text)
                .split('\n')
                .count();
            step.head = format!("{} ({count} lines)", step.head);
        }
        step.whole = step.head.clone();
        return step;
    }
    step.whole = if call.input.is_object() {
        call.input.to_string()
    } else {
        "{}".to_string()
    };
    step.head = call
        .summary_value()
        .map_or_else(|| step.whole.chars().take(200).collect(), text);
    step
}

pub fn add_entry(steps: &mut Vec<Step>, entry: &LogEntry) {
    let at_raw = &entry.at_raw;
    for thought in &entry.thoughts {
        if !thought.trim().is_empty() {
            steps.push(of_words(at_raw, "think", thought));
        }
    }
    if !entry.text.trim().is_empty() {
        match entry.who {
            LogWho::User => steps.push(of_words(at_raw, "prompt", &entry.text)),
            LogWho::Model => steps.push(of_words(at_raw, "reply", &entry.text)),
            LogWho::Result | LogWho::Other => {}
        }
    }
    for call in &entry.calls {
        steps.push(tool(at_raw, call));
    }
    for res in &entry.results {
        if let Some(step) = steps
            .iter_mut()
            .rev()
            .find(|s| !s.id.is_empty() && s.id == res.call_id)
        {
            if !res.text.trim().is_empty() {
                step.lines.extend(
                    rows(&res.text)
                        .into_iter()
                        .map(|r| (Tone::Plain, r.to_string())),
                );
            }
            step.error = res.error;
        }
    }
}

pub fn add(steps: &mut Vec<Step>, entry: &Value) {
    for parsed in SessionLog::parse_any(&entry.to_string()) {
        add_entry(steps, &parsed);
    }
}
