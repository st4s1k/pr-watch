//! A draft a session of a ticket wrote (a `jira-comment-*.md`, or any `.md` in the ticket's folder), read for the card
//! by its ticket's key and its file name, only from inside that ticket's folder: never a path.
use prw_core::statedir::StateDir;
use std::io::Read;

use serde_json::{json, Value};

use crate::claims::is_key;

/// Bytes of a draft read.
const LONGEST: u64 = 200_000;

/// A draft's file name: a `.md` name with no folder in it and no "..".
fn plain(name: &str) -> bool {
    name.ends_with(".md")
        && !name.starts_with('.')
        && !name.contains("..")
        && !name.contains(['/', '\\'])
}

/// GET /api/tickets/draft {key, name}: (200, {"ok", "name", "text"}), (404) for one not there, (400) for a key that is
/// no Jira key or a name that is no `.md` file name.
pub fn read(state_dir: &StateDir, key: &str, name: &str) -> (u16, Value) {
    if !is_key(key) || !plain(name) {
        return (
            400,
            json!({"ok": false, "message": "Name a ticket's key and a draft's file name"}),
        );
    }
    let gone = (
        404,
        json!({"ok": false, "message": format!("Draft not found: {name}")}),
    );
    let folder = state_dir.join("tickets").join(key);
    let Ok(file) = folder.join(name).canonicalize() else {
        return gone;
    };
    if folder.canonicalize().ok().as_deref() != file.parent() {
        return gone;
    }
    let mut bytes = Vec::new();
    match std::fs::File::open(&file).and_then(|open| open.take(LONGEST).read_to_end(&mut bytes)) {
        Ok(_) => {
            let text = String::from_utf8_lossy(&bytes);
            (200, json!({"ok": true, "name": name, "text": text}))
        }
        Err(_) => gone,
    }
}
