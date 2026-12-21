use super::text::slug_of;
use crate::cmds::devhome::DevHome;
use crate::reader::parts::Parts;
use std::fs;
use std::path::PathBuf;

pub struct PartFiles {
    items: PathBuf,
    folder: String,
    title: String,
}

impl PartFiles {
    pub fn new(tools: &std::path::Path, folder: &str, title: &str) -> PartFiles {
        PartFiles {
            items: DevHome::of(tools).join("state/items"),
            folder: folder.to_string(),
            title: title.to_string(),
        }
    }

    fn stem(&self) -> String {
        format!("{}-{}", self.folder, slug_of(&self.title))
    }

    fn plain(&self) -> PathBuf {
        self.items.join(format!("{}.item", self.stem()))
    }

    pub fn path(&self, n: u32) -> PathBuf {
        self.items.join(format!("{}.part-{n}.item", self.stem()))
    }

    pub fn of(&self, n: u32) -> Option<PathBuf> {
        let own = self.path(n);
        if own.exists() {
            return Some(own);
        }
        let plain = self.plain();
        let text = fs::read_to_string(&plain).ok()?;
        (Parts::hand(&text) == n + 1).then_some(plain)
    }

    pub fn text(&self, n: u32) -> String {
        self.of(n)
            .and_then(|file| fs::read_to_string(file).ok())
            .unwrap_or_default()
    }

    pub fn set_aside(&self, n: u32) -> Option<PathBuf> {
        let from = self.of(n)?;
        let to = self.items.join(format!("{}.part-{n}.refused", self.stem()));
        fs::rename(from, &to).ok()?;
        Some(to)
    }

    pub fn remove(&self, n: u32) {
        let _ = fs::remove_file(self.path(n));
        let _ = fs::remove_file(self.plain());
    }

    pub fn drop(&self, n: u32) {
        let _ = fs::remove_file(self.path(n));
        let stale = fs::read_to_string(self.plain()).is_ok_and(|text| Parts::hand(&text) > n);
        if stale {
            let _ = fs::remove_file(self.plain());
        }
    }

    pub fn clear(&self) {
        let (head, tail) = (format!("{}.part-", self.stem()), ".item");
        let Ok(entries) = fs::read_dir(&self.items) else {
            return;
        };
        for entry in entries.flatten() {
            let name = entry.file_name().to_string_lossy().to_string();
            if name.starts_with(&head) && name.ends_with(tail) {
                let _ = fs::remove_file(entry.path());
            }
        }
    }
}

#[cfg(test)]
#[path = "tests/partfiles.rs"]
mod tests;
