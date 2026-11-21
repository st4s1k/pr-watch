//! Where a ticket's work stands, as Jira moves and the story's notes see it: whose stories are not yours (`foreign`),
//! when a ticket's PRs are finished, and `Story`: one story and its subtasks, "the story's last merge" (also the gate of
//! `qa_waits` and the words of the merged message). Which move each step owes is moves.rs's.
use std::collections::{HashMap, HashSet};

use prw_core::claimed::story_in;
use prw_core::keep;
use prw_core::store::Connection;
use prw_pr::engine::PR;
use prw_pr::picture::Picture;
use serde_json::Value;

use crate::prs::Pr;
use crate::read;
use crate::read::Read;

/// The keys of the stories that are not yours: a story some ticket of yours is a subtask of, that is not itself yours
/// (someone else's, nobody's, or not read). PR Watch writes nothing to them or to their subtasks.
pub fn foreign(read: &Value) -> HashSet<String> {
    let all = read::all(read);
    let yours: HashSet<&str> = all
        .iter()
        .filter(|row| row["mine"] == true)
        .filter_map(|row| row["key"].as_str())
        .collect();
    all.iter()
        .filter(|row| row["mine"] == true)
        .filter_map(|row| story_in(row))
        .filter(|story| !yours.contains(story))
        .map(String::from)
        .collect()
}

/// A ticket's PRs are finished: all merged or closed, one at least merged.
pub(crate) fn finished(prs: &[Pr]) -> bool {
    prs.iter().all(|one| one.merged || one.closed) && prs.iter().any(|one| one.merged)
}

/// One story and its subtasks, by the kept read and the PRs. The story's last merge is when no subtask is open.
pub(crate) struct Story<'a> {
    key: &'a str,
    subtasks: Vec<&'a Value>,
    prs: &'a HashMap<String, Vec<Pr>>,
}

impl<'a> Story<'a> {
    pub(crate) fn of(rows: &[&'a Value], key: &'a str, prs: &'a HashMap<String, Vec<Pr>>) -> Self {
        let mut subtasks: Vec<&Value> = rows
            .iter()
            .copied()
            .filter(|row| story_in(row) == Some(key))
            .collect();
        subtasks.sort_by_key(|row| row["key"].as_str().unwrap_or_default());
        Self { key, subtasks, prs }
    }

    /// The story of the ticket `key`: its parent when it is a subtask, else itself. The one way to count the open
    /// subtasks: the merge word, the story point and the QA guard all use it.
    pub(crate) fn around(
        rows: &[&'a Value],
        key: &'a str,
        prs: &'a HashMap<String, Vec<Pr>>,
    ) -> Self {
        let story = rows
            .iter()
            .find(|row| row["key"] == key)
            .and_then(|row| story_in(row))
            .unwrap_or(key);
        Self::of(rows, story, prs)
    }

    pub(crate) fn key(&self) -> &'a str {
        self.key
    }

    /// The story has subtasks at all: a lone ticket has none, and its one merge is the last.
    pub(crate) fn has_subtasks(&self) -> bool {
        !self.subtasks.is_empty()
    }

    fn finished(&self, row: &Value) -> bool {
        row["key"]
            .as_str()
            .and_then(|key| self.prs.get(key))
            .is_some_and(|ours| finished(ours))
    }

    /// The first subtask of yours that is neither merged nor done: a subtask of someone else (a DevOps one made from
    /// a ticket-needed ask) has no PR of yours and never holds the story.
    pub(crate) fn open(&self) -> Option<&'a str> {
        self.unmerged(true).next()
    }

    /// The subtasks that are neither merged nor done, yours only or all of them (a line naming one stays).
    pub(crate) fn unmerged(&self, mine_only: bool) -> impl Iterator<Item = &'a str> + '_ {
        self.subtasks
            .iter()
            .filter(move |row| (!mine_only || row["mine"] == true) && !self.finished(row))
            .filter(|row| !read::done(row))
            .filter_map(|row| row["key"].as_str())
    }

    /// Every subtask of yours is merged or done, one at least merged: the story point's rule.
    pub(crate) fn ended(&self) -> bool {
        self.open().is_none() && self.subtasks.iter().any(|row| self.finished(row))
    }

    /// The merged subtasks: key, title and merged PRs as `repo#number`.
    pub(crate) fn merged(&self) -> Vec<(&'a str, &'a str, Vec<String>)> {
        self.subtasks
            .iter()
            .filter(|row| self.finished(row))
            .filter_map(|row| {
                let key = row["key"].as_str()?;
                let ours = self.prs[key].iter().filter(|pr| pr.merged);
                Some((
                    key,
                    row["title"].as_str().unwrap_or_default(),
                    ours.map(Pr::key).collect(),
                ))
            })
            .collect()
    }
}

/// Why `prw jira qa` on `key` waits: a subtask of its story is not merged or done yet, and the session of the story's
/// last merge writes the one note. None for a ticket with no subtasks (its one merge is the last), a ticket outside
/// the kept read, or when none is open.
pub fn qa_waits(key: &str, conn: &Connection) -> Option<String> {
    let read = Read::kept(conn);
    let all = read::all(&read);
    all.iter().find(|row| row["key"] == key)?;
    let prs = Pr::by_ticket(conn);
    let found = Story::around(&all, key, &prs);
    let (story, open) = (found.key(), found.open()?);
    Some(format!(
        "{open} of {story} is not merged yet: the session of the story's last merge writes its QA note, after that merge"
    ))
}

/// Where the tickets' work stands: the points each has reached.
pub(crate) struct Points;

impl Points {
    pub(crate) fn pictures(conn: &Connection) -> Vec<Picture> {
        keep::Keep::on(conn)
            .picture_keys(PR)
            .unwrap_or_default()
            .iter()
            .filter_map(|key| keep::Keep::on(conn).picture(PR, key).ok().flatten())
            .filter_map(|facts| serde_json::from_str(&facts).ok())
            .collect()
    }
}
