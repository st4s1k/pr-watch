use std::ops::Range;

use prw_core::jira::adf;
use serde_json::{json, Value};

pub const EMPTY: &str = "Nothing.";

pub type Place = (usize, Option<usize>);

pub struct Section<'a> {
    pub name: &'a str,
}

impl Section<'_> {
    pub fn bounds(&self, nodes: &[Value]) -> Option<Range<usize>> {
        let heading = nodes.iter().position(|node| {
            node["type"] == "heading" && adf::plain(node).trim().eq_ignore_ascii_case(self.name)
        })?;
        let end = nodes[heading + 1..]
            .iter()
            .position(|node| node["type"] == "heading")
            .map_or(nodes.len(), |next| heading + 1 + next);
        Some(heading + 1..end)
    }

    pub fn places(
        nodes: &[Value],
        section: Range<usize>,
        keep: impl Fn(&Value) -> bool,
    ) -> Vec<Place> {
        let mut found = Vec::new();
        for (at, node) in nodes
            .iter()
            .enumerate()
            .take(section.end)
            .skip(section.start)
        {
            if node["type"] == "paragraph" {
                if keep(node) {
                    found.push((at, None));
                }
            } else if node["type"] == "bulletList" || node["type"] == "orderedList" {
                let items = node["content"].as_array().into_iter().flatten();
                found.extend(
                    items
                        .enumerate()
                        .filter(|(_, item)| keep(item))
                        .map(|(item, _)| (at, Some(item))),
                );
            }
        }
        found
    }

    pub fn without(mut nodes: Vec<Value>, places: &[Place], section: Range<usize>) -> Vec<Value> {
        let (from, mut left) = (section.start, section.end);
        for &(at, item) in places.iter().rev() {
            match item {
                None => {
                    nodes.remove(at);
                    left -= 1;
                }
                Some(item) => {
                    let items = nodes[at]["content"].as_array_mut();
                    let emptied = items.is_some_and(|items| {
                        items.remove(item);
                        items.is_empty()
                    });
                    if emptied {
                        nodes.remove(at);
                        left -= 1;
                    }
                }
            }
        }
        if left == from {
            let text = json!([{"type": "text", "text": EMPTY}]);
            nodes.insert(from, json!({"type": "paragraph", "content": text}));
        }
        nodes
    }
}
