//! A folder in a cache: its files, the files under a folder in it, or one file's text.
use std::fs;
use std::path::Path;

use super::caches::Caches;
use super::{fail, lines, text, Failure, Reply};

/// A folder in a cache: `real` is its path on disk, `shown` the path the caller named.
pub struct Folder<'a> {
    pub caches: &'a Caches,
    pub real: &'a Path,
    pub shown: &'a str,
}

impl Folder<'_> {
    /// `entry`: "" lists the folder, a name ending in "/" lists under it, else that file's text. An entry is joined
    /// to the folder, resolved and checked against the caches again, so no `..` or link leaves them.
    pub fn read(&self, entry: &str) -> Reply {
        let shown = self.shown;
        if entry.is_empty() {
            return self.listed(self.real, "");
        }
        let inner = fs::canonicalize(self.real.join(entry)).map_err(|_| self.missing(entry))?;
        self.caches.check(&inner, &format!("{shown}/{entry}"))?;
        if entry.ends_with('/') {
            if !inner.is_dir() {
                return Err(self.missing(entry));
            }
            self.listed(&inner, entry)
        } else if inner.is_file() {
            text(
                fs::read(&inner)
                    .map_err(|why| fail(2, format!("{shown}/{entry} could not be read: {why}")))?,
                entry,
            )
        } else {
            Err(fail(
                1,
                format!("{entry} is a folder in {shown}: end it with / for its files"),
            ))
        }
    }

    fn missing(&self, entry: &str) -> Failure {
        let shown = self.shown;
        fail(
            1,
            format!("no {entry} in {shown}; its list: prw libfile {shown}"),
        )
    }

    /// The files under `dir`, each as `prefix` and its path from `dir`, sorted.
    fn listed(&self, dir: &Path, prefix: &str) -> Reply {
        let mut names = Vec::new();
        Self::collect(dir, prefix, &mut names)
            .map_err(|why| fail(2, format!("{} could not be read: {why}", self.shown)))?;
        names.sort();
        if names.is_empty() {
            Err(fail(
                1,
                format!("no files under {prefix} in {}", self.shown),
            ))
        } else {
            Ok(lines(&names))
        }
    }

    /// Every file under `dir`, recursive; a link to a folder is not entered, a link to a file counts as a file.
    fn collect(dir: &Path, prefix: &str, names: &mut Vec<String>) -> std::io::Result<()> {
        for item in fs::read_dir(dir)? {
            let item = item?;
            let name = format!("{prefix}{}", item.file_name().to_string_lossy());
            let kind = item.file_type()?;
            if kind.is_dir() {
                Self::collect(&item.path(), &format!("{name}/"), names)?;
            } else if kind.is_file()
                || (kind.is_symlink() && fs::metadata(item.path()).is_ok_and(|meta| meta.is_file()))
            {
                names.push(name);
            }
        }
        Ok(())
    }
}
