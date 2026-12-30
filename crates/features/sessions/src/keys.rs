use std::fs;
use std::path::PathBuf;

use prw_core::log::{self, OrLog};
use prw_store::claimed::{self, Claims};
use prw_store::store::Db;
use prw_types::statedir::StateDir;
use serde_json::Value;

use crate::record::Record;

pub struct Keys<'a> {
    pub state_dir: &'a StateDir,
    pub conn: &'a Db,
}

impl Keys<'_> {
    fn write(&self, session: &Record, data: &Value) -> Option<PathBuf> {
        let keys = Self::keys(session, data)?;
        let file = self.state_dir.session_keys(&session.id);
        let text = keys.join("\n") + "\n";
        if fs::read_to_string(&file).ok().as_deref() != Some(text.as_str()) {
            if let Some(folder) = file.parent() {
                prw_core::safefile::SafeFile::create_private_dir(folder).or_log("session keys");
            }
            prw_core::safefile::SafeFile::write_private(&file, text.as_bytes())
                .or_log("session keys");
        }
        Some(file)
    }

    fn keys(session: &Record, data: &Value) -> Option<Vec<String>> {
        (session.kind.on_ticket() && !session.key.is_empty())
            .then(|| Keys::keys_of(&session.key.to_string(), data))
    }

    pub fn at_launch(&self, session: &Record) {
        let read = Claims(self.conn).read();
        self.write(session, read.as_deref().unwrap_or(&Value::Null));
    }

    pub fn renew(&self, data: &Value) {
        let live = match Record::live(self.conn) {
            Ok(live) => live,
            Err(why) => {
                log::action(&format!(
                    "session keys: all stay, the running sessions could not be read: {why}"
                ));
                return;
            }
        };
        let wanted: Vec<PathBuf> = live
            .iter()
            .filter_map(|session| self.write(session, data))
            .collect();
        let Ok(folder) = fs::read_dir(self.state_dir.join("sessions")) else {
            return;
        };
        for entry in folder.flatten() {
            let path = entry.path();
            if path.extension().is_some_and(|ext| ext == "keys") && !wanted.contains(&path) {
                if let Err(why) = fs::remove_file(&path) {
                    if why.kind() != std::io::ErrorKind::NotFound {
                        tracing::warn!(path = %path.display(), %why, "could not remove stale session keys file");
                    }
                }
            }
        }
    }

    fn keys_of(ticket: &str, data: &Value) -> Vec<String> {
        let story = claimed::rows(data)
            .find(|row| row["key"].as_str() == Some(ticket))
            .and_then(claimed::story_in);
        let mut keys = vec![ticket.to_string()];
        keys.extend(story.map(String::from));
        for row in claimed::rows(data) {
            let parent = claimed::story_in(row);
            if let Some(key) = row["key"].as_str() {
                if parent.is_some_and(|parent| parent == ticket || Some(parent) == story)
                    && !keys.iter().any(|kept| kept == key)
                {
                    keys.push(key.to_string());
                }
            }
        }
        keys
    }
}

#[cfg(test)]
#[path = "tests/keys.rs"]
mod tests;
