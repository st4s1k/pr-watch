// What target-sweep reads and changes on disk: cargo's fingerprint files and their access times, a folder's size and its
// newest change, the incremental folders, the folders of a place.
use std::fs::{self, File, FileTimes};
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

const MADE_BY_CARGO: [&str; 5] = ["deps", "build", "incremental", ".fingerprint", "examples"]; // never a profile folder

/// What target-sweep reads and changes on disk, as one type
pub struct Disk;

impl Disk {
    fn subdirs(dir: &Path) -> Vec<PathBuf> {
        let Ok(entries) = fs::read_dir(dir) else {
            return vec![];
        };
        let mut found: Vec<PathBuf> = entries
            .flatten()
            .filter(|e| e.file_type().is_ok_and(|t| t.is_dir()))
            .map(|e| e.path())
            .collect();
        found.sort();
        found
    }

    /// The profile folders of a target/: target/debug, target/release and target/<triple>/<profile>
    fn profiles(target: &Path) -> Vec<PathBuf> {
        let mut found = vec![];
        for first in Self::subdirs(target) {
            let named = |d: &PathBuf| {
                d.file_name()
                    .is_some_and(|n| MADE_BY_CARGO.iter().any(|m| n == *m))
            };
            found.extend(Self::subdirs(&first).into_iter().filter(|d| !named(d)));
            found.push(first);
        }
        found
    }

    /// Every file in each .fingerprint/<unit>/ folder: cargo reads them on each build that uses the unit
    pub fn fingerprints(target: &Path) -> Vec<PathBuf> {
        let units = Self::profiles(target)
            .into_iter()
            .flat_map(|p| Self::subdirs(&p.join(".fingerprint")));
        units
            .flat_map(|u| {
                fs::read_dir(u)
                    .into_iter()
                    .flatten()
                    .flatten()
                    .map(|e| e.path())
            })
            .filter(|f| f.is_file())
            .collect()
    }

    /// A file's access time set back before its modified time: this disk moves the access time only on a read while it is
    /// older than the modified time (measured 2026-11-10; an equal one stays), so the next build's read shows again
    pub fn unread(file: &Path) {
        let Some(before) = fs::metadata(file)
            .and_then(|m| m.modified())
            .ok()
            .and_then(|m| m.checked_sub(Duration::from_secs(1)))
        else {
            return;
        };
        if let Ok(f) = File::open(file) {
            let _ = f.set_times(FileTimes::new().set_accessed(before));
        }
    }

    pub fn accessed(file: &Path) -> Option<SystemTime> {
        fs::metadata(file).and_then(|m| m.accessed()).ok()
    }

    /// The incremental folders of a target/
    pub fn incremental(target: &Path) -> Vec<PathBuf> {
        Self::profiles(target)
            .into_iter()
            .map(|p| p.join("incremental"))
            .filter(|i| i.is_dir())
            .collect()
    }

    /// The bytes a folder takes on disk, links not followed
    pub fn size(path: &Path) -> u64 {
        let Ok(meta) = fs::symlink_metadata(path) else {
            return 0;
        };
        if !meta.is_dir() {
            return meta.blocks() * 512;
        }
        fs::read_dir(path)
            .into_iter()
            .flatten()
            .flatten()
            .map(|e| Self::size(&e.path()))
            .sum()
    }

    /// The newest modified time in a folder, 4 levels down; none when the folder cannot be read
    pub fn newest(dir: &Path) -> Option<SystemTime> {
        Self::newest_below(dir, 4)
    }

    fn newest_below(dir: &Path, depth: u32) -> Option<SystemTime> {
        let mut newest = fs::symlink_metadata(dir).and_then(|m| m.modified()).ok()?;
        let entries = fs::read_dir(dir).ok()?;
        for entry in entries.flatten() {
            let below = if depth > 1 && entry.file_type().is_ok_and(|t| t.is_dir()) {
                Self::newest_below(&entry.path(), depth - 1)
            } else {
                None
            };
            let own = entry.metadata().and_then(|m| m.modified()).ok();
            newest = newest
                .max(below.unwrap_or(newest))
                .max(own.unwrap_or(newest));
        }
        Some(newest)
    }

    /// The folders in a place, links left out, in name order
    pub fn folders(place: &Path) -> Vec<PathBuf> {
        Self::subdirs(place)
    }

    /// Bytes as GB with one decimal
    pub fn gb(bytes: u64) -> String {
        format!("{:.1}", bytes as f64 / 1e9)
    }
}
