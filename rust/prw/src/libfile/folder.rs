//! A folder in a cache: its files, the files under a folder in it, or one file's text.
use std::fs;
use std::path::Path;

use super::caches::Caches;
use super::{fail, lines, text, Failure, Reply};

/// `entry`: "" lists the folder, a name ending in "/" lists under it, else that file's text. An entry is joined to
/// the folder, resolved and checked against the caches again, so no `..` or link leaves them.
pub fn read(caches: &Caches, real: &Path, shown: &str, entry: &str) -> Reply {
    if entry.is_empty() {
        return listed(real, "", shown);
    }
    let inner = fs::canonicalize(real.join(entry)).map_err(|_| missing(entry, shown))?;
    caches.check(&inner, &format!("{shown}/{entry}"))?;
    if entry.ends_with('/') {
        if !inner.is_dir() {
            return Err(missing(entry, shown));
        }
        listed(&inner, entry, shown)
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

fn missing(entry: &str, shown: &str) -> Failure {
    fail(
        1,
        format!("no {entry} in {shown}; its list: prw libfile {shown}"),
    )
}

/// The files under `dir`, each as `prefix` and its path from `dir`, sorted.
fn listed(dir: &Path, prefix: &str, shown: &str) -> Reply {
    let mut names = Vec::new();
    collect(dir, prefix, &mut names)
        .map_err(|why| fail(2, format!("{shown} could not be read: {why}")))?;
    names.sort();
    if names.is_empty() {
        Err(fail(1, format!("no files under {prefix} in {shown}")))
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
            collect(&item.path(), &format!("{name}/"), names)?;
        } else if kind.is_file()
            || (kind.is_symlink() && fs::metadata(item.path()).is_ok_and(|meta| meta.is_file()))
        {
            names.push(name);
        }
    }
    Ok(())
}
