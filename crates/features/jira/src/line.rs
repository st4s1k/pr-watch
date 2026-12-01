use std::fs;
use std::ops::Range;

use prw_core::jira::adf;
use prw_core::store::{self, Connection};
use prw_core::wire::{refused, usage, Failure, Reply};
use serde_json::{json, Value};

use crate::mention::Mentions;
use crate::row::squeezed;
use crate::status::Status;
use crate::{JiraTracker, Tracker, Word};

const EMPTY: &str = "Nothing.";

pub(crate) struct Line<'a> {
    tracker: &'a dyn Tracker,
    conn: &'a Connection,
    key: &'a str,
    section: &'a str,
    old: &'a str,
    dry_run: bool,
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

impl<'a> Line<'a> {
    pub(crate) fn run(
        word: &Word,
        key: &str,
        section: &str,
        old: &str,
        file: Option<&str>,
    ) -> Reply {
        let remove = word.args().has("--remove");
        let text = match (file, remove) {
            (Some(file), false) => {
                Some(fs::read_to_string(file).map_err(|why| usage(format!("{file}: {why}")))?)
            }
            (None, true) => None,
            _ => {
                return Err(usage(
                    "line <KEY> <section> <old-line-match> <file>|--remove [--dry-run]",
                ))
            }
        };
        let jira = word.open()?;
        let conn = store::open(&word.state_dir().db()).map_err(usage)?;
        let line = Line {
            tracker: &JiraTracker::of(&jira),
            conn: &conn,
            key,
            section,
            old,
            dry_run: word.args().has("--dry-run"),
        };
        match text {
            Some(text) => line.replace(&text),
            None => line.remove(),
        }
    }

    fn status(&self) -> Status<'a> {
        Status {
            tracker: self.tracker,
            conn: self.conn,
            dry_run: self.dry_run,
        }
    }

    fn replace(&self, text: &str) -> Reply {
        let line = self.new_line(text)?;
        self.status()
            .edit(self.key, |doc| self.with_line(doc, line))
    }

    fn remove(&self) -> Reply {
        self.status().edit(self.key, |doc| self.without_line(doc))
    }

    fn new_line(&self, text: &str) -> Result<Value, Failure> {
        let mut doc = adf::to_adf(text);
        Mentions::of(self.tracker).fill(&mut doc)?;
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
}

#[cfg(test)]
#[path = "tests/line.rs"]
mod tests;
