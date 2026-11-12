//! The Jira keys a plan or build session may write on: its own ticket, its story and the subtasks of both that the last
//! read found (the story holds the one status comment every subtask's session edits). They go in a file the session's
//! guard reads at every call (`StateDir::session_keys`): written at each launch from the kept read, so a session started
//! or taken up again writes on its story at once, and renewed at each check, so a subtask read after the session began
//! is not refused. The file of a session that ended goes at the next check.
use std::fs;
use std::path::PathBuf;

use prw_core::claimed::{self, Claims};
use prw_core::statedir::StateDir;
use prw_core::store::Connection;
use serde_json::Value;

use crate::record::{self, Record};

/// The ticket, its parent, and the keys of the rows under either, each once.
fn keys_of(ticket: &str, data: &Value) -> Vec<String> {
    let story = claimed::rows(data)
        .find(|row| row["key"].as_str() == Some(ticket))
        .and_then(|row| row["parent"]["key"].as_str());
    let mut keys = vec![ticket.to_string()];
    keys.extend(story.map(String::from));
    for row in claimed::rows(data) {
        let parent = row["parent"]["key"].as_str();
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

/// The key files of the sessions kept in `conn`, under `state_dir`.
pub struct Keys<'a> {
    pub state_dir: &'a StateDir,
    pub conn: &'a Connection,
}

impl Keys<'_> {
    /// The key file of `session`, written when its keys in `data` are not the ones it holds; none for a session that
    /// is on no ticket. A file that cannot be written is left: the session then holds its own key only.
    fn write(&self, session: &Record, data: &Value) -> Option<PathBuf> {
        if !session.kind.on_ticket() || session.key.is_empty() {
            return None;
        }
        let file = self.state_dir.session_keys(&session.id);
        let text = keys_of(&session.key, data).join("\n") + "\n";
        if fs::read_to_string(&file).ok().as_deref() != Some(text.as_str()) {
            let _ = fs::create_dir_all(file.parent().unwrap_or(self.state_dir));
            let _ = fs::write(&file, text);
        }
        Some(file)
    }

    /// Write the keys of a session that starts or is taken up again, from the kept read: its own key alone while no
    /// read is kept or the read does not hold its ticket.
    pub fn at_launch(&self, session: &Record) {
        let read = Claims(self.conn).read().unwrap_or(Value::Null);
        self.write(session, &read);
    }

    /// Write the keys of every live plan or build session from the read `data`, and remove the files of the sessions
    /// that are gone.
    pub fn renew(&self, data: &Value) {
        let wanted: Vec<PathBuf> = record::live(self.conn)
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
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::keys_of;

    #[test]
    fn a_ticket_is_followed_by_its_story_and_the_subtasks_of_both_and_by_no_other_row() {
        let data = json!({
            "rows": [
                {"key": "ORD-5", "parent": null},
                {"key": "ORD-6", "parent": {"key": "ORD-5"}},
            ],
            "family": [
                {"key": "ORD-7", "parent": {"key": "ORD-5"}},
                {"key": "ORD-8", "parent": {"key": "ORD-9"}},
            ],
        });
        assert_eq!(keys_of("ORD-5", &data), ["ORD-5", "ORD-6", "ORD-7"]);
        assert_eq!(keys_of("ORD-6", &data), ["ORD-6", "ORD-5", "ORD-7"]);
        assert_eq!(keys_of("ORD-8", &data), ["ORD-8", "ORD-9"]);
        assert_eq!(keys_of("ORD-8", &json!(null)), ["ORD-8"], "no read kept");
    }
}
