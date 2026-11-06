//! The fields a page reads of one address, from `shapes/<name>.json`: dotted paths, `[]` for every element of a list.
//! A segment ending in `?` may be null: what follows is checked only when it is there. A path ending in `=a|b|c`
//! also needs its value to be one of those words.
#![allow(dead_code)]
use std::path::Path;

use serde_json::Value;

fn shape(name: &str) -> Vec<String> {
    let file = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/testsuite/shapes")
        .join(format!("{name}.json"));
    serde_json::from_str(&std::fs::read_to_string(file).expect("a shape file"))
        .expect("a list of paths")
}

fn has(value: &Value, path: &str, words: Option<&str>) -> bool {
    match path.split_once('.') {
        Some((head, rest)) if head.ends_with("[]") => value[&head[..head.len() - 2]]
            .as_array()
            .is_some_and(|list| list.iter().all(|one| has(one, rest, words))),
        Some((head, rest)) if head.ends_with('?') => value
            .get(&head[..head.len() - 1])
            .is_some_and(|inner| inner.is_null() || has(inner, rest, words)),
        Some((head, rest)) => value.get(head).is_some_and(|inner| has(inner, rest, words)),
        None if path.ends_with("[]") => value[&path[..path.len() - 2]].is_array(),
        None => value.get(path).is_some_and(|found| {
            words.is_none_or(|words| {
                found
                    .as_str()
                    .is_some_and(|text| words.split('|').any(|word| word == text))
            })
        }),
    }
}

/// Every field the page reads of `name` is in `value`.
pub fn reads(value: &Value, name: &str) {
    for entry in shape(name) {
        let (path, words) = entry
            .split_once('=')
            .map_or((entry.as_str(), None), |(path, words)| (path, Some(words)));
        assert!(
            has(value, path, words),
            "{name}: the page reads {entry}, which is not there (or not one of its words):\n{value:#}"
        );
    }
}
