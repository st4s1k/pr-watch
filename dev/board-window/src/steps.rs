// A Claude session's transcript as steps (the item "The devboard shows a session's steps under its card"): one step for
// the prompt, for each of Claude's words and thoughts, and for each tool call, which takes its result when it comes. A step is
// one headline, then lines (a result, an edit's change, the rest of the words). No egui here: sessionview.rs draws them.
//
//   18:31 claude  I will fix the read.
//   18:31 run     tests/run.sh test_x          (the Bash call's description, else its command)
//                 ok                           (its result)
//   18:32 edit    /w/a.py
//                 - a = 1
//                 + a = 2
use regex::Regex;
use serde_json::Value;
use std::sync::LazyLock;

/// How a line reads: plain, taken out (-) or put in (+)
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Tone {
    Plain,
    Minus,
    Plus,
}

/// One step: its time ("18:31"), its word (claude, run, edit ...), its headline, the whole of what it did (the full command),
/// the lines under the headline, and whether its result was an error. `id` is the tool call's, which its result names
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

/// A value as a step shows it: a text as it is, nothing as "", true and false as "True" and "False", else its JSON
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
    entry["timestamp"]
        .as_str()
        .and_then(|t| t.parse::<jiff::Timestamp>().ok())
        .map_or(String::new(), crate::progress::lines::Lines::hm)
}

/// A tool's word: its own, else its name, small, its first 7 letters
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

static CD: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^cd +\S+ *&& *").expect("a regex"));

/// Lines of `said` without the empty end
fn rows(said: &str) -> Vec<&str> {
    said.trim_end_matches('\n').split('\n').collect()
}

/// A step of words: the first line is the headline, the rest go under it
fn of_words(entry: &Value, word: &str, said: &str) -> Step {
    let all = rows(said);
    let lines = all[1..]
        .iter()
        .map(|r| (Tone::Plain, r.to_string()))
        .collect();
    Step {
        at: clock(entry),
        word: word.into(),
        head: all[0].into(),
        whole: all[0].into(),
        lines,
        ..Step::default()
    }
}

/// A tool call's step: its headline and what it did in whole; an edit with its change
fn tool(entry: &Value, id: &str, name: &str, args: &Value) -> Step {
    let mut step = Step {
        id: id.into(),
        at: clock(entry),
        word: word(name),
        ..Step::default()
    };
    if name == "Bash" {
        let command = text(&args["command"]);
        let first = command.trim().lines().next().unwrap_or("");
        step.head = if given(&args["description"]) {
            text(&args["description"])
        } else {
            CD.replace(first, "").into_owned()
        };
        step.whole = command;
        return step;
    }
    if ["Read", "Write", "Edit", "MultiEdit", "NotebookEdit"].contains(&name) {
        let path = if args.get("file_path").is_some() {
            &args["file_path"]
        } else {
            &args["notebook_path"]
        };
        step.head = text(path);
        if name == "Edit" {
            for (tone, sign, said) in [
                (Tone::Minus, "- ", text(&args["old_string"])),
                (Tone::Plus, "+ ", text(&args["new_string"])),
            ] {
                step.lines
                    .extend(said.split('\n').map(|r| (tone, format!("{sign}{r}"))));
            }
        }
        if name == "Write" {
            step.head = format!(
                "{} ({} lines)",
                step.head,
                text(&args["content"]).split('\n').count()
            );
        }
        step.whole = step.head.clone();
        return step;
    }
    let what = ["pattern", "description", "url", "query"]
        .iter()
        .map(|k| &args[*k])
        .find(|v| given(v));
    step.whole = if args.is_object() {
        args.to_string()
    } else {
        "{}".to_string()
    };
    step.head = what.map_or_else(|| step.whole.chars().take(200).collect(), text);
    step
}

/// A result's text lines
fn result(content: &Value) -> Vec<String> {
    let said = match content {
        Value::String(s) => s.clone(),
        Value::Array(parts) => parts
            .iter()
            .filter(|c| c["type"] == "text")
            .map(|c| text(&c["text"]))
            .collect::<Vec<_>>()
            .join("\n"),
        _ => String::new(),
    };
    if said.trim().is_empty() {
        vec![]
    } else {
        rows(&said).iter().map(|r| r.to_string()).collect()
    }
}

/// One transcript entry into `steps`: the prompt, Claude's words and thinking and each tool call become steps; a result joins
/// the step of its call
pub fn add(steps: &mut Vec<Step>, entry: &Value) {
    let content = &entry["message"]["content"];
    let user = entry["type"].as_str() == Some("user");
    if let (true, Some(prompt)) = (user, content.as_str()) {
        steps.push(of_words(entry, "prompt", prompt));
        return;
    }
    for part in content.as_array().into_iter().flatten() {
        let (words, thought) = (text(&part["text"]), text(&part["thinking"]));
        match part["type"].as_str() {
            Some("text") if !words.trim().is_empty() => steps.push(of_words(
                entry,
                if user { "prompt" } else { "claude" },
                &words,
            )),
            Some("thinking") if !thought.trim().is_empty() => {
                steps.push(of_words(entry, "think", &thought))
            }
            Some("tool_use") => steps.push(tool(
                entry,
                &text(&part["id"]),
                &text(&part["name"]),
                &part["input"],
            )),
            Some("tool_result") => {
                let id = text(&part["tool_use_id"]);
                if let Some(step) = steps
                    .iter_mut()
                    .rev()
                    .find(|s| !s.id.is_empty() && s.id == id)
                {
                    step.lines.extend(
                        result(&part["content"])
                            .into_iter()
                            .map(|r| (Tone::Plain, r)),
                    );
                    step.error = given(&part["is_error"]);
                }
            }
            _ => {}
        }
    }
}
