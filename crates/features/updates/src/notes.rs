//! The text of CHANGELOG.md as sections: a release (`## v1.2.0 · 2026-10-30`), the changes not released yet
//! (`## Unreleased`) and one change (`## 2026-10-30 · abc1234 · title`), each with its lines and its `###` parts.
use prw_core::version::Version;
use serde_json::{json, Value};

/// A `###` part of a section: its title and lines.
type Part = (String, Vec<String>);

/// A section being read: its heading, its lines before the first part, its parts.
struct Open {
    start: Start,
    lines: Vec<String>,
    parts: Vec<Part>,
}

struct Start {
    version: Option<String>,
    date: Option<String>,
    sha: Option<String>,
    title: String,
}

impl Start {
    fn is_day(text: &str) -> bool {
        text.len() == 10
            && text.bytes().enumerate().all(|(at, b)| {
                if matches!(at, 4 | 7) {
                    b == b'-'
                } else {
                    b.is_ascii_digit()
                }
            })
    }

    /// The heading a `## ` line holds, or None for a line that is no section's start.
    fn of(line: &str) -> Option<Start> {
        let rest = line.strip_prefix("## ")?.trim();
        if rest == "Unreleased" {
            return Some(Start {
                version: None,
                date: None,
                sha: None,
                title: "Unreleased".into(),
            });
        }
        let (first, after) = rest.split_once(" · ")?;
        if Version::is_release(first.trim()) && Start::is_day(after.trim()) {
            let tag = first.trim().to_string();
            return Some(Start {
                title: tag.clone(),
                version: Some(tag),
                date: Some(after.trim().into()),
                sha: None,
            });
        }
        if !Start::is_day(first.trim()) {
            return None;
        }
        let (middle, title) = after.split_once(" · ").unwrap_or(("", after));
        let sha = middle.trim().trim_matches('`');
        let hex = (7..=40).contains(&sha.len()) && sha.bytes().all(|b| b.is_ascii_hexdigit());
        let (sha, title) = if hex {
            (Some(sha.to_string()), title)
        } else {
            (None, after)
        };
        Some(Start {
            version: None,
            date: Some(first.trim().into()),
            sha,
            title: title.trim().into(),
        })
    }
}

/// The text of a CHANGELOG.md.
pub struct Notes<'a>(pub &'a str);

impl Notes<'_> {
    /// Add `line` to the last of `into`: a wrapped line of a bullet joins it, anything else is a line of its own.
    fn push(into: &mut Vec<String>, line: &str) {
        let wrapped = line.starts_with(char::is_whitespace)
            && !line.trim_start().starts_with("- ")
            && !line.trim_start().starts_with("* ");
        match into.last_mut() {
            Some(last) if wrapped => {
                last.push(' ');
                last.push_str(line.trim());
            }
            _ => into.push(line.trim_end().into()),
        }
    }

    /// The sections of a CHANGELOG.md, newest first as written: `{version, date, sha, title, lines, parts}`.
    pub fn sections(&self) -> Vec<Value> {
        let mut found: Vec<Open> = Vec::new();
        let mut open = false;
        for line in self.0.lines() {
            if let Some(start) = Start::of(line) {
                found.push(Open {
                    start,
                    lines: Vec::new(),
                    parts: Vec::new(),
                });
                open = true;
            } else if line.starts_with("## ") {
                open = false;
            } else if let (true, Some(part)) = (open, line.strip_prefix("### ")) {
                if let Some(last) = found.last_mut() {
                    last.parts.push((part.trim().into(), Vec::new()));
                }
            } else if let (true, false, Some(last)) =
                (open, line.trim().is_empty(), found.last_mut())
            {
                match last.parts.last_mut() {
                    Some(part) => Notes::push(&mut part.1, line),
                    None => Notes::push(&mut last.lines, line),
                }
            }
        }
        found
            .into_iter()
            .map(|Open { start, lines, parts }| {
                let parts: Vec<Value> = parts
                    .into_iter()
                    .map(|(title, lines)| json!({"title": title, "lines": lines}))
                    .collect();
                json!({"version": start.version, "date": start.date, "sha": start.sha, "title": start.title,
                    "lines": lines, "parts": parts})
            })
            .collect()
    }

    /// The release notes GitHub keeps as the body of a release, as one section.
    pub fn of_release(version: &str, date: &str, body: &str) -> Value {
        let day = if date.is_empty() { "0000-00-00" } else { date };
        Notes(&format!("## {version} · {day}\n{body}"))
            .sections()
            .into_iter()
            .next()
            .unwrap_or(Value::Null)
    }
}
