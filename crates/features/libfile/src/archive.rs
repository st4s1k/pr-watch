use prw_types::binary::Binary;
use std::fs::File;
use std::io::Read;
use std::path::Path;

use zip::result::ZipError;
use zip::ZipArchive;

use super::{fail, lines, text, Reply};

const MAX_ENTRY_BYTES: u64 = 16 * 1024 * 1024;

pub struct Archive<'a> {
    pub real: &'a Path,
    pub shown: &'a str,
}

impl Archive<'_> {
    pub fn read(&self, entry: &str) -> Reply {
        self.read_bounded(entry, MAX_ENTRY_BYTES)
    }

    pub(crate) fn read_bounded(&self, entry: &str, max_bytes: u64) -> Reply {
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
                format!(
                    "no {entry} in {shown}; its list: {} libfile <path>",
                    Binary::name()
                ),
            ),
            other => unreadable(&other),
        })?;
        if found.size() > max_bytes {
            return Err(fail(
                1,
                format!("{entry} in {shown} is larger than {max_bytes} bytes"),
            ));
        }
        let mut bytes = Vec::new();
        (&mut found)
            .take(max_bytes.saturating_add(1))
            .read_to_end(&mut bytes)
            .map_err(|why| unreadable(&why))?;
        if bytes.len() as u64 > max_bytes {
            return Err(fail(
                1,
                format!("{entry} in {shown} is larger than {max_bytes} bytes"),
            ));
        }
        text(bytes, entry)
    }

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

#[cfg(test)]
#[path = "tests/archive.rs"]
mod tests;
