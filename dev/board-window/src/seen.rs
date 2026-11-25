// The notifications marked seen (Mark all seen, Dismiss), kept in state/.board-seen.json so a restart brings none of them back.
// A note's key is its event, so a later event with the same words is not in it and shows again.
use crate::cmds::devhome::DevHome;
use std::path::{Path, PathBuf};

/// A press that failed: its words and when (ms since 1970), so the same press failing again is a new event
#[derive(Debug)]
pub struct Failed {
    pub words: String,
    pub at: i64,
}

/// The newest marks kept; the oldest fall out past it
pub const KEEP: usize = 1000;

/// The keys marked seen, oldest first, and the file they are kept in (none: this window's memory only)
#[derive(Default)]
pub struct Seen {
    keys: Vec<String>,
    file: Option<PathBuf>,
}

impl Seen {
    /// The marks in `tools/state/.board-seen.json`; none when it is missing or no JSON
    pub fn read(tools: &Path) -> Seen {
        let file = DevHome::of(&tools).join("state/.board-seen.json");
        let keys = std::fs::read_to_string(&file)
            .ok()
            .and_then(|t| serde_json::from_str(&t).ok())
            .unwrap_or_default();
        Seen {
            keys,
            file: Some(file),
        }
    }

    pub fn has(&self, key: &str) -> bool {
        self.keys.iter().any(|k| k == key)
    }

    /// Marks each key not marked yet, drops the oldest past `KEEP`, and writes the file; a failed write keeps the marks in memory
    pub fn mark(&mut self, keys: impl IntoIterator<Item = String>) {
        for key in keys {
            if !self.has(&key) {
                self.keys.push(key);
            }
        }
        let extra = self.keys.len().saturating_sub(KEEP);
        self.keys.drain(..extra);
        if let Some(file) = &self.file {
            let _ = std::fs::write(file, serde_json::json!(self.keys).to_string());
        }
    }
}
