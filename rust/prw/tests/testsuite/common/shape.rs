//! The fields a page reads of one address, from `shapes/<name>.json`: dotted paths, `[]` for every element of a list.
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

fn has(value: &Value, path: &str) -> bool {
    match path.split_once('.') {
        Some((head, rest)) if head.ends_with("[]") => value[&head[..head.len() - 2]]
            .as_array()
            .is_some_and(|list| list.iter().all(|one| has(one, rest))),
        Some((head, rest)) => value.get(head).is_some_and(|inner| has(inner, rest)),
        None if path.ends_with("[]") => value[&path[..path.len() - 2]].is_array(),
        None => value.get(path).is_some(),
    }
}

/// Every field the page reads of `name` is in `value`.
pub fn reads(value: &Value, name: &str) {
    for path in shape(name) {
        assert!(
            has(value, &path),
            "{name}: the page reads {path}, which is not there:\n{value:#}"
        );
    }
}
