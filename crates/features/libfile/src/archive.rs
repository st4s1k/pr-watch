//! A jar (a zip): its entries, the entries under a folder, or one entry's text.
use std::fs::File;
use std::io::Read;
use std::path::Path;

use zip::result::ZipError;
use zip::ZipArchive;

use super::{fail, lines, text, Reply};

/// `entry`: "" lists the jar, a name ending in "/" lists under it, else that entry's text.
pub fn read(real: &Path, shown: &str, entry: &str) -> Reply {
    let unreadable =
        |why: &dyn std::fmt::Display| fail(2, format!("{shown} could not be read: {why}"));
    let file = File::open(real).map_err(|why| unreadable(&why))?;
    let mut archive = ZipArchive::new(file).map_err(|why| unreadable(&why))?;
    if entry.is_empty() || entry.ends_with('/') {
        return listed(&archive, shown, entry);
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
fn listed(archive: &ZipArchive<File>, shown: &str, folder: &str) -> Reply {
    let names: Vec<String> = archive
        .file_names()
        .flatten()
        .filter(|name| name.starts_with(folder) && **name != *folder)
        .map(String::from)
        .collect();
    if names.is_empty() {
        Err(fail(1, format!("no entries under {folder} in {shown}")))
    } else {
        Ok(lines(&names))
    }
}
