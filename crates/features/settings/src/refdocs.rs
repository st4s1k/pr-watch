//! A reference folder with no git, read live from disk: its files (hidden names and links skipped), the hash that
//! stands for its commit, and `ls` and `show` of it. Every function takes the folder first.
use std::fs;
use std::path::{Component, Path};

use sha2::{Digest, Sha256};

use crate::Error;

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

fn visible(name: &std::ffi::OsStr) -> bool {
    !name.to_string_lossy().starts_with('.')
}

fn walk(root: &Path, dir: &Path, found: &mut Vec<String>) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let Ok(kind) = entry.file_type() else {
            continue;
        };
        if !visible(&entry.file_name()) || kind.is_symlink() {
            continue;
        }
        if kind.is_dir() {
            walk(root, &entry.path(), found);
        } else if let Ok(rel) = entry.path().strip_prefix(root) {
            found.push(rel.to_string_lossy().replace('\\', "/"));
        }
    }
}

/// The sorted relative paths of the folder's files.
fn files(folder: &str) -> Vec<String> {
    let mut found = Vec::new();
    walk(Path::new(folder), Path::new(folder), &mut found);
    found.sort();
    found
}

/// A path inside the folder, or None when it climbs out of it, or goes through a link or a hidden name.
fn inside(folder: &str, path: &str) -> Option<std::path::PathBuf> {
    let mut at = Path::new(folder).to_path_buf();
    for part in Path::new(path.trim_matches('/')).components() {
        let Component::Normal(name) = part else {
            return None;
        };
        at.push(name);
        let link = fs::symlink_metadata(&at).is_ok_and(|meta| meta.file_type().is_symlink());
        if !visible(name) || link {
            return None;
        }
    }
    Some(at)
}

/// The sha256 of one file; "" when it cannot be read.
pub(crate) fn file_hash(folder: &str, path: &str) -> String {
    inside(folder, path)
        .and_then(|file| fs::read(file).ok())
        .map_or_else(String::new, |bytes| hex(&Sha256::digest(bytes)))
}

/// The hash that stands for the folder's commit: over each file's path and hash, in path order.
pub(crate) fn hash(folder: &str) -> Result<String, Error> {
    fs::read_dir(folder).map_err(|_| Error::from("folder cannot be read"))?;
    let mut sum = Sha256::new();
    for path in files(folder) {
        sum.update(format!("{path}\0{}\n", file_hash(folder, &path)));
    }
    Ok(hex(&sum.finalize()))
}

/// One level of `dir` by name, a folder with "/" after it.
pub(crate) fn ls(folder: &str, dir: &str) -> Result<String, Error> {
    let at =
        inside(folder, dir).ok_or_else(|| Error::Refused(format!("{dir}: not in the folder")))?;
    let entries = fs::read_dir(&at).map_err(|why| Error::Refused(format!("{dir}: {why}")))?;
    let mut names: Vec<String> = entries
        .flatten()
        .filter(|entry| visible(&entry.file_name()))
        .filter_map(|entry| {
            let kind = entry.file_type().ok().filter(|kind| !kind.is_symlink())?;
            let name = entry.file_name().to_string_lossy().into_owned();
            Some(if kind.is_dir() {
                format!("{name}/")
            } else {
                name
            })
        })
        .collect();
    names.sort();
    Ok(names.into_iter().map(|name| format!("{name}\n")).collect())
}

/// The text of one file.
pub(crate) fn show(folder: &str, path: &str) -> Result<String, Error> {
    let file =
        inside(folder, path).ok_or_else(|| Error::Refused(format!("{path}: not in the folder")))?;
    fs::read(&file)
        .map(|bytes| String::from_utf8_lossy(&bytes).into_owned())
        .map_err(|why| Error::Refused(format!("{path}: {why}")))
}
