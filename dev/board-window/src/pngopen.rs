// The dev guard's open rule: a quiz that names a picture is held once unless `open <png>` ran in the same turn (since
// the maintainer's last real message) and every .png path in the turn's words is absolute. The dev chat quizzed on
// mockups it never opened, or gave a path the maintainer cannot click: 2026-10-27, 10-31, 11-07 02:16, 11-08 02:13
// (talking-to-the-maintainer.md, "Pictures come with full paths"). The held line comes through held.rs.
use regex::Regex;
use serde_json::Value;

const WORDS: &[&str] = &["picture", "mockup", "screenshot"];

/// Held lines for a quiz whose text is `quiz`: what the turn in `transcript` (the session's JSONL) did not do
pub fn missing(quiz: &str, transcript: &str) -> Vec<String> {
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
        WORDS.iter().any(|w| low.contains(w))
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
