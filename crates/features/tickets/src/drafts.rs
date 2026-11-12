//! The drafts a question names: a `jira-comment-*.md`, or any `.md` in the ticket's folder, listed under the question
//! by its file name, never by its path (the files sit in a folder owned by the sessions' user: a path alone reaches
//! nobody). The text of one is `draft.rs`'s.
use prw_core::statedir::StateDir;

use serde_json::{json, Value};

use crate::claims::is_key;

const QUOTES: [char; 5] = ['"', '\'', '`', '(', '<'];
const ENDINGS: [char; 9] = [',', ';', ':', '.', '?', '!', ')', '>', '"'];

/// A comment's draft, as the jira-ticket skill names it.
fn comment(name: &str) -> bool {
    name.starts_with("jira-comment-") && name.ends_with(".md")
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
}
