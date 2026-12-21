use crate::cmds::devhome::DevHome;
use crate::cmds::files;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Mutex, OnceLock};

#[derive(Debug)]
pub struct Failed {
    pub words: String,
    pub at: i64,
}

pub const KEEP: usize = 1000;

static NEXT_SEQ: AtomicU64 = AtomicU64::new(1);
static PENDING: OnceLock<Mutex<HashMap<PathBuf, (u64, String)>>> = OnceLock::new();

fn pending() -> &'static Mutex<HashMap<PathBuf, (u64, String)>> {
    PENDING.get_or_init(|| Mutex::new(HashMap::new()))
}

#[derive(Default)]
pub struct Seen {
    keys: Vec<String>,
    file: Option<PathBuf>,
}

impl Seen {
    pub fn read(tools: &Path) -> Seen {
        let file = DevHome::of(tools).join("state/.board-seen.json");
        let staged = pending()
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .get(&file)
            .map(|(_, body)| body.clone());
        let text = staged.or_else(|| std::fs::read_to_string(&file).ok());
        let keys = text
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

    pub fn stage_write(
        &mut self,
        keys: impl IntoIterator<Item = String>,
    ) -> Option<(PathBuf, u64, String)> {
        for key in keys {
            if !self.has(&key) {
                self.keys.push(key);
            }
        }
        let extra = self.keys.len().saturating_sub(KEEP);
        self.keys.drain(..extra);
        let file = self.file.clone()?;
        let body = serde_json::json!(self.keys).to_string();
        let seq = NEXT_SEQ.fetch_add(1, Ordering::Relaxed);
        pending()
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .insert(file.clone(), (seq, body.clone()));
        Some((file, seq, body))
    }

    pub fn write_file(path: &Path, seq: u64, body: &str) {
        let _ = files::put_unique(path, body);
        Self::wrote(path, seq);
    }

    pub fn wrote(path: &Path, seq: u64) {
        let mut map = pending()
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if map.get(path).is_some_and(|(s, _)| *s == seq) {
            map.remove(path);
        }
    }

    pub fn mark(&mut self, keys: impl IntoIterator<Item = String>) {
        if let Some((file, seq, body)) = self.stage_write(keys) {
            let _ = files::put_unique(&file, &body);
            Self::wrote(&file, seq);
        }
    }
}
