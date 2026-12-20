#[cfg(test)]
use std::cell::Cell;
use std::collections::{HashMap, HashSet};

use prw_store::claimed::story_in;
use prw_store::store::Db;
use prw_types::statedir::StateDir;
use serde_json::{json, Value};

use crate::claims::Claims;
use crate::columns::Columns;
use crate::localwork::LocalWork;
use crate::path;
use crate::points::{self, Story};
use crate::prs::Pr;
use crate::read;
use crate::rules::standin::{OwnSubtaskRaw, Teammates};
use crate::step::Column;
use crate::steps::Steps;

pub(crate) const KIND: &str = "jira-move";
const WORDS: [(&str, &str); 5] = [
    ("start", "Its session started"),
    ("pr", "Its PR opened"),
    ("merge", "Its PR merged"),
    ("story", "Its last subtask merged"),
    ("hand", "A part by hand is left"),
];
const OWN: &str = "Its PR merged";
const STEPS_DONE: &str = "Its steps are done";
const LAST_DONE: &str = "Its last subtask is done";

#[derive(Clone, Debug, Default)]
pub(crate) struct Standing {
    pub(crate) status: String,
    pub(crate) category: String,
}

impl Standing {
    pub(crate) fn of(read: &Value, key: &str) -> Self {
        let text = |row: &Value, field: &str| row[field].as_str().unwrap_or("").to_string();
        read::all(read)
            .into_iter()
            .find(|row| row["key"] == key)
            .map(|row| Self {
                status: text(row, "status"),
                category: text(row, "category"),
            })
            .unwrap_or_default()
    }
}

pub(crate) fn reached(columns: Option<&Columns>, at: &Standing, target: &str) -> bool {
    path::plain(&at.status) == path::plain(target)
        || Columns::passed(columns, &at.status, &at.category, target)
}

pub(crate) fn stuck(mut flag: Value, said: &str, from: &str) -> Value {
    flag["state"] = json!("stuck");
    flag["said"] = json!(said);
    flag["from"] = json!(from);
    flag
}

pub(crate) fn words(point: &str) -> &'static str {
    WORDS
        .iter()
        .find(|(name, _)| *name == point)
        .map_or("", |(_, said)| said)
}

pub(crate) fn source(key: &str) -> String {
    format!("{KIND}:{key}")
}

#[derive(Clone, Copy)]
pub(crate) struct Slot<'a> {
    pub(crate) key: &'a str,
    pub(crate) point: &'a str,
}

pub(crate) struct Owed {
    pub(crate) issue: String,
    pub(crate) point: &'static str,
    pub(crate) words: &'static str,
}

impl Owed {
    fn of(issue: &str, point: &'static str, said: &'static str) -> Self {
        Self {
            issue: issue.to_string(),
            point,
            words: said,
        }
    }
}

pub(crate) struct Round<'a> {
    pub(crate) read: &'a Value,
    pub(crate) rows: Vec<&'a Value>,
    by_key: HashMap<&'a str, &'a Value>,
    pub(crate) prs: HashMap<String, Vec<Pr>>,
    pub(crate) delivered: HashSet<String>,
    #[cfg(test)]
    row_touches: Cell<usize>,
}

impl<'a> Round<'a> {
    pub(crate) fn new(
        read: &'a Value,
        rows: Vec<&'a Value>,
        prs: HashMap<String, Vec<Pr>>,
        delivered: HashSet<String>,
    ) -> Self {
        let mut by_key = HashMap::with_capacity(rows.len());
        for &row in &rows {
            if let Some(key) = row["key"].as_str() {
                by_key.entry(key).or_insert(row);
            }
        }
        Self {
            read,
            rows,
            by_key,
            prs,
            delivered,
            #[cfg(test)]
            row_touches: Cell::new(0),
        }
    }

    #[cfg(test)]
    pub(crate) fn row_touches(&self) -> usize {
        self.row_touches.get()
    }

