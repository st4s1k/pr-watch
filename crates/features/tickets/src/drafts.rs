use prw_types::hostpath::HostPath;
use prw_types::statedir::StateDir;
use prw_types::{System, TicketKey};

const QUOTES: [char; 5] = ['"', '\'', '`', '(', '<'];
const ENDINGS: [char; 9] = [',', ';', ':', '.', '?', '!', ')', '>', '"'];
const LONGEST: u64 = 200_000;

use std::io::Read;
use std::path::Path;

use serde_json::{json, Value};

fn comment(name: &str) -> bool {
    name.starts_with("jira-comment-") && Path::new(name).extension().is_some_and(|e| e == "md")
}

fn plain(name: &str) -> bool {
    Path::new(name).extension().is_some_and(|e| e == "md")
        && !name.starts_with('.')
        && !name.contains("..")
        && !name.contains(['/', '\\'])
}

pub struct Drafts<'a> {
    pub state_dir: &'a StateDir,
    pub key: &'a str,
}

impl Drafts<'_> {
    pub fn named(&self, text: &str) -> (String, Vec<Value>) {
        let (mut found, mut cut): (Vec<(String, String)>, String) = (Vec::new(), text.to_string());
        for word in text.split_whitespace() {
            let path = word.trim_start_matches(QUOTES).trim_end_matches(ENDINGS);
            let name = HostPath::name(System::Windows, path);
            if !(Path::new(name).extension().is_some_and(|e| e == "md") && name.len() > 3) {
                continue;
            }
            let owner = HostPath::parts(System::Windows, path)
                .into_iter()
                .rev()
                .skip(1)
                .find(|part| part.parse::<TicketKey>().is_ok())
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
    pub fn read(&self, name: &str) -> (u16, Value) {
        if self.key.parse::<TicketKey>().is_err() || !plain(name) {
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
        let Ok(file) = HostPath::canonical(&folder.join(name)) else {
            return gone;
        };
        if HostPath::canonical(&folder).ok().as_deref() != file.parent() {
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

#[cfg(test)]
#[path = "tests/drafts.rs"]
mod tests;
