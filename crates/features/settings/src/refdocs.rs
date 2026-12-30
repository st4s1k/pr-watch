use std::fs;
use std::path::{Component, Path};

use sha2::{Digest, Sha256};

use crate::Error;

fn hex(bytes: &[u8]) -> String {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    bytes
        .iter()
        .flat_map(|&b| {
            [
                HEX[usize::from(b >> 4)] as char,
                HEX[usize::from(b & 0x0f)] as char,
            ]
        })
        .collect()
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

pub(crate) struct RefDocs<'a> {
    folder: &'a str,
}

impl<'a> RefDocs<'a> {
    pub(crate) fn of(folder: &'a str) -> Self {
        Self { folder }
    }

    fn files(&self) -> Vec<String> {
        let mut found = Vec::new();
        walk(Path::new(self.folder), Path::new(self.folder), &mut found);
        found.sort();
        found
    }

    pub(crate) fn inside(&self, path: &str) -> Option<std::path::PathBuf> {
        let mut at = Path::new(self.folder).to_path_buf();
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

    pub(crate) fn file_hash(&self, path: &str) -> String {
        self.inside(path)
            .and_then(|file| fs::read(file).ok())
            .map_or_else(String::new, |bytes| hex(&Sha256::digest(bytes)))
    }

    pub(crate) fn hash(&self) -> Result<String, Error> {
        fs::read_dir(self.folder).map_err(|_| Error::from("folder cannot be read"))?;
        let mut sum = Sha256::new();
        for path in self.files() {
            sum.update(format!("{path}\0{}\n", self.file_hash(&path)));
        }
        Ok(hex(&sum.finalize()))
    }

    pub(crate) fn ls(&self, dir: &str) -> Result<String, Error> {
        let at = self
            .inside(dir)
            .ok_or_else(|| Error::Refused(format!("{dir}: not in the folder")))?;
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
        Ok(names.into_iter().fold(String::new(), |mut out, name| {
            out.push_str(&name);
            out.push('\n');
            out
        }))
    }

    pub(crate) fn show(&self, path: &str) -> Result<String, Error> {
        let file = self
            .inside(path)
            .ok_or_else(|| Error::Refused(format!("{path}: not in the folder")))?;
        fs::read(&file)
            .map(|bytes| String::from_utf8_lossy(&bytes).into_owned())
            .map_err(|why| Error::Refused(format!("{path}: {why}")))
    }
}

#[cfg(test)]
#[path = "tests/refdocs.rs"]
mod tests;