    fn row(&self, key: &str) -> Option<&'a Value> {
        #[cfg(test)]
        self.row_touches.set(self.row_touches.get() + 1);
        self.by_key.get(key).copied()
    }

    pub(crate) fn todo(&self, key: &str) -> bool {
        self.row(key)
            .is_some_and(|row| row["category"] == read::TODO)
    }

    pub(crate) fn yours(&self, key: &str) -> bool {
        self.row(key).is_some_and(|row| row["mine"] == true)
    }

    pub(crate) fn story_of(&self, key: &str) -> Option<&str> {
        self.row(key).and_then(story_in)
    }

    pub(crate) fn finished(&self, key: &str) -> bool {
        match self.prs.get(key) {
            Some(ours) if !ours.is_empty() => points::finished(ours),
            _ => self.delivered.contains(key),
        }
    }

    pub(crate) fn teammates(&self, story: &str) -> Teammates {
        let mut any = false;
        for &row in &self.rows {
            if story_in(row) != Some(story) || row["mine"] == true {
                continue;
            }
            if row["assignee"]
                .as_str()
                .is_none_or(|name| name.trim().is_empty())
            {
                continue;
            }
            any = true;
            if !read::done(row) {
                return Teammates::Open;
            }
        }
        if any {
            Teammates::Ended
        } else {
            Teammates::None
        }
    }

    pub(crate) fn own_subtasks(&self, conn: &Db, story: &str) -> Vec<OwnSubtaskRaw> {
        self.rows
            .iter()
            .copied()
            .filter(|row| story_in(row) == Some(story) && row["mine"] == true)
            .filter_map(|row| {
                let key = row["key"].as_str()?;
                Some(OwnSubtaskRaw {
                    key: key.to_string(),
                    finished: self.finished(key) || read::done(row),
                    merged_at: self
                        .prs
                        .get(key)
                        .and_then(|prs| Pr::newest_merge(conn, prs)),
                    at: Standing {
                        status: row["status"].as_str().unwrap_or("").to_string(),
                        category: row["category"].as_str().unwrap_or("").to_string(),
                    },
                })
            })
            .collect()
    }

    pub(crate) fn owed(
        &self,
        state_dir: &StateDir,
        conn: &Db,
        key: &str,
        column: Column,
        story_status: Option<&str>,
    ) -> Vec<Owed> {
        match column {
            Column::Start if self.todo(key) => std::iter::once(key)
                .chain(self.story_of(key).filter(|story| self.todo(story)))
                .map(|issue| Owed::of(issue, "start", words("start")))
                .collect(),
            Column::Start => Vec::new(),
            Column::PrOpened if self.only_drafts(conn, key) => Vec::new(),
            Column::PrOpened => vec![Owed::of(key, "pr", words("pr"))],
            Column::Merged => self.merged(state_dir, conn, key, story_status),
        }
    }

    fn only_drafts(&self, conn: &Db, key: &str) -> bool {
        let mut open = self
            .prs
            .get(key)
            .into_iter()
            .flatten()
            .filter(|pr| pr.open())
            .peekable();
        open.peek().is_some()
            && open.all(|pr| pr.picture(conn).is_some_and(|picture| picture.flags.draft))
    }

    fn kind_row(&self, key: &str, no_code: bool) -> Option<Owed> {
        let (merge, own) = if no_code {
            (STEPS_DONE, STEPS_DONE)
        } else {
            (words("merge"), OWN)
        };
        if self.story_of(key).is_some() {
            Some(Owed::of(key, "merge", merge))
        } else if Story::around(&self.rows, key, &self.prs)
            .with_delivered(&self.delivered)
            .open()
            .is_none()
        {
            Some(Owed::of(key, "story", own))
        } else {
            None
        }
    }

    fn merged(
        &self,
        state_dir: &StateDir,
        conn: &Db,
        key: &str,
        story_status: Option<&str>,
    ) -> Vec<Owed> {
        let ours = self.prs.get(key).map_or(&[][..], Vec::as_slice);
        let own = Claims::own_task(conn, key).is_some();
        let pressed = Steps::pressed(conn, key);
        let steps = Steps::of(state_dir, conn, key);
        let no_code = ours.is_empty() && steps.yours_only();
        if !self.finished(key) {
            return match (ours.is_empty() && own, pressed) {
                (false, _) => Vec::new(),
                (true, false) => vec![Owed::of(key, "hand", words("hand"))],
                (true, true) => self.kind_row(key, no_code).into_iter().collect(),
            };
        }
        let story = self.story_of(key);
        let local = LocalWork::of(state_dir, key);
        let unfinished = steps.hand().is_some() && local.is_none();
        let hand = own || unfinished || local.and_then(|local| local.yours()).is_some();
        let mine = if hand && !pressed {
            Some(Owed::of(key, "hand", words("hand")))
        } else {
            self.kind_row(key, no_code)
        };
        let last = if no_code { LAST_DONE } else { words("story") };
        let parent = story
            .filter(|story| {
                self.yours(story)
                    && Story::of(&self.rows, story, &self.prs)
                        .with_delivered(&self.delivered)
                        .ended()
            })
            .map(|story| Owed::of(story, "story", last));
        let story_first = story.is_some_and(|story| {
            mine.as_ref().is_some_and(|one| one.point == "merge")
                && parent.is_some()
                && self.teammates(story) == Teammates::Ended
                && story_status.is_some_and(|target| {
                    path::plain(&Standing::of(self.read, key).status) == path::plain(target)
                })
        });
        let mut out = Vec::new();
        if story_first {
            out.extend(parent);
            out.extend(mine);
        } else {
            out.extend(mine);
            out.extend(parent);
        }
        out
    }
}

#[cfg(test)]
#[path = "tests/standing.rs"]
mod tests;
