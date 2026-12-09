use serde_json::Value;
use std::collections::HashSet;
use std::fmt::Write as _;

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
