//! Deleting a name: a folder goes whole, a link inside it is removed and never followed, and a path that prw's own
//! table (`paths::ENTRIES`) names stays, even inside a folder of the old app's.
use std::fs;
use std::path::{Path, PathBuf};

use prw_core::paths::ENTRIES;
use prw_core::statedir::StateDir;

use super::names::glob;

/// What deleting the names of one kind did.
#[derive(Default)]
pub struct Tally {
    pub deleted: usize,
    pub bytes: u64,
    /// (path, why) of each name that could not be deleted.
    pub failed: Vec<(PathBuf, String)>,
}

impl Tally {
    pub fn words(&self) -> String {
        format!("{} deleted, {}", self.deleted, size(self.bytes))
    }
}

pub fn size(bytes: u64) -> String {
    match bytes {
        0..=1023 => format!("{bytes} B"),
        1024..=1_048_575 => format!("{:.1} KB", bytes as f64 / 1024.0),
        _ => format!("{:.1} MB", bytes as f64 / 1_048_576.0),
    }
}

/// The paths in `state_dir` that `name` is: itself when it is there, or what its `*` fits. A link counts as there.
pub fn expand(state_dir: &StateDir, name: &str) -> Vec<PathBuf> {
    let name = name.trim_end_matches('/');
    if !name.contains('*') {
        let path = state_dir.join(name);
        return if fs::symlink_metadata(&path).is_ok() {
            vec![path]
        } else {
            vec![]
        };
    }
    let (folder, pattern) = name.rsplit_once('/').unwrap_or(("", name));
    let mut found: Vec<PathBuf> = fs::read_dir(state_dir.join(folder))
        .into_iter()
        .flatten()
        .flatten()
        .filter(|entry| glob(pattern, &entry.file_name().to_string_lossy()))
        .map(|entry| entry.path())
        .collect();
    found.sort();
    found
}

fn is_folder(path: &Path) -> bool {
    fs::symlink_metadata(path).is_ok_and(|meta| meta.is_dir())
}

/// prw's table writes `path` (a pattern like `macwait/<pid>.json`, or a folder with a closing `/`). A folder in the
/// table is a real folder, never a link.
fn in_the_table(state_dir: &StateDir, path: &Path) -> bool {
    let Ok(rel) = path.strip_prefix(state_dir) else {
        return false;
    };
    let parts: Vec<String> = rel
        .components()
        .map(|part| part.as_os_str().to_string_lossy().into_owned())
        .collect();
    let folder = is_folder(path);
    ENTRIES
        .iter()
        .flat_map(|entry| entry.path.split(", "))
        .any(|listed| {
            let pattern: Vec<String> = listed
                .trim_end_matches('/')
                .split('/')
                .map(angle_to_star)
                .collect();
            pattern.len() == parts.len()
                && listed.ends_with('/') == folder
                && pattern.iter().zip(&parts).all(|(p, part)| glob(p, part))
        })
}

/// `<repo>-<pr>` as `*-*`: the table's placeholders stand for any run.
fn angle_to_star(part: &str) -> String {
    let mut out = String::new();
    let mut inside = false;
    for c in part.chars() {
        match c {
            '<' => {
                inside = true;
                out.push('*');
            }
            '>' => inside = false,
            _ if !inside => out.push(c),
            _ => {}
        }
    }
    out
}

/// Delete `path`; true when it is gone. What the table names stays (false, and not a failure).
pub fn delete(state_dir: &StateDir, path: &Path, tally: &mut Tally) -> bool {
    if in_the_table(state_dir, path) {
        return false;
    }
    if is_folder(path) {
        let mut all_gone = true;
        for child in fs::read_dir(path).into_iter().flatten().flatten() {
            all_gone &= delete(state_dir, &child.path(), tally);
        }
        if !all_gone {
            return false;
        }
        return match fs::remove_dir(path) {
            Ok(()) => true,
            Err(why) => fail(path, why, tally),
        };
    }
    file(path, tally)
}

/// Delete one file or link, whatever the table says: a rule has judged it already (an old backup).
pub fn file(path: &Path, tally: &mut Tally) -> bool {
    let bytes = fs::symlink_metadata(path)
        .map(|meta| meta.len())
        .unwrap_or(0);
    match fs::remove_file(path) {
        Ok(()) => {
            tally.bytes += bytes;
            true
        }
        Err(why) => fail(path, why, tally),
    }
}

fn fail(path: &Path, why: std::io::Error, tally: &mut Tally) -> bool {
    tally.failed.push((path.to_path_buf(), why.to_string()));
    false
}

/// Everything in `names` that is there and not prw's, deleted (`dry`: only counted in `listed`).
pub fn kind(state_dir: &StateDir, names: &[&str], dry: bool) -> (Tally, Vec<String>) {
    let mut tally = Tally::default();
    let mut listed = Vec::new();
    for path in names.iter().flat_map(|name| expand(state_dir, name)) {
        if in_the_table(state_dir, &path) {
            continue;
        }
        let shown = path
            .strip_prefix(state_dir)
            .unwrap_or(&path)
            .to_string_lossy()
            .replace('\\', "/");
        listed.push(if is_folder(&path) {
            format!("{shown}/")
        } else {
            shown
        });
        if dry {
            continue;
        }
        if delete(state_dir, &path, &mut tally) {
            tally.deleted += 1;
        }
    }
    (tally, listed)
}
