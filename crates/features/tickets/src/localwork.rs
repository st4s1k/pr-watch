use prw_core::keep;
use prw_core::log;
use prw_core::statedir::StateDir;
use prw_core::store::Connection;
use serde_json::Value;

use crate::prs::Pr;
use crate::step::Step;
use crate::ticket::Ticket;
use crate::work::Work;
use crate::{LocalWorkError, WorkError};

const NOTE: &str = "local-work";
const FILE: &str = "local.json";

#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Outcome {
    Pass,
    Fail,
    Yours,
}

#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Part {
    pub what: String,
    pub outcome: Outcome,
    pub why: String,
}

#[derive(Debug, PartialEq, Eq)]
pub(crate) struct LocalWork {
    parts: Vec<Part>,
}

pub(crate) trait Launches {
    fn launch(
        &self,
        work: &Work,
        state_dir: &StateDir,
        row: &Value,
        hand: &str,
        merged: &[String],
    ) -> Result<String, WorkError>;
}

pub(crate) struct Sessions;

impl Launches for Sessions {
    fn launch(
        &self,
        work: &Work,
        state_dir: &StateDir,
        row: &Value,
        hand: &str,
        merged: &[String],
    ) -> Result<String, WorkError> {
        work.launch_local(state_dir, row, hand, merged)
    }
}

impl Part {
    fn of(one: &Value) -> Result<Part, LocalWorkError> {
        let part = one["part"].as_str().unwrap_or("").trim();
        if part.is_empty() {
            return Err(LocalWorkError::NoPart);
        }
        let outcome = match one["result"].as_str().unwrap_or("") {
            "pass" => Outcome::Pass,
            "fail" => Outcome::Fail,
            "yours" => Outcome::Yours,
            other => {
                return Err(LocalWorkError::BadResult {
                    part: part.into(),
                    result: other.into(),
                })
            }
        };
        Ok(Part {
            what: part.into(),
            outcome,
            why: one["why"].as_str().unwrap_or("").trim().into(),
        })
    }
}

impl LocalWork {
    pub(crate) fn file(state_dir: &StateDir, key: &str) -> std::path::PathBuf {
        state_dir.ticket_work(key).join(FILE)
    }

    pub(crate) fn read(state_dir: &StateDir, key: &str) -> Result<Self, LocalWorkError> {
        let file = Self::file(state_dir, key);
        let text = std::fs::read_to_string(&file).map_err(|why| LocalWorkError::Unread {
            file: file.clone(),
            why,
        })?;
        let body: Value =
            serde_json::from_str(&text).map_err(|why| LocalWorkError::NotJson { file, why })?;
        let Some(list) = body["parts"].as_array() else {
            return Err(LocalWorkError::NoList);
        };
        let parts = list.iter().map(Part::of).collect::<Result<Vec<_>, _>>()?;
        if parts.is_empty() {
            return Err(LocalWorkError::Empty);
        }
        Ok(Self { parts })
    }

    pub(crate) fn clear(state_dir: &StateDir, conn: &Connection, key: &str) {
        let _ = std::fs::remove_file(Self::file(state_dir, key));
        let _ = keep::Keep::on(conn).note_del(NOTE, key);
    }

    pub(crate) fn of(state_dir: &StateDir, key: &str) -> Option<Self> {
        Self::read(state_dir, key).ok()
    }

    pub(crate) fn failed(&self) -> Option<&Part> {
        self.parts.iter().find(|one| one.outcome == Outcome::Fail)
    }

    pub(crate) fn failed_at(state_dir: &StateDir, key: &str, step: Option<&str>) -> Option<String> {
        if !matches!(step, Some("local" | "over")) {
            return None;
        }
        Self::of(state_dir, key)?
            .failed()
            .map(|part| part.what.clone())
    }

    pub(crate) fn yours(&self) -> Option<String> {
        let words: Vec<&str> = self
            .parts
            .iter()
            .filter(|one| one.outcome == Outcome::Yours)
            .map(|one| one.what.as_str())
            .collect();
        (!words.is_empty()).then(|| words.join("; "))
    }

    pub(crate) fn start_all(
        state_dir: &StateDir,
        conn: &mut Connection,
        rows: &[&Value],
        launcher: &dyn Launches,
    ) -> Vec<String> {
        let steps = Ticket::with_steps(conn, rows);
        let prs = Pr::by_ticket(conn);
        let mut lines = Vec::new();
        for row in rows {
            let key = row["key"].as_str().unwrap_or("");
            let at_local = steps.get(key).and_then(Ticket::step) == Some(Step::Local);
            let started = keep::Keep::on(conn).note_get(NOTE, key).ok().flatten();
            if !at_local || started.is_some() || Self::file(state_dir, key).is_file() {
                continue;
            }
            let hand = crate::plan::Plan::of(state_dir, key)
                .hand
                .unwrap_or_default();
            let merged: Vec<String> = prs
                .get(key)
                .into_iter()
                .flatten()
                .filter(|pr| pr.merged)
                .map(|pr| format!("{}#{}", pr.repo, pr.number))
                .collect();
            let work = Work::of(conn, key).unwrap_or(Work {
                repo: String::new(),
                folder: String::new(),
                branch: String::new(),
            });
            let line = match launcher.launch(&work, state_dir, row, &hand, &merged) {
                Ok(said) => {
                    let _ = keep::Keep::on(conn).note_put(NOTE, key, "started");
                    said
                }
                Err(why) => format!("{key}: its local work did not start: {why}"),
            };
            log::action(&line);
            lines.push(line);
        }
        lines
    }
}

#[cfg(test)]
#[path = "tests/localwork.rs"]
mod tests;
