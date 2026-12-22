use prw_core::jira::adf;
use prw_core::log::{self, OrLog};
use prw_core::ticketboard::TicketBoard;
use prw_store::keep::{clear_note, put_note, Keep};
use prw_store::store::{AsRx, Db, Tx};
use prw_types::failure::{refused, Failure};
use prw_types::TicketKey;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use crate::mention::Mentions;
use crate::qa::{Qa, HEADING};
use crate::refusedgiven::RefusedGiven;
use crate::section::Section;

pub const STORY_LINES: &str = "story-lines";

const SUMMARY: &str = "Summary";
const QA_WRITTEN: &str = "written";
const QA_NONE: &str = "none";
const SECTIONS: [&str; 4] = [SUMMARY, "Differs from the ticket", "Not changed", HEADING];

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
struct Said {
    heading: String,
    nodes: Vec<Value>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Words(Vec<Said>);

pub(crate) struct Taken {
    pub now: Words,
    pub replaced: Words,
}

impl Words {
    pub(crate) fn parse(text: &str, heading: Option<&str>) -> Result<Words, Failure> {
        let doc = adf::to_adf(text);
        let nodes = doc["content"].as_array().cloned().unwrap_or_default();
        if adf::plain(&doc).trim().is_empty() {
            return Err(refused("the words file is empty: write it, or say `none`"));
        }
        if let Some(heading) = heading {
            return Ok(Words(vec![Said {
                heading: heading.into(),
                nodes,
            }]));
        }
        let mut found: Vec<Said> = Vec::new();
        for node in nodes {
            if node["type"] == "heading" {
                found.push(Said {
                    heading: Self::known(adf::plain(&node).trim())?,
                    nodes: Vec::new(),
                });
            } else if let Some(said) = found.last_mut() {
                said.nodes.push(node);
            } else {
                return Err(Self::unknown("text before the first heading"));
            }
        }
        match found.iter().find(|said| said.nodes.is_empty()) {
            Some(said) => Err(refused(format!("\"{}\" has no words", said.heading))),
            None => Ok(Words(found)),
        }
    }

    fn known(heading: &str) -> Result<String, Failure> {
        SECTIONS
            .iter()
            .find(|one| one.eq_ignore_ascii_case(heading))
            .map(|one| (*one).to_string())
            .ok_or_else(|| Self::unknown(&format!("\"{heading}\"")))
    }

    fn unknown(what: &str) -> Failure {
        refused(format!(
            "the words file holds {what}: put the words under `#### {}`, or say `none`",
            SECTIONS.join("`, `#### ")
        ))
    }

    fn key(story: &TicketKey) -> String {
        format!("{story} words")
    }

    fn qa_key(story: &TicketKey) -> String {
        format!("{story} qa")
    }

    fn mark_qa(conn: &Db, story: &TicketKey, kind: &str) -> Result<(), Failure> {
        Keep::on(conn).note_put(STORY_LINES, &Self::qa_key(story), kind)
    }

    pub fn mark_qa_written(conn: &Db, story: &TicketKey) -> Result<(), Failure> {
        Self::mark_qa(conn, story, QA_WRITTEN)
    }

    pub fn mark_qa_none(conn: &Db, story: &TicketKey) -> Result<(), Failure> {
        Self::mark_qa(conn, story, QA_NONE)
    }

    pub fn qa_settled(conn: &Db, story: &TicketKey) -> bool {
        Keep::on(conn)
            .note_get(STORY_LINES, &Self::qa_key(story))
            .ok()
            .flatten()
            .is_some_and(|one| one == QA_WRITTEN || one == QA_NONE)
    }

    fn clear_qa_if(conn: &Db, story: &TicketKey, kind: Option<&str>) {
        let key = Self::qa_key(story);
        conn.write(|tx| {
            let current = Keep::on(tx).note_get(STORY_LINES, &key)?;
            if current
                .as_deref()
                .is_some_and(|one| kind.is_none_or(|want| one == want))
            {
                clear_note(tx, STORY_LINES, &key)?;
            }
            Ok::<_, Failure>(())
        })
        .or_log("story qa note");
    }

