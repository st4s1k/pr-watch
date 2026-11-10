//! The Jira keys a plan or build session may write on: its own ticket, its story and the subtasks of both that the last
//! read found (the story holds the one status comment every subtask's session edits). They go in a file the session's
//! guard reads at every call (`paths::session_keys`), renewed at each check, so a subtask read after the session began
//! is not refused. The file of a session that ended goes at the next check.
use std::fs;
use std::path::Path;

use prw_core::paths;
use prw_core::store::Connection;
use prw_sessions::record;
use serde_json::Value;

use crate::read;

/// The ticket, its parent, and the keys of the rows under either, each once.
fn keys_of(ticket: &str, data: &Value) -> Vec<String> {
    let rows = read::all(data);
    let story = rows
        .iter()
        .find(|row| row["key"].as_str() == Some(ticket))
        .and_then(|row| row["parent"]["key"].as_str());
    let mut keys = vec![ticket.to_string()];
    keys.extend(story.map(String::from));
    for row in &rows {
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

/// Write the keys of every live plan or build session, and remove the files of the sessions that are gone.
pub fn renew(state_dir: &Path, conn: &Connection, data: &Value) {
    let live = record::live(conn).unwrap_or_default();
    let mut wanted = Vec::new();
    for session in live
        .iter()
        .filter(|session| session.kind.on_ticket() && !session.key.is_empty())
    {
        let file = paths::session_keys(state_dir, &session.id);
        let text = keys_of(&session.key, data).join("\n") + "\n";
        if fs::read_to_string(&file).ok().as_deref() != Some(text.as_str()) {
            let _ = fs::create_dir_all(file.parent().unwrap_or(state_dir));
            let _ = fs::write(&file, text);
        }
        wanted.push(file);
    }
    let Ok(folder) = fs::read_dir(state_dir.join("sessions")) else {
        return;
    };
    for entry in folder.flatten() {
        let path = entry.path();
        if path.extension().is_some_and(|ext| ext == "keys") && !wanted.contains(&path) {
            let _ = fs::remove_file(path);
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
    }
}
