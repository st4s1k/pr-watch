use std::ops::Range;

use prw_core::jira::adf;
use serde_json::{json, Value};

use crate::pulltable::squeezed;

pub const EMPTY: &str = "Nothing.";

const ORDER: [&str; 6] = [
    "Summary",
    "Pull requests",
    "Differs from the ticket",
    "Not changed",
    "Waiting on",
    "For QA",
];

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

    pub fn heading(&self) -> Value {
        json!({"type": "heading", "attrs": {"level": 4}, "content": [{"type": "text", "text": self.name}]})
    }

    pub fn open(&self, nodes: &mut Vec<Value>) -> Range<usize> {
        if let Some(bounds) = self.bounds(nodes) {
            return bounds;
        }
        let at = ORDER
            .iter()
            .skip_while(|name| !name.eq_ignore_ascii_case(self.name))
            .skip(1)
            .filter_map(|name| Section { name }.bounds(nodes))
            .map(|bounds| bounds.start - 1)
            .min()
            .unwrap_or(nodes.len());
        nodes.insert(at, self.heading());
        at + 1..at + 1
    }

    pub(crate) fn replace(&self, nodes: &mut Vec<Value>, content: Vec<Value>) {
        let bounds = self.open(nodes);
        nodes.splice(bounds, content);
    }

    pub(crate) fn add(&self, nodes: &mut Vec<Value>, content: &[Value]) {
        let there: Vec<String> = self
            .bounds(nodes)
            .map(|bounds| Self::units(&nodes[bounds]))
            .unwrap_or_default()
            .iter()
            .map(|unit| squeezed(&adf::plain(unit)))
            .collect();
        let fresh: Vec<Value> = Self::units(content)
            .into_iter()
            .filter(|unit| !Self::is_nothing(unit))
            .filter(|unit| !there.contains(&squeezed(&adf::plain(unit))))
            .collect();
        if fresh.is_empty() {
            return;
        }
        let mut bounds = self.open(nodes);
        let nothing = Self::places(nodes, bounds.clone(), Self::is_nothing);
        for unit in fresh {
            Self::append(nodes, &mut bounds, unit);
        }
        *nodes = Self::without(std::mem::take(nodes), &nothing, bounds);
    }

    fn units(content: &[Value]) -> Vec<Value> {
        content
            .iter()
            .flat_map(|node| {
                if Self::is_list(node) {
                    node["content"].as_array().cloned().unwrap_or_default()
                } else {
                    vec![node.clone()]
                }
            })
            .collect()
    }

    fn is_list(node: &Value) -> bool {
        node["type"] == "bulletList" || node["type"] == "orderedList"
    }

    fn is_nothing(node: &Value) -> bool {
        adf::plain(node)
            .trim()
            .trim_end_matches('.')
            .eq_ignore_ascii_case("nothing")
    }

    pub fn append(nodes: &mut Vec<Value>, bounds: &mut Range<usize>, unit: Value) {
        let item = match unit["type"].as_str() {
            Some("listItem") => Some(unit.clone()),
            Some("paragraph") => Some(json!({"type": "listItem", "content": [unit]})),
            _ => None,
        };
        let list = nodes[bounds.clone()]
            .iter()
            .rposition(Self::is_list)
            .map(|at| bounds.start + at);
        if let (Some(at), Some(item)) = (list, &item) {
            if let Some(items) = nodes[at]["content"].as_array_mut() {
                items.push(item.clone());
            }
            return;
        }
        let node = if unit["type"] == "listItem" {
            json!({"type": "bulletList", "content": [unit]})
        } else {
            unit
        };
        nodes.insert(bounds.end, node);
        bounds.end += 1;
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
            } else if Self::is_list(node) {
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

#[cfg(test)]
#[path = "tests/section.rs"]
mod tests;
