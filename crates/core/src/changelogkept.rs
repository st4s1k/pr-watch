use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::SystemTime;

#[derive(Clone, Debug, PartialEq, Eq)]
struct Marks {
    index: Option<(SystemTime, u64)>,
    folder: Option<SystemTime>,
    version: Option<SystemTime>,
}

impl Marks {
    fn of(dir: &Path) -> Marks {
        let stat = |path: PathBuf| fs::metadata(path).ok();
        Marks {
            index: stat(dir.join("CHANGELOG.md"))
                .and_then(|file| Some((file.modified().ok()?, file.len()))),
            folder: stat(dir.join("changelog")).and_then(|folder| folder.modified().ok()),
            version: stat(dir.join("VERSION")).and_then(|file| file.modified().ok()),
        }
    }
}

static KEPT: Mutex<Vec<(PathBuf, Marks, String)>> = Mutex::new(Vec::new());

pub struct ChangelogKept;

impl ChangelogKept {
    pub fn text(dir: &Path, read: impl FnOnce() -> String) -> String {
        let marks = Marks::of(dir);
        if let Some(text) = Self::kept(dir, &marks) {
            return text;
        }
        let text = read();
        if let Ok(mut kept) = KEPT.lock() {
            kept.retain(|(folder, _, _)| folder != dir);
            kept.push((dir.to_path_buf(), marks, text.clone()));
        }
        text
    }

    fn kept(dir: &Path, marks: &Marks) -> Option<String> {
        KEPT.lock()
            .ok()?
            .iter()
            .find_map(|(folder, was, text)| (folder == dir && was == marks).then(|| text.clone()))
    }
}

#[cfg(test)]
#[path = "tests/changelogkept.rs"]
mod tests;
