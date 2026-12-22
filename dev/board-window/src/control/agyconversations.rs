use crate::cmds::files;
use crate::cmds::limited::bounded;
use crate::error::IoAt;
use crate::Error;
use prw_core::cli::Cli;
use prw_types::ConversationId;
use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, SystemTime};

const LOT: usize = 500;

pub struct AgyConversations {
    pub program: Option<PathBuf>,
    pub brain: PathBuf,
    pub limit: Duration,
}

impl AgyConversations {
    pub fn of_home(home: &Path) -> Self {
        Self {
            program: Cli::Agy.program().ok(),
            brain: files::agy_brain_dir(home),
            limit: Duration::from_secs(60),
        }
    }

    pub fn delete(
        &self,
        ids: &BTreeSet<ConversationId>,
        old: &dyn Fn(SystemTime) -> bool,
    ) -> Result<usize, Error> {
        let Some(program) = self.program.as_deref().filter(|_| !ids.is_empty()) else {
            return Ok(0);
        };
        let brains = self.brains()?;
        let mut known = Vec::new();
        for id in ids.iter().filter(|id| brains.contains(id.as_str())) {
            if self.last_write(id)?.is_none_or(old) {
                known.push(id);
            }
        }
        let mut gone = 0;
        for lot in known.chunks(LOT) {
            self.delete_lot(program, lot).map_err(|why| {
                Error::Failed(format!(
                    "{gone} of {} agy conversations deleted, then {why}",
                    known.len()
                ))
            })?;
            gone += lot.len();
        }
        Ok(gone)
    }

    fn brains(&self) -> Result<BTreeSet<String>, Error> {
        let at = || self.brain.display().to_string();
        let Some(listed) = fs::read_dir(&self.brain).if_there(at())? else {
            return Ok(BTreeSet::new());
        };
        listed
            .map(|entry| Ok(entry.at(at())?.file_name().to_string_lossy().to_string()))
            .collect()
    }

    fn delete_lot(&self, program: &Path, lot: &[&ConversationId]) -> Result<(), Error> {
        let mut saved = Vec::new();
        for id in lot {
            let file = self.saved(id);
            if file.try_exists().at(file.display().to_string())? {
                saved.push(id.as_str());
            }
        }
        if !saved.is_empty() {
            self.ask(program, &saved)?;
        }
        for id in lot {
            let folder = self.brain.join(id.as_str());
            fs::remove_dir_all(&folder).if_there(folder.display().to_string())?;
        }
        Ok(())
    }

    fn saved(&self, id: &ConversationId) -> PathBuf {
        self.brain
            .with_file_name("conversations")
            .join(format!("{id}.db"))
    }

    fn last_write(&self, id: &ConversationId) -> Result<Option<SystemTime>, Error> {
        let db = self.saved(id);
        let mut last = None;
        for file in [db.with_extension("db-wal"), db] {
            let at = file.display().to_string();
            if let Some(data) = fs::metadata(&file).if_there(at.as_str())? {
                last = last.max(Some(data.modified().at(at)?));
            }
        }
        Ok(last)
    }

    fn ask(&self, program: &Path, ids: &[&str]) -> Result<(), Error> {
        let ended = bounded(
            Command::new(program)
                .args(["conversations", "clean", "--yes"])
                .args(ids),
            self.limit,
        );
        if ended.timed_out {
            return Err(Error::Failed(format!(
                "agy did not answer in {} s",
                self.limit.as_secs()
            )));
        }
        if ended.status != 0 {
            return Err(Error::Failed(format!("agy said: {}", ended.last_line())));
        }
        Ok(())
    }
}
