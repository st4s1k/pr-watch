//! The drafts a question names: a `jira-comment-*.md`, or any `.md` in the ticket's folder, listed under the question
//! by its file name, never by its path (the files sit in a folder owned by the sessions' user: a path alone reaches
//! nobody). `read` gives the text of one.
use prw_core::statedir::StateDir;
use std::io::Read;

use serde_json::{json, Value};

use crate::claims::is_key;

const QUOTES: [char; 5] = ['"', '\'', '`', '(', '<'];
const ENDINGS: [char; 9] = [',', ';', ':', '.', '?', '!', ')', '>', '"'];
/// Bytes of a draft read.
const LONGEST: u64 = 200_000;

/// A comment's draft, as the jira-ticket skill names it.
fn comment(name: &str) -> bool {
    name.starts_with("jira-comment-") && name.ends_with(".md")
}

/// A draft's file name: a `.md` name with no folder in it and no "..".
fn plain(name: &str) -> bool {
    name.ends_with(".md")
        && !name.starts_with('.')
        && !name.contains("..")
        && !name.contains(['/', '\\'])
}

/// The drafts of ticket `key`, read from its folder under the state folder.
pub struct Drafts<'a> {
    pub state_dir: &'a StateDir,
    pub key: &'a str,
}

impl Drafts<'_> {
    /// The question's text with each draft's path cut to its name, and [{"key", "name"}] of each draft it names, once: a
    /// `.md` in the folder of ticket `key`, or of the ticket a path names (".../<KEY>/x.md"), or a `jira-comment-*.md`,
    /// there or gone. Another `.md` (a repo's README.md) stays as it is.
    pub fn named(&self, text: &str) -> (String, Vec<Value>) {
        let (mut found, mut cut): (Vec<(String, String)>, String) = (Vec::new(), text.to_string());
        for word in text.split_whitespace() {
            let path = word.trim_start_matches(QUOTES).trim_end_matches(ENDINGS);
            let Some(name) = path
                .rsplit('/')
                .next()
                .filter(|name| name.ends_with(".md") && name.len() > 3)
            else {
                continue;
            };
            let owner = path
                .split('/')
                .rev()
                .skip(1)
                .find(|part| is_key(part))
                .unwrap_or(self.key);
            let there = self
                .state_dir
                .join("tickets")
                .join(owner)
                .join(name)
                .is_file();
            if !(comment(name) || there || owner != self.key) {
                continue;
            }
            if !found
                .iter()
                .any(|(held, file)| held == owner && file == name)
            {
                found.push((owner.to_string(), name.to_string()));
            }
            cut = cut.replacen(path, name, 1);
        }
        let drafts = found
            .into_iter()
            .map(|(owner, name)| json!({"key": owner, "name": name}))
            .collect();
        (cut, drafts)
    }

    /// A round's questions with their drafts: each one's "text" cut as `named` cuts it, and under its "drafts" the ones no
    /// earlier question of the round lists (none: no list), so a draft folds once, under the first question that names it.
    pub fn under(&self, questions: &mut [Value]) {
        let mut listed: Vec<Value> = Vec::new();
        for one in questions {
            let (text, found) = self.named(one["text"].as_str().unwrap_or(""));
            let new: Vec<Value> = found
                .into_iter()
                .filter(|draft| !listed.contains(draft))
                .collect();
            one["text"] = json!(text);
            if !new.is_empty() {
                one["drafts"] = json!(new);
                listed.extend(new);
            }
        }
    }
    /// GET /api/tickets/draft {key, name}: (200, {"ok", "name", "text"}), (404) for one not there, (400) for a key that
    /// is no Jira key or a name that is no `.md` file name. Read only from inside the ticket's folder: never a path.
    pub fn read(&self, name: &str) -> (u16, Value) {
        if !is_key(self.key) || !plain(name) {
            return (
                400,
                json!({"ok": false, "message": "Name a ticket's key and a draft's file name"}),
            );
        }
        let gone = (
            404,
            json!({"ok": false, "message": format!("Draft not found: {name}")}),
        );
        let folder = self.state_dir.join("tickets").join(self.key);
        let Ok(file) = folder.join(name).canonicalize() else {
            return gone;
        };
        if folder.canonicalize().ok().as_deref() != file.parent() {
            return gone;
        }
        let mut bytes = Vec::new();
        match std::fs::File::open(&file).and_then(|open| open.take(LONGEST).read_to_end(&mut bytes))
        {
            Ok(_) => {
                let text = String::from_utf8_lossy(&bytes);
                (200, json!({"ok": true, "name": name, "text": text}))
            }
            Err(_) => gone,
        }
    }
}
