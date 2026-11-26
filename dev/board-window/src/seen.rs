use crate::cmds::devhome::DevHome;
use std::path::{Path, PathBuf};

#[derive(Debug)]
pub struct Failed {
    pub words: String,
    pub at: i64,
}

pub const KEEP: usize = 1000;

#[derive(Default)]
pub struct Seen {
    keys: Vec<String>,
    file: Option<PathBuf>,
}

impl Seen {
    pub fn read(tools: &Path) -> Seen {
        let file = DevHome::of(tools).join("state/.board-seen.json");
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
