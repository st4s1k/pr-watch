use num_traits::ToPrimitive;
use std::fs::{self, File, FileTimes};
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

const MADE_BY_CARGO: [&str; 5] = ["deps", "build", "incremental", ".fingerprint", "examples"];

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

    pub fn has_fingerprints(target: &Path) -> bool {
        Self::profiles(target)
            .into_iter()
            .flat_map(|p| Self::subdirs(&p.join(".fingerprint")))
            .flat_map(|u| fs::read_dir(u).into_iter().flatten().flatten())
            .any(|e| e.path().is_file())
    }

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

    pub fn incremental(target: &Path) -> Vec<PathBuf> {
        Self::profiles(target)
            .into_iter()
            .map(|p| p.join("incremental"))
            .filter(|i| i.is_dir())
            .collect()
    }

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

    pub fn folders(place: &Path) -> Vec<PathBuf> {
        Self::subdirs(place)
    }

    pub fn gb(bytes: u64) -> String {
        format!("{:.1}", bytes.to_f64().unwrap_or_default() / 1e9)
    }
}
