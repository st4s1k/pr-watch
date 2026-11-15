//! A jar (a zip): its entries, the entries under a folder, or one entry's text.
use std::fs::File;
use std::io::Read;
use std::path::Path;

use zip::result::ZipError;
use zip::ZipArchive;

use super::{fail, lines, text, Reply};

/// A jar in a cache: `real` is its path on disk, `shown` the path the caller named.
pub struct Archive<'a> {
    pub real: &'a Path,
    pub shown: &'a str,
}

impl Archive<'_> {
    /// `entry`: "" lists the jar, a name ending in "/" lists under it, else that entry's text.
    pub fn read(&self, entry: &str) -> Reply {
        let shown = self.shown;
        let unreadable =
            |why: &dyn std::fmt::Display| fail(2, format!("{shown} could not be read: {why}"));
        let file = File::open(self.real).map_err(|why| unreadable(&why))?;
        let mut archive = ZipArchive::new(file).map_err(|why| unreadable(&why))?;
        if entry.is_empty() || entry.ends_with('/') {
            return self.listed(&archive, entry);
        }
        let mut found = archive.by_name(entry).map_err(|why| match why {
            ZipError::FileNotFound => fail(
                1,
                format!("no {entry} in {shown}; its list: prw libfile <path>"),
            ),
            other => unreadable(&other),
        })?;
        let mut bytes = Vec::new();
        found
            .read_to_end(&mut bytes)
            .map_err(|why| unreadable(&why))?;
        text(bytes, entry)
    }

    /// The entries under `folder` ("": all), the folder itself left out.
    fn listed(&self, archive: &ZipArchive<File>, folder: &str) -> Reply {
        let names: Vec<String> = archive
            .file_names()
            .flatten()
            .filter(|name| name.starts_with(folder) && **name != *folder)
            .map(String::from)
            .collect();
        if names.is_empty() {
            Err(fail(
                1,
                format!("no entries under {folder} in {}", self.shown),
            ))
        } else {
            Ok(lines(&names))
        }
    }
}
