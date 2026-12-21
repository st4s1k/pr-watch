use prw_answers::whatsnew::{Note, NotePart};
use prw_types::version::Version;
use serde_json::Value;

type Part = (String, Vec<String>);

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

pub struct Notes<'a>(pub &'a str);

impl Notes<'_> {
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

    pub fn notes(&self) -> Vec<Note> {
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
            .map(
                |Open {
                     start,
                     lines,
                     parts,
                 }| Note {
                    version: start.version,
                    date: start.date,
                    sha: start.sha,
                    title: start.title,
                    lines,
                    parts: parts
                        .into_iter()
                        .map(|(title, lines)| NotePart { title, lines })
                        .collect(),
                },
            )
            .collect()
    }

    pub fn sections(&self) -> Vec<Value> {
        self.notes()
            .into_iter()
            .map(|note| serde_json::to_value(note).unwrap_or(Value::Null))
            .collect()
    }

    pub fn of_release(version: &str, date: &str, body: &str) -> Value {
        let day = if date.is_empty() { "0000-00-00" } else { date };
        let has_head = body
            .lines()
            .find(|line| !line.trim().is_empty())
            .is_some_and(|line| Start::of(line).is_some());
        let text = if has_head {
            body.to_string()
        } else {
            format!("## {version} · {day}\n{body}")
        };
        Notes(&text)
            .sections()
            .into_iter()
            .next()
            .unwrap_or(Value::Null)
    }
}
