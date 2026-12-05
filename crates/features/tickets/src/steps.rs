use std::collections::BTreeMap;

use prw_core::keep;
use prw_core::statedir::StateDir;
use prw_core::store::Connection;
use prw_core::table::Registry;
use serde_json::{json, Map, Value};

use crate::claims::Claims;
use crate::localwork::LocalWork;
use crate::moves::lowered;
use crate::plan::{By, Plan};
use crate::Error;

const KIND: &str = "ticket-steps";
const BY: &str = "PR Watch";
const WHY: &str = "its steps are yours";

#[derive(Default)]
struct Note {
    ticked: Vec<String>,
    owners: BTreeMap<String, By>,
    done: bool,
}

impl Note {
    fn of(conn: &Connection, key: &str) -> Self {
        let value: Value = keep::Keep::on(conn)
            .note_get(KIND, key)
            .ok()
            .flatten()
            .and_then(|text| serde_json::from_str(&text).ok())
            .unwrap_or_default();
        Self {
            ticked: value["ticked"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(Value::as_str)
                .map(String::from)
                .collect(),
            owners: value["owners"]
                .as_object()
                .into_iter()
                .flatten()
                .filter_map(|(words, by)| Some((words.clone(), By::named(by.as_str()?)?)))
                .collect(),
            done: value["done"] == true,
        }
    }

    fn save(&self, conn: &Connection, key: &str) -> Result<(), Error> {
        let owners: Map<String, Value> = self
            .owners
            .iter()
            .map(|(words, by)| (words.clone(), json!(by.name())))
            .collect();
        let note = json!({"ticked": self.ticked, "owners": owners, "done": self.done});
        keep::Keep::on(conn).note_put(KIND, key, &note.to_string())?;
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct TicketStep {
    pub by: By,
    pub words: String,
    pub ticked: bool,
    pub given: bool,
}

#[derive(Debug, Default, PartialEq)]
pub struct Steps {
    pub list: Vec<TicketStep>,
    pub code: bool,
    pub done: bool,
}

impl Steps {
    pub fn of(state_dir: &StateDir, conn: &Connection, key: &str) -> Self {
        let note = Note::of(conn, key);
        let plan = Plan::of(state_dir, key);
        let code = !plan.listed && !plan.criteria.is_empty();
        let list = plan
            .steps
            .into_iter()
            .map(|step| {
                let given = note.owners.get(&step.words).copied();
                TicketStep {
                    by: given.unwrap_or(step.by),
                    ticked: note.ticked.contains(&step.words),
                    given: given.is_some(),
                    words: step.words,
                }
            })
            .collect();
        Self {
            list,
            code,
            done: note.done,
        }
    }

    fn yours(&self) -> impl Iterator<Item = &TicketStep> {
        self.list.iter().filter(|step| step.by == By::You)
    }

    pub fn left(&self) -> Vec<&TicketStep> {
        self.yours().filter(|step| !step.ticked).collect()
    }

    pub fn hand(&self) -> Option<String> {
        let left: Vec<&str> = self
            .left()
            .into_iter()
            .map(|step| step.words.as_str())
            .collect();
        (!left.is_empty()).then(|| left.join("; "))
    }

    pub fn yours_only(&self) -> bool {
        !self.code && !self.list.is_empty() && self.list.iter().all(|step| step.by == By::You)
    }

    pub fn builds(state_dir: &StateDir, conn: &Connection, key: &str) -> Result<(), Error> {
        if Self::of(state_dir, conn, key).yours_only() {
            return Err(Error::Refused(format!(
                "{key}: its plan has no Agent step, so nothing is built"
            )));
        }
        Ok(())
    }

    pub fn line(&self) -> Option<String> {
        match self.left().as_slice() {
            [] => None,
            [one] => Some(format!("1 step left: {}", lowered(&one.words))),
            many => Some(format!(
                "{} of {} steps left",
                many.len(),
                self.yours().count()
            )),
        }
    }

    pub fn left_line(state_dir: &StateDir, conn: &Connection, key: &str) -> Option<String> {
        LocalWork::of(state_dir, key)
            .is_none()
            .then(|| Self::of(state_dir, conn, key).line())
            .flatten()
    }

    pub fn tick(conn: &Connection, key: &str, words: &str, on: bool) -> Result<(), Error> {
        let mut note = Note::of(conn, key);
        note.ticked.retain(|one| one != words);
        if on {
            note.ticked.push(words.to_string());
        } else {
            note.done = false;
        }
        note.save(conn, key)
    }

    pub fn own_if_yours(
        claims: &Claims<'_>,
        reg: &Registry,
        conn: &mut Connection,
        key: &str,
        now: i64,
    ) -> Option<String> {
        let steps = Self::of(claims.state_dir, conn, key);
        let mine = steps.yours_only() && !steps.left().is_empty();
        (mine && Claims::held(conn, key).is_none())
            .then(|| claims.own(reg, conn, key, BY, WHY, now).ok())
            .flatten()
    }
}

#[cfg(test)]
#[path = "tests/steps.rs"]
mod tests;
