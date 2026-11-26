use std::fs;
use std::ops::Range;

use prw_core::jira::adf;
use prw_core::wire::{refused, usage, Failure, Reply};
use serde_json::{json, Value};

use crate::mention::Mentions;
use crate::row::squeezed;
use crate::status::Status;
use crate::Word;

const EMPTY: &str = "Nothing.";

pub(crate) struct Line<'a> {
    pub key: &'a str,
    pub section: &'a str,
    pub old: &'a str,
    pub file: Option<&'a str>,
}

pub(crate) type Place = (usize, Option<usize>);

type Found = (Vec<Value>, Place, Range<usize>);

pub(crate) struct Section<'a> {
    pub name: &'a str,
}

impl Section<'_> {
    pub(crate) fn bounds(&self, nodes: &[Value]) -> Option<Range<usize>> {
        let heading = nodes.iter().position(|node| {
            node["type"] == "heading" && adf::plain(node).trim().eq_ignore_ascii_case(self.name)
        })?;
        let end = nodes[heading + 1..]
            .iter()
            .position(|node| node["type"] == "heading")
            .map_or(nodes.len(), |next| heading + 1 + next);
        Some(heading + 1..end)
    }

    pub(crate) fn places(
        &self,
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

    pub(crate) fn without(
        mut nodes: Vec<Value>,
        places: &[Place],
        section: Range<usize>,
    ) -> Vec<Value> {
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

impl Line<'_> {
    fn new_line(text: &str, jira: &prw_core::jira::Jira) -> Result<Value, Failure> {
        let mut doc = adf::to_adf(text);
        Mentions::of(jira).fill(&mut doc)?;
        match doc["content"].as_array().map(Vec::as_slice) {
            Some([one]) if one["type"] == "paragraph" => Ok(one.clone()),
            _ => Err(usage("the file holds one line: a single paragraph")),
        }
    }

    fn found(&self, doc: &Value) -> Result<Found, Failure> {
        let (section, old) = (self.section, self.old);
        let nodes = doc["content"].as_array().cloned().unwrap_or_default();
        let section_of = Section { name: section };
        let Some(bounds) = section_of.bounds(&nodes) else {
            return Err(refused(format!(
                "{} has no {section} heading in its status comment",
                self.key
            )));
        };
        let want = squeezed(old);
        let holds = |node: &Value| squeezed(&adf::plain(node)).contains(&want);
        match section_of.places(&nodes, bounds.clone(), holds).as_slice() {
            [] => Err(refused(format!("No line under {section} holds {old:?}"))),
            [place] => Ok((nodes, *place, bounds)),
            many => Err(refused(format!(
                "{} lines under {section} hold {old:?}. Give more of the line.",
                many.len()
            ))),
        }
    }

    fn with_line(&self, doc: &Value, line: Value) -> Result<Vec<Value>, Failure> {
        let (mut nodes, (at, item), _) = self.found(doc)?;
        match item {
            None => nodes[at] = line,
            Some(item) => nodes[at]["content"][item]["content"] = Value::Array(vec![line]),
        }
        Ok(nodes)
    }

    fn without_line(&self, doc: &Value) -> Result<Vec<Value>, Failure> {
        let (nodes, place, bounds) = self.found(doc)?;
        Ok(Section::without(nodes, &[place], bounds))
    }

    pub(crate) fn run(self, word: &Word) -> Reply {
        let remove = word.args().has("--remove");
        match (self.file, remove) {
            (Some(file), false) => {
                let text =
                    fs::read_to_string(file).map_err(|why| usage(format!("{file}: {why}")))?;
                let jira = word.open()?;
                let line = Self::new_line(&text, &jira)?;
                Status { word, jira: &jira }.edit(self.key, |doc| self.with_line(doc, line))
            }
            (None, true) => {
                let jira = word.open()?;
                Status { word, jira: &jira }.edit(self.key, |doc| self.without_line(doc))
            }
            _ => Err(usage(
                "line <KEY> <section> <old-line-match> <file>|--remove [--dry-run]",
            )),
        }
    }
}
