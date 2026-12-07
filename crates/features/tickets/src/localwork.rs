use prw_core::cli::provider::Provider;
use prw_core::log;
use prw_core::notifier::Notifier;
use prw_core::programs::Programs;
use prw_core::sessions::Sessions;
use prw_core::ticketboard::TicketBoard;
use prw_sessions::launch::Launcher;
use prw_store::keep;
use prw_store::store::Connection;
use prw_types::statedir::StateDir;
use prw_types::TicketKey;
use serde_json::{json, Value};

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
pub struct LocalWork {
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

pub(crate) struct LocalSessions<'a> {
    pub sessions: &'a dyn Sessions,
    pub programs: &'a dyn Programs,
    pub claude: &'a dyn Provider,
    pub notifier: &'a dyn Notifier,
    pub jira: Option<&'a dyn TicketBoard>,
}

impl Launches for LocalSessions<'_> {
    fn launch(
        &self,
        work: &Work,
        state_dir: &StateDir,
        row: &Value,
        hand: &str,
        merged: &[String],
    ) -> Result<String, WorkError> {
        let launcher = Launcher::of(
            state_dir,
            self.sessions,
            self.programs,
            self.claude,
            self.notifier,
            self.jira,
        );
        work.launch_local(&launcher, state_dir, row, hand, merged)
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
        TicketKey::parse_unit(key)
            .map_or_else(
                |_| {
                    state_dir
                        .join("tickets")
                        .join(key.replace(['/', '\\'], "_"))
                },
                |(ticket, _)| state_dir.ticket_work(&ticket),
            )
            .join(FILE)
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

    pub fn passed(state_dir: &StateDir, key: &str) -> Vec<String> {
        Self::of(state_dir, key).map_or_else(Vec::new, |work| {
            work.parts
                .into_iter()
                .filter(|part| part.outcome == Outcome::Pass)
                .map(|part| part.what)
                .collect()
        })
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

    pub(crate) fn waiting_skill(conn: &Connection, key: &str) -> Option<String> {
        let raw = keep::Keep::on(conn).note_get(NOTE, key).ok().flatten()?;
        let kept: Value = serde_json::from_str(&raw).ok()?;
        kept["skill"]
            .as_str()
            .filter(|skill| !skill.is_empty())
            .map(|skill| skill.strip_prefix("prw:").unwrap_or(skill).to_string())
    }

    fn skill_folder_state(state_dir: &StateDir) -> String {
        let dir = state_dir.session_skills().join("skills");
        let Ok(entries) = std::fs::read_dir(&dir) else {
            return String::new();
        };
        let mut items: Vec<String> = entries
            .flatten()
            .map(|entry| {
                let path = entry.path();
                let name = entry.file_name().to_string_lossy().into_owned();
                let target = std::fs::read_link(&path)
                    .ok()
                    .map(|to| to.display().to_string())
                    .unwrap_or_default();
                let has_md = path.join("SKILL.md").is_file();
                format!("{name}:{target}:{has_md}")
            })
            .collect();
        items.sort();
        items.join("|")
    }

    fn note_blocks(conn: &Connection, key: &str, folder_state: &str) -> bool {
        let Some(raw) = keep::Keep::on(conn).note_get(NOTE, key).ok().flatten() else {
            return false;
        };
        if raw == "started" {
            return true;
        }
        let Ok(kept) = serde_json::from_str::<Value>(&raw) else {
            return true;
        };
        if kept["state"].as_str() == Some(folder_state) {
            return true;
        }
        let _ = keep::Keep::on(conn).note_del(NOTE, key);
        false
    }

    pub(crate) fn start_all(
        state_dir: &StateDir,
        conn: &mut Connection,
        rows: &[&Value],
        launcher: &dyn Launches,
    ) -> Vec<String> {
        let steps = Ticket::with_steps(conn, rows);
        let prs = Pr::by_ticket(conn);
        let folder_state = Self::skill_folder_state(state_dir);
        let mut lines = Vec::new();
        for row in rows {
            let key = row["key"].as_str().unwrap_or("");
            let at_local = steps.get(key).and_then(Ticket::step) == Some(Step::Local);
            if !at_local
                || Self::note_blocks(conn, key, &folder_state)
                || Self::file(state_dir, key).is_file()
            {
                continue;
            }
            let hand = crate::steps::Steps::of(state_dir, conn, key)
                .hand()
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
                Err(why) => {
                    if let WorkError::Sessions(prw_sessions::Error::SkillMissing(ref skill)) = why {
                        let note = json!({"skill": skill, "state": folder_state}).to_string();
                        let _ = keep::Keep::on(conn).note_put(NOTE, key, &note);
                    }
                    format!("{key}: its local work did not start: {why}")
                }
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
