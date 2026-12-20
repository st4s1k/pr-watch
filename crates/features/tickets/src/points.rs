use std::collections::{HashMap, HashSet};

use prw_pr::engine::PR;
use prw_pr::picture::Picture;
use prw_store::claimed::story_in;
use prw_store::keep;
use prw_store::store::Db;
use prw_types::statedir::StateDir;
use serde_json::Value;

use crate::localwork::LocalWork;
use crate::prs::Pr;
use crate::read;
use crate::read::Read;

#[cfg(test)]
thread_local! {
    static FOREIGN_BUILDS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

#[cfg(test)]
pub(crate) fn reset_foreign_builds() {
    FOREIGN_BUILDS.set(0);
}

#[cfg(test)]
pub(crate) fn foreign_builds() -> usize {
    FOREIGN_BUILDS.get()
}

pub fn foreign(read: &Value) -> HashSet<String> {
    foreign_of(&read::all(read))
}

pub(crate) fn foreign_of(all: &[&Value]) -> HashSet<String> {
    #[cfg(test)]
    FOREIGN_BUILDS.set(FOREIGN_BUILDS.get() + 1);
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

pub(crate) fn finished(prs: &[Pr]) -> bool {
    prs.iter().all(|one| one.merged || one.closed) && prs.iter().any(|one| one.merged)
}

pub(crate) struct Story<'a> {
    key: &'a str,
    subtasks: Vec<&'a Value>,
    prs: &'a HashMap<String, Vec<Pr>>,
    delivered: Option<&'a HashSet<String>>,
}

impl<'a> Story<'a> {
    pub(crate) fn of(rows: &[&'a Value], key: &'a str, prs: &'a HashMap<String, Vec<Pr>>) -> Self {
        let mut subtasks: Vec<&Value> = rows
            .iter()
            .copied()
            .filter(|row| story_in(row) == Some(key))
            .collect();
        subtasks.sort_by_key(|row| row["key"].as_str().unwrap_or_default());
        Self {
            key,
            subtasks,
            prs,
            delivered: None,
        }
    }

    pub(crate) fn with_delivered(mut self, delivered: &'a HashSet<String>) -> Self {
        self.delivered = Some(delivered);
        self
    }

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

    pub(crate) fn has_subtasks(&self) -> bool {
        !self.subtasks.is_empty()
    }

    fn finished(&self, row: &Value) -> bool {
        let Some(key) = row["key"].as_str() else {
            return false;
        };
        match self.prs.get(key) {
            Some(ours) if !ours.is_empty() => finished(ours),
            _ => self.delivered.is_some_and(|set| set.contains(key)),
        }
    }

    pub(crate) fn open(&self) -> Option<&'a str> {
        self.unmerged(true).next()
    }

    pub(crate) fn unmerged(&self, mine_only: bool) -> impl Iterator<Item = &'a str> + '_ {
        self.subtasks
            .iter()
            .filter(move |row| (!mine_only || row["mine"] == true) && !self.finished(row))
            .filter(|row| !read::done(row))
            .filter_map(|row| row["key"].as_str())
    }

    pub(crate) fn ended(&self) -> bool {
        self.open().is_none() && self.subtasks.iter().any(|row| self.finished(row))
    }

    pub(crate) fn merged(&self) -> Vec<(&'a str, &'a str, Vec<String>)> {
        self.subtasks
            .iter()
            .filter(|row| self.finished(row))
            .filter_map(|row| {
                let key = row["key"].as_str()?;
                let ours = self.prs.get(key).into_iter().flatten();
                Some((
                    key,
                    row["title"].as_str().unwrap_or_default(),
                    ours.filter(|pr| pr.merged).map(Pr::key).collect(),
                ))
            })
            .collect()
    }
}

pub fn qa_waits(key: &str, state_dir: &StateDir, conn: &Db) -> Option<String> {
    let read = Read::kept(conn);
    let all = read::all(&read);
    all.iter().find(|row| row["key"] == key)?;
    let prs = Pr::by_ticket(conn);
    let delivered = LocalWork::delivered(state_dir, conn, &all);
    let found = Story::around(&all, key, &prs).with_delivered(&delivered);
    let (story, open) = (found.key(), found.open()?);
    Some(format!(
        "{open} of {story} is not merged yet: the session of the story's last merge writes its QA note, after that merge"
    ))
}

pub fn words_early(
    given: &prw_jira::Given,
    key: &str,
    state_dir: &StateDir,
    conn: &Db,
) -> Option<String> {
    match given {
        prw_jira::Given::Said(words) if words.for_qa() => qa_waits(key, state_dir, conn),
        prw_jira::Given::Said(_) | prw_jira::Given::Missing | prw_jira::Given::Nothing => None,
    }
}

pub(crate) struct Points;

impl Points {
    pub(crate) fn pictures(conn: &Db) -> Vec<Picture> {
        Self::pictures_on(conn, &prw_pr::pictureshelf::PictureShelf::new())
    }

    pub(crate) fn pictures_on(
        conn: &Db,
        shelf: &prw_pr::pictureshelf::PictureShelf,
    ) -> Vec<Picture> {
        keep::Keep::on(conn)
            .picture_keys(PR)
            .unwrap_or_default()
            .iter()
            .filter_map(|key| shelf.kept(conn, key))
            .map(|picture| (*picture).clone())
            .collect()
    }
}