    pub fn clear_qa_written(conn: &Db, story: &TicketKey) {
        Self::clear_qa_if(conn, story, Some(QA_WRITTEN));
    }

    pub fn clear_qa_none(conn: &Db, story: &TicketKey) {
        Self::clear_qa_if(conn, story, Some(QA_NONE));
    }

    pub fn clear_qa(conn: &Db, story: &TicketKey) {
        Self::clear_qa_if(conn, story, None);
    }

    fn kept_in(rx: &impl AsRx, key: &str) -> Result<Words, Failure> {
        let text = Keep::on(rx).note_get(STORY_LINES, key)?;
        Ok(text
            .and_then(|text| serde_json::from_str(&text).ok())
            .unwrap_or_default())
    }

    pub fn read(conn: &Db, story: &TicketKey) -> Result<Words, Failure> {
        Self::kept_in(conn, &Self::key(story))
    }

    pub fn kept(conn: &Db, story: &TicketKey) -> Words {
        Self::read(conn, story).unwrap_or_else(|why| {
            log::action(&format!("{story}: its kept words cannot be read: {why}"));
            Words::default()
        })
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    pub fn for_qa(&self) -> bool {
        self.0.iter().any(|said| said.heading == HEADING)
    }

    pub(crate) fn headings(&self) -> String {
        SECTIONS
            .into_iter()
            .filter(|heading| self.0.iter().any(|said| said.heading == *heading))
            .collect::<Vec<_>>()
            .join(", ")
    }

    pub(crate) fn keep(&self, conn: &Db, story: &TicketKey) -> Result<Taken, Failure> {
        let key = Self::key(story);
        conn.write(|tx| {
            let before = Self::kept_in(tx, &key)?;
            let refused = RefusedGiven::read(tx, story)?.is_some_and(|one| one.words == before);
            let (mut now, replaced) = if refused {
                (Words::default(), before)
            } else {
                (before, Words::default())
            };
            now.0.extend(self.0.iter().cloned());
            Self::put_in(tx, &key, &now.0)?;
            RefusedGiven::forget_in(tx, story)?;
            Ok(Taken { now, replaced })
        })
    }

    pub(crate) fn forget(&self, conn: &Db, story: &TicketKey) -> Result<(), Failure> {
        let key = Self::key(story);
        conn.write(|tx| {
            let kept = Self::kept_in(tx, &key)?.0;
            match kept.strip_prefix(self.0.as_slice()) {
                None => Ok(()),
                Some([]) => clear_note(tx, STORY_LINES, &key),
                Some(rest) => Self::put_in(tx, &key, rest),
            }
        })
    }

    fn put_in(tx: &Tx<'_>, key: &str, all: &[Said]) -> Result<(), Failure> {
        put_note(tx, STORY_LINES, key, &json!(all).to_string())
    }

    pub(crate) fn filled(&self, board: &dyn TicketBoard) -> Result<Words, Failure> {
        let fill = |said: &Said| {
            let mut doc = json!({"content": said.nodes});
            Mentions::of(board).fill(&mut doc)?;
            Ok(Said {
                heading: said.heading.clone(),
                nodes: doc["content"].as_array().cloned().unwrap_or_default(),
            })
        };
        self.0
            .iter()
            .map(fill)
            .collect::<Result<_, Failure>>()
            .map(Words)
    }

    pub(crate) fn apply(&self, nodes: &[Value]) -> Vec<Value> {
        let mut nodes = nodes.to_vec();
        for said in &self.0 {
            let section = Section {
                name: &said.heading,
            };
            if said.heading == HEADING {
                nodes = Qa::with_note(&json!({"content": nodes}), said.nodes.clone());
            } else if said.heading == SUMMARY {
                section.replace(&mut nodes, said.nodes.clone());
            } else {
                section.add(&mut nodes, &said.nodes);
            }
        }
        nodes
    }
}

#[cfg(test)]
#[path = "tests/words.rs"]
mod tests;
