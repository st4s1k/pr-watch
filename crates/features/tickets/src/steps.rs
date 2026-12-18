use std::collections::BTreeMap;
use std::sync::Arc;

use prw_core::config::Settings;
use prw_sessions::lane::{Direct, Lane};
use prw_store::keep;
use prw_store::registry::Registry;
use prw_store::store::Db;
use prw_types::statedir::StateDir;
use serde_json::{json, Map, Value};

use crate::claims::Claims;
use crate::localwork::LocalWork;
use crate::plan::{By, Plan};
use crate::points;
use crate::prs::{self, Pr};
use crate::rules::moves::lowered;
use crate::ticket::Ticket;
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
    fn of(conn: &Db, key: &str) -> Self {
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

    fn save(&self, conn: &Db, key: &str) -> Result<(), Error> {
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
    pub planned: By,
}

#[derive(Debug, Default, PartialEq)]
pub struct Steps {
    pub list: Vec<TicketStep>,
    pub code: bool,
    pub done: bool,
}

impl Steps {
    pub fn of(state_dir: &StateDir, conn: &Db, key: &str) -> Self {
        let note = Note::of(conn, key);
        let plan = Plan::of(state_dir, key);
        let code = !plan.listed && !plan.criteria.is_empty();
        let list = plan
            .steps
            .into_iter()
            .map(|step| TicketStep {
                by: note.owners.get(&step.words).copied().unwrap_or(step.by),
                ticked: note.ticked.contains(&step.words),
                planned: step.by,
                words: step.words,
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

    pub fn builds(state_dir: &StateDir, conn: &Db, key: &str) -> Result<(), Error> {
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

    pub fn left_line(state_dir: &StateDir, conn: &Db, key: &str) -> Option<String> {
        LocalWork::of(state_dir, key)
            .is_none()
            .then(|| Self::of(state_dir, conn, key).line())
            .flatten()
    }

    pub fn tick(conn: &Db, key: &str, words: &str, on: bool) -> Result<(), Error> {
        let mut note = Note::of(conn, key);
        note.ticked.retain(|one| one != words);
        if on {
            note.ticked.push(words.to_string());
        } else {
            note.done = false;
        }
        note.save(conn, key)
    }

    fn by_of(&self, words: &str) -> Option<(By, By)> {
        self.list
            .iter()
            .find(|step| step.words == words)
            .map(|step| (step.by, step.planned))
    }

    pub fn give_in(
        claims: &Claims<'_>,
        lane: &impl Lane,
        reg: &Arc<Registry>,
        key: &str,
        words: &str,
        now: i64,
    ) -> Result<String, Error> {
        let state_dir = claims.run.state_dir;
        let (by, planned, own) = lane
            .read(|conn| {
                Self::of(state_dir, conn, key)
                    .by_of(words)
                    .map(|(by, planned)| (by, planned, Claims::own_task(conn, key).is_some()))
            })?
            .ok_or_else(|| Error::Refused(format!("{key} has no step \"{words}\"")))?;
        let to = by.other();
        if to == By::Agent && own {
            claims.release_in(lane, reg, key, now)?;
        }
        let (state, own_key, own_words) = (state_dir.clone(), key.to_string(), words.to_string());
        lane.write(move |conn| {
            if Self::of(&state, conn, &own_key).by_of(&own_words) != Some((by, planned)) {
                return Err(Error::Stale);
            }
            let mut note = Note::of(conn, &own_key);
            if planned == to {
                note.owners.remove(&own_words);
            } else {
                note.owners.insert(own_words, to);
            }
            note.save(conn, &own_key)
        })??;
        let line = format!("{key}: {words} · {}", to.label());
        Ok(Self::own_if_yours_in(claims, lane, reg, key, now).unwrap_or(line))
    }

    fn state(step: &TicketStep, conn: &Db, key: &str, prs: &[Pr]) -> &'static str {
        match step.by {
            By::Agent if points::finished(prs) => "done",
            By::Agent if !Ticket::of(conn, key).sessions(conn).is_empty() => "working",
            By::Agent => "",
            By::You if step.ticked => "ticked",
            By::You => "open",
        }
    }

    pub fn shown(&self, state_dir: &StateDir, conn: &Db, key: &str, prs: &[Pr]) -> Value {
        let list: Vec<Value> = self
            .list
            .iter()
            .map(|step| json!({"by": step.by.name(), "words": step.words, "state": Self::state(step, conn, key, prs)}))
            .collect();
        let mixed =
            self.list.iter().any(|step| step.by == By::Agent) && self.yours().next().is_some();
        let pr = prs::shown(prs).map(|pr| {
            let url = Settings::of(state_dir)
                .watched()
                .iter()
                .find(|repo| repo.name.as_str() == pr.repo)
                .map(|repo| repo.pr_url(pr.number));
            json!({"text": format!("{}#{}", pr.repo, pr.number), "url": url})
        });
        json!({"list": list, "mixed": mixed, "pr": pr, "done": self.done_word(conn, key)})
    }

    fn done_asked(&self, conn: &Db, key: &str) -> bool {
        Claims::own_task(conn, key).is_some() && self.yours().next().is_some()
    }

    fn done_word(&self, conn: &Db, key: &str) -> &'static str {
        match (
            self.done_asked(conn, key) && !self.done,
            self.left().is_empty(),
        ) {
            (false, _) => "",
            (true, true) => "on",
            (true, false) => "off",
        }
    }

    pub fn press_done(state_dir: &StateDir, conn: &Db, key: &str) -> Result<String, Error> {
        let steps = Self::of(state_dir, conn, key);
        if !steps.done_asked(conn, key) || !steps.left().is_empty() {
            return Err(Error::Refused("Tick every step first.".into()));
        }
        let mut note = Note::of(conn, key);
        note.done = true;
        note.save(conn, key)?;
        Ok(format!(
            "{key}: its steps are done; it moves to its next status"
        ))
    }

    pub fn pressed(conn: &Db, key: &str) -> bool {
        Note::of(conn, key).done
    }

    pub fn undone(conn: &Db, key: &str) -> Result<(), Error> {
        let mut note = Note::of(conn, key);
        if !note.done {
            return Ok(());
        }
        note.done = false;
        note.save(conn, key)
    }

    pub fn planned(
        claims: &Claims<'_>,
        reg: &Registry,
        conn: &mut Db,
        key: &str,
        now: i64,
    ) -> Result<Option<String>, Error> {
        Self::undone(conn, key)?;
        Ok(Self::own_if_yours(claims, reg, conn, key, now))
    }

    pub fn told(&self) -> Option<String> {
        let given: Vec<String> = self
            .list
            .iter()
            .filter(|step| step.by != step.planned)
            .map(|step| format!("{} is {}", step.words, step.by.label()))
            .collect();
        (!given.is_empty()).then(|| {
            format!(
                "Your user set these steps' owners: {}. Keep them so in plan.md.",
                given.join("; ")
            )
        })
    }

    pub fn own_if_yours(
        claims: &Claims<'_>,
        reg: &Registry,
        conn: &mut Db,
        key: &str,
        now: i64,
    ) -> Option<String> {
        Self::own_if_yours_in(claims, &Direct::on(conn), &Arc::new(reg.clone()), key, now)
    }

    fn own_if_yours_in(
        claims: &Claims<'_>,
        lane: &impl Lane,
        reg: &Arc<Registry>,
        key: &str,
        now: i64,
    ) -> Option<String> {
        let mine = lane
            .read(|conn| {
                let steps = Self::of(claims.run.state_dir, conn, key);
                steps.yours_only() && !steps.left().is_empty() && Claims::held(conn, key).is_none()
            })
            .ok()?;
        mine.then(|| claims.own_in(lane, reg, key, BY, WHY, now).ok())
            .flatten()
    }
}

#[cfg(test)]
#[path = "tests/steps.rs"]
mod tests;
