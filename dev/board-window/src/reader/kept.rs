// Files kept in memory: a file is read again only when its size or time changed (a missing file is kept as missing); with
// them the places Claude's logs were read to (transcripts.rs) and the first words of the sessions' first requests (claudes.rs).
use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use super::transcripts::Places;

pub(crate) type Mark = Option<(SystemTime, u64)>;

#[derive(Default)]
pub struct Kept {
    files: HashMap<PathBuf, (Mark, Option<String>)>,
    /// How many times a file was read from the disk, for the tests
    pub reads: usize,
    /// Where each of Claude's logs was read to, and what it cost until there
    pub(crate) places: Places,
    /// A session's first request, by its session id: it never changes once found
    pub(crate) asks: HashMap<String, String>,
    /// The first release tag that holds a commit, by the commit: a tag found never changes (landed.rs)
    pub(crate) tags: HashMap<String, String>,
    /// A file of a queue commit (git show), by "<commit>:<path>": a commit never changes; None for one it does not have (done.rs)
    pub(crate) shown: HashMap<String, Option<String>>,
    /// Git's answer by repo and arguments, with the refs stamp it was made at (donegit.rs `kept_git`)
    pub(crate) said: HashMap<Vec<String>, (Vec<Mark>, String)>,
}

impl Kept {
    /// The file's text, None when it is missing or unreadable
    pub fn read(&mut self, path: &Path) -> Option<String> {
        self.load(path, |p| fs::read_to_string(p).ok())
    }

    /// The text `get` makes of the file, kept as `read` keeps a file (a zipped day is unzipped once)
    pub fn load(
        &mut self,
        path: &Path,
        get: impl FnOnce(&Path) -> Option<String>,
    ) -> Option<String> {
        let mark = mark(path);
        if let Some((was, text)) = self.files.get(path) {
            if *was == mark {
                return text.clone();
            }
        }
        let text = mark.and_then(|_| get(path));
        self.reads += 1;
        self.files.insert(path.to_path_buf(), (mark, text.clone()));
        text
    }

    /// The file's text as JSON, None when it is missing or no JSON
    pub fn json(&mut self, path: &Path) -> Option<serde_json::Value> {
        serde_json::from_str(&self.read(path)?).ok()
    }
}

/// A file's size and time, None when it is missing
pub(crate) fn mark(path: &Path) -> Mark {
    fs::metadata(path)
        .ok()
        .map(|m| (m.modified().unwrap_or(SystemTime::UNIX_EPOCH), m.len()))
}

/// Writes `text` whole to `file` (another process may read it): a temp file, then moved into place; whether it worked
pub(crate) fn save(file: &Path, text: &str) -> bool {
    let name = file
        .file_name()
        .map_or(String::new(), |n| n.to_string_lossy().into_owned());
    let temp = file.with_file_name(format!("{name}.{}.tmp", std::process::id()));
    fs::write(&temp, text).is_ok() && fs::rename(&temp, file).is_ok()
}
