use serde_json::Value;

const PHRASES: [&str; 7] = [
    "PR Watch",
    "pr-watch",
    "ticket-workflow",
    "Claude Code",
    "Claude",
    "Antigravity",
    "Co-Authored-By",
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OutwardHit {
    pub at: usize,
    pub phrase: &'static str,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[error(
    "refused outgoing text mentioning `{phrase}`: rewrite without naming PR Watch, ticket-workflow, or AI tools"
)]
pub struct OutwardError {
    pub phrase: &'static str,
}

pub struct Outward;

impl Outward {
    pub fn find(text: &str) -> Option<&'static str> {
        Self::find_all(text)
            .into_iter()
            .next()
            .map(|hit| hit.phrase)
    }

    pub fn find_all(text: &str) -> Vec<OutwardHit> {
        let visible = Self::strip_markers(text);
        let chars: Vec<char> = visible.chars().collect();
        let mut ranges: Vec<(usize, usize, &'static str)> = Vec::new();
        for phrase in PHRASES {
            let want: Vec<char> = phrase.chars().collect();
            let mut at = 0;
            while at < chars.len() {
                if let Some(end) = Self::match_at(&chars, at, &want) {
                    let overlaps = ranges
                        .iter()
                        .any(|(start, stop, _)| at < *stop && end > *start);
                    if !overlaps {
                        ranges.push((at, end, phrase));
                    }
                    at = end;
                } else {
                    at += 1;
                }
            }
        }
        ranges.sort_by_key(|(start, _, _)| *start);
        ranges
            .into_iter()
            .map(|(at, _, phrase)| OutwardHit { at, phrase })
            .collect()
    }

    pub fn find_in_json(value: &Value) -> Option<&'static str> {
        match value {
            Value::String(text) => Self::find(text),
            Value::Array(items) => {
                if let Some(phrase) = Self::find_in_inline_runs(items) {
                    return Some(phrase);
                }
                items.iter().find_map(Self::find_in_json)
            }
            Value::Object(map) => map.values().find_map(Self::find_in_json),
            Value::Null | Value::Bool(_) | Value::Number(_) => None,
        }
    }

    pub fn check(text: &str) -> Result<(), OutwardError> {
        match Self::find(text) {
            Some(phrase) => Err(OutwardError { phrase }),
            None => Ok(()),
        }
    }

    pub fn check_json(value: &Value) -> Result<(), OutwardError> {
        match Self::find_in_json(value) {
            Some(phrase) => Err(OutwardError { phrase }),
            None => Ok(()),
        }
    }

    pub fn allows_repo(repo_name: &str) -> bool {
        repo_name.to_ascii_lowercase().contains("pr-watch")
    }

    fn find_in_inline_runs(items: &[Value]) -> Option<&'static str> {
        let mut run = String::new();
        for item in items {
            let is_text = item.get("type").and_then(Value::as_str) == Some("text");
            if let Some(piece) = is_text
                .then(|| item.get("text").and_then(Value::as_str))
                .flatten()
            {
                run.push_str(piece);
            } else if !run.is_empty() {
                if let Some(phrase) = Self::find(&run) {
                    return Some(phrase);
                }
                run.clear();
            }
        }
        if !run.is_empty() {
            return Self::find(&run);
        }
        None
    }

    fn strip_markers(text: &str) -> String {
        const OPEN: &str = "<!-- pr-watch:";
        const CLOSE: &str = "-->";
        let mut out = String::with_capacity(text.len());
        let mut rest = text;
        while let Some(start) = rest.find(OPEN) {
            out.push_str(&rest[..start]);
            let after_open = &rest[start + OPEN.len()..];
            let Some(end) = after_open.find(CLOSE) else {
                out.push_str(&rest[start..]);
                return out;
            };
            let span = &rest[start..start + OPEN.len() + end + CLOSE.len()];
            for ch in span.chars() {
                out.push(if ch == '\n' { '\n' } else { ' ' });
            }
            rest = &after_open[end + CLOSE.len()..];
        }
        out.push_str(rest);
        out
    }

    fn match_at(chars: &[char], start: usize, want: &[char]) -> Option<usize> {
        if start > 0 && chars[start - 1].is_alphanumeric() {
            return None;
        }
        let mut pos = start;
        for target in want {
            if *target == ' ' {
                let before = pos;
                while pos < chars.len() && chars[pos].is_whitespace() {
                    pos += 1;
                }
                if pos == before {
                    return None;
                }
            } else {
                let current = *chars.get(pos)?;
                if !current.eq_ignore_ascii_case(target) {
                    return None;
                }
                pos += 1;
            }
        }
        if pos < chars.len() && chars[pos].is_alphanumeric() {
            return None;
        }
        Some(pos)
    }
}

#[cfg(test)]
#[path = "tests/outward.rs"]
mod tests;
