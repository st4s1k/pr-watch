use std::fs;
use std::path::PathBuf;

use prw_core::claimed::{self, Claims};
use prw_core::statedir::StateDir;
use prw_core::store::Connection;
use serde_json::Value;

use crate::record::Record;

pub struct Keys<'a> {
    pub state_dir: &'a StateDir,
    pub conn: &'a Connection,
}

impl Keys<'_> {
    fn write(&self, session: &Record, data: &Value) -> Option<PathBuf> {
        let keys = Self::keys(session, data)?;
        let id: prw_core::SessionId = session.id.parse().ok()?;
        let file = self.state_dir.session_keys(&id);
        let text = keys.join("\n") + "\n";
        if fs::read_to_string(&file).ok().as_deref() != Some(text.as_str()) {
            let _ = fs::create_dir_all(file.parent().unwrap_or(self.state_dir));
            let _ = fs::write(&file, text);
        }
        Some(file)
    }

    fn keys(session: &Record, data: &Value) -> Option<Vec<String>> {
        (session.kind.on_ticket() && !session.key.is_empty())
            .then(|| Keys::keys_of(&session.key.to_string(), data))
    }

    pub fn at_launch(&self, session: &Record) {
        let read = Claims(self.conn).read().unwrap_or(Value::Null);
        self.write(session, &read);
    }

    pub fn renew(&self, data: &Value) {
        let wanted: Vec<PathBuf> = Record::live(self.conn)
            .unwrap_or_default()
            .iter()
            .filter_map(|session| self.write(session, data))
            .collect();
        let Ok(folder) = fs::read_dir(self.state_dir.join("sessions")) else {
            return;
        };
        for entry in folder.flatten() {
            let path = entry.path();
            if path.extension().is_some_and(|ext| ext == "keys") && !wanted.contains(&path) {
                let _ = fs::remove_file(path);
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
