use serde_json::Value;
use std::collections::HashSet;
use std::fmt::Write as _;

const TITLES: [&str; 4] = ["title", "summary", "message", "authorName"];
const TITLE_TAIL: &str =
    " so that every order, refund and reminder of the day reaches the right team before the next nightly run starts";
const NAMES: [&str; 11] = [
    "repo", "repos", "branch", "login", "logins", "members", "author", "signedIn", "team", "email",
    "site",
];
const SAID: [&str; 3] = ["text", "label", "new"];
const FIXED_WORDS: [&str; 2] = ["picture", "panel"];
const NAME_TAIL: &str = "-with-a-very-long-name-that-goes-on";

pub struct Long;

impl Long {
    pub fn world(world: &str, sizes: &[(&str, usize)]) -> &'static str {
        let mut value: Value = serde_json::from_str(world).expect("a valid world");
        for (pointer, size) in sizes {
            let rows = value
                .pointer_mut(pointer)
                .and_then(Value::as_array_mut)
                .unwrap_or_else(|| panic!("the world has no list at {pointer}"));
            Self::resize(rows, *size);
        }
        Box::leak(value.to_string().into_boxed_str())
    }

    pub fn unique(world: &str, pointer: &str, field: &str) -> &'static str {
        let mut value: Value = serde_json::from_str(world).expect("a valid world");
        let rows = value
            .pointer_mut(pointer)
            .and_then(Value::as_array_mut)
            .unwrap_or_else(|| panic!("the world has no list at {pointer}"));
        let mut seen = HashSet::new();
        for (at, row) in rows.iter_mut().enumerate() {
            if let Some(Value::String(text)) = row.get_mut(field) {
                if !seen.insert(text.clone()) {
                    let _ = write!(text, "-{at}");
                }
            }
        }
        Box::leak(value.to_string().into_boxed_str())
    }

    pub fn numbered(world: &str, pointer: &str) -> &'static str {
        let mut value: Value = serde_json::from_str(world).expect("a valid world");
        let rows = value
            .pointer_mut(pointer)
            .and_then(Value::as_array_mut)
            .unwrap_or_else(|| panic!("the world has no list at {pointer}"));
        for (at, row) in rows.iter_mut().enumerate() {
            Self::number(row, "", at);
        }
        Box::leak(value.to_string().into_boxed_str())
    }

    fn number(value: &mut Value, key: &str, at: usize) {
        match value {
            Value::String(text) if SAID.contains(&key) => {
                let lines = text.split('\n').map(|line| match line {
                    "" => String::new(),
                    line => format!("{at}: {line}"),
                });
                *text = lines.collect::<Vec<_>>().join("\n");
            }
            Value::Array(items) => items
                .iter_mut()
                .for_each(|item| Self::number(item, key, at)),
            Value::Object(map) => map
                .iter_mut()
                .for_each(|(key, inner)| Self::number(inner, key, at)),
            _ => {}
        }
    }

    pub fn worded(world: &str) -> &'static str {
        let mut value: Value = serde_json::from_str(world).expect("a valid world");
        Self::lengthen(&mut value, "");
        Box::leak(value.to_string().into_boxed_str())
    }

    pub fn title(text: &str) -> String {
        format!("{text}{TITLE_TAIL}")
    }

    fn lengthen(value: &mut Value, key: &str) {
        match value {
            Value::String(text) if text.is_empty() => {}
            Value::String(text) if TITLES.contains(&key) => *text = Self::title(text),
            Value::String(text) if NAMES.contains(&key) => text.push_str(NAME_TAIL),
            Value::Array(items) => items.iter_mut().for_each(|item| Self::lengthen(item, key)),
            Value::Object(map) => map
                .iter_mut()
                .filter(|(key, _)| !FIXED_WORDS.contains(&key.as_str()))
                .for_each(|(key, inner)| Self::lengthen(inner, key)),
            _ => {}
        }
    }

    fn resize(rows: &mut Vec<Value>, size: usize) {
        let first = rows.len();
        if size <= first {
            rows.truncate(size);
            return;
        }
        assert!(first > 0, "a list with no row to copy");
        for at in first..size {
            let mut row = rows[at % first].clone();
            Self::renumber(&mut row, at);
            rows.push(row);
        }
    }

    fn renumber(value: &mut Value, at: usize) {
        match value {
            Value::Object(map) => {
                for (key, inner) in map.iter_mut() {
                    let named = matches!(key.as_str(), "id" | "key" | "n" | "number");
                    match inner {
                        Value::String(text) if named => {
                            let _ = write!(text, "-{at}");
                        }
                        Value::Number(number) if named => {
                            if let Some(old) = number.as_u64() {
                                *number = (old + at as u64 * 1000).into();
                            }
                        }
                        other => Self::renumber(other, at),
                    }
                }
            }
            Value::Array(items) => items.iter_mut().for_each(|item| Self::renumber(item, at)),
            _ => {}
        }
    }
}
