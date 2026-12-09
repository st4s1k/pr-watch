use std::collections::HashMap;

use prw_store::claimed::story_in;
use prw_store::store::Connection;
use prw_types::statedir::StateDir;
use serde_json::{json, Value};

use crate::claims::Claims;
use crate::columns::Columns;
use crate::localwork::LocalWork;
use crate::path;
use crate::points::{self, Story};
use crate::prs::Pr;
use crate::read;
use crate::step::{Column, Step};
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

#[derive(Default)]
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

pub(crate) fn column_of(step: Step) -> Option<Column> {
    step.jira()
        .or((step == Step::NotYours).then_some(Column::Merged))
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
    pub(crate) prs: HashMap<String, Vec<Pr>>,
}

impl Round<'_> {
    fn row(&self, key: &str) -> Option<&Value> {
        self.rows.iter().copied().find(|row| row["key"] == key)
    }

    fn todo(&self, key: &str) -> bool {
        self.row(key)
            .is_some_and(|row| row["category"] == read::TODO)
    }

    fn yours(&self, key: &str) -> bool {
        self.row(key).is_some_and(|row| row["mine"] == true)
    }

    pub(crate) fn story_of(&self, key: &str) -> Option<&str> {
        self.row(key).and_then(story_in)
    }

    pub(crate) fn owed(
        &self,
        state_dir: &StateDir,
        conn: &Connection,
        key: &str,
        column: Column,
    ) -> Vec<Owed> {
        match column {
            Column::Start if self.todo(key) => std::iter::once(key)
                .chain(self.story_of(key).filter(|story| self.todo(story)))
                .map(|issue| Owed::of(issue, "start", words("start")))
                .collect(),
            Column::Start => Vec::new(),
            Column::PrOpened if self.only_drafts(conn, key) => Vec::new(),
            Column::PrOpened => vec![Owed::of(key, "pr", words("pr"))],
            Column::Merged => self.merged(state_dir, conn, key),
        }
    }

    fn only_drafts(&self, conn: &Connection, key: &str) -> bool {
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

    fn kind_row(&self, key: &str) -> Option<Owed> {
        if self.story_of(key).is_some() {
            Some(Owed::of(key, "merge", words("merge")))
        } else if Story::around(&self.rows, key, &self.prs).open().is_none() {
            Some(Owed::of(key, "story", OWN))
        } else {
            None
        }
    }

    fn merged(&self, state_dir: &StateDir, conn: &Connection, key: &str) -> Vec<Owed> {
        let ours = self.prs.get(key).map_or(&[][..], Vec::as_slice);
        let own = Claims::own_task(conn, key).is_some();
        let pressed = Steps::pressed(conn, key);
        if !points::finished(ours) {
            return match (ours.is_empty() && own, pressed) {
                (false, _) => Vec::new(),
                (true, false) => vec![Owed::of(key, "hand", words("hand"))],
                (true, true) => self.kind_row(key).into_iter().collect(),
            };
        }
        let story = self.story_of(key);
        let mut out = Vec::new();
        let local = LocalWork::of(state_dir, key);
        let unfinished = Steps::of(state_dir, conn, key).hand().is_some() && local.is_none();
        let hand = own || unfinished || local.and_then(|local| local.yours()).is_some();
        if hand && !pressed {
            out.push(Owed::of(key, "hand", words("hand")));
        } else {
            out.extend(self.kind_row(key));
        }
        if let Some(story) = story
            .filter(|story| self.yours(story) && Story::of(&self.rows, story, &self.prs).ended())
        {
            out.push(Owed::of(story, "story", words("story")));
        }
        out
    }
}
