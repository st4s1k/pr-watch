use std::collections::HashSet;

use prw_core::log::{self, OrLog};
use prw_store::keep;
use prw_store::store::Db;
use prw_types::failure::Failure;
use prw_types::statedir::StateDir;
use prw_types::TicketKey;
use serde_json::Value;

use crate::prs::Pr;
pub(crate) use crate::rules::localwork::{LocalWorkRule, NoteBlock, Part};
use crate::step::Step;
use crate::ticket::Ticket;
use crate::unread::Unread;
use crate::work::Work;
use crate::{LocalWorkError, WorkError};

const NOTE: &str = "local-work";
const FILE: &str = "local.json";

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
        Ok(Self {
            parts: LocalWorkRule::parse_parts(&body)?,
        })
    }

    pub(crate) fn clear(state_dir: &StateDir, conn: &Db, key: &str) {
        let _ = std::fs::remove_file(Self::file(state_dir, key));
        keep::Keep::on(conn)
            .note_del(NOTE, key)
            .or_log("local work note");
    }

    pub(crate) fn of(state_dir: &StateDir, key: &str) -> Option<Self> {
        Self::read(state_dir, key).ok()
    }

    pub fn passed(state_dir: &StateDir, key: &str) -> Vec<String> {
        Self::of(state_dir, key).map_or_else(Vec::new, |work| LocalWorkRule::passed(&work.parts))
    }

    pub(crate) fn failed(&self) -> Option<&Part> {
        LocalWorkRule::failed(&self.parts)
    }

    pub(crate) fn failed_at(state_dir: &StateDir, key: &str, step: Option<&str>) -> Option<String> {
        if !LocalWorkRule::shows_failed(step) {
            return None;
        }
        Self::of(state_dir, key)?
            .failed()
            .map(|part| part.what.clone())
    }

    pub(crate) fn yours(&self) -> Option<String> {
        LocalWorkRule::yours(&self.parts)
    }

    pub(crate) fn delivered(state_dir: &StateDir, conn: &Db, rows: &[&Value]) -> HashSet<String> {
        let mut delivered = Pr::merged_notes(conn);
        delivered.extend(Self::ended(state_dir, conn, rows));
        delivered
    }

    pub(crate) fn delivered_checked(
        state_dir: &StateDir,
        conn: &Db,
        rows: &[&Value],
    ) -> Result<HashSet<String>, Failure> {
        let mut delivered = Pr::merged_notes_checked(conn)?;
        delivered.extend(Self::ended(state_dir, conn, rows));
        Ok(delivered)
    }

    fn ended<'a>(
        state_dir: &'a StateDir,
        conn: &'a Db,
        rows: &[&Value],
    ) -> impl Iterator<Item = String> + 'a {
        Ticket::with_steps(conn, rows)
            .into_iter()
            .filter(move |(key, ticket)| {
                let past = matches!(
                    ticket.step(),
                    Some(Step::MovingJira | Step::YourCall | Step::Done)
                );
                past && Self::of(state_dir, key).is_some_and(|local| {
                    local.failed().is_none()
                        && (local.yours().is_none() || crate::steps::Steps::pressed(conn, key))
                })
            })
            .map(|(key, _)| key)
    }

    pub(crate) fn waiting_skill(conn: &Db, key: &str) -> Option<String> {
        let raw = keep::Keep::on(conn).note_get(NOTE, key).ok().flatten()?;
        LocalWorkRule::waiting_skill(&raw)
    }

    pub(crate) fn ran(conn: &Db, key: &str) -> bool {
        let raw = keep::Keep::on(conn).note_get(NOTE, key).ok().flatten();
        raw.as_deref() == Some(LocalWorkRule::STARTED)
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
                let target = prw_core::sessionskills::SessionSkills::link_target(&path)
                    .ok()
                    .flatten()
                    .map(|to| to.display().to_string())
                    .unwrap_or_default();
                let has_md = path.join("SKILL.md").is_file();
                format!("{name}:{target}:{has_md}")
            })
            .collect();
        items.sort();
        items.join("|")
    }

    fn note_blocks(conn: &Db, key: &str, folder_state: &str) -> bool {
        let raw = keep::Keep::on(conn).note_get(NOTE, key).ok().flatten();
        match LocalWorkRule::note_blocks(raw.as_deref(), folder_state) {
            NoteBlock::Allow => false,
            NoteBlock::Block => true,
            NoteBlock::ClearAndAllow => {
                keep::Keep::on(conn)
                    .note_del(NOTE, key)
                    .or_log("local work note");
                false
            }
        }
    }

    #[cfg(test)]
    pub(crate) fn start_all(
        state_dir: &StateDir,
        conn: &mut Db,
        rows: &[&Value],
        launcher: &dyn Launches,
    ) -> Vec<String> {
        Self::start_all_on(
            state_dir,
            conn,
            &prw_pr::pictureshelf::PictureShelf::new(),
            rows,
            launcher,
        )
    }

    pub(crate) fn start_all_on(
        state_dir: &StateDir,
        conn: &mut Db,
        shelf: &prw_pr::pictureshelf::PictureShelf,
        rows: &[&Value],
        launcher: &dyn Launches,
    ) -> Vec<String> {
        let Some(prs) = Unread::or_waits(
            Pr::by_ticket_checked_on(conn, shelf).map_err(Unread::PullRequests),
            "starting the work after the merge",
        ) else {
            return Vec::new();
        };
        let steps = Ticket::with_steps(conn, rows);
        let folder_state = Self::skill_folder_state(state_dir);
        let mut lines = Vec::new();
        for row in rows {
            let key = row["key"].as_str().unwrap_or("");
            let at_local = steps.get(key).and_then(Ticket::step) == Some(Step::Local);
            if !LocalWorkRule::should_start(at_local, false, false)
                || !LocalWorkRule::should_start(
                    true,
                    Self::note_blocks(conn, key, &folder_state),
                    false,
                )
                || !LocalWorkRule::should_start(true, false, Self::file(state_dir, key).is_file())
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
                    keep::Keep::on(conn)
                        .note_put(NOTE, key, LocalWorkRule::STARTED)
                        .or_log("local work note");
                    said
                }
                Err(why) => {
                    if let WorkError::Sessions(prw_sessions::Error::SkillMissing(ref skill)) = why {
                        let note = LocalWorkRule::missing_skill_note(skill, &folder_state);
                        keep::Keep::on(conn)
                            .note_put(NOTE, key, &note)
                            .or_log("local work note");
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
